// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! The game's own splash picture over the screen while it starts. Its
//! `MicrosoftGame.Config` names the picture (`SplashScreenImage`) and the colour
//! around it (`BackgroundColor`), as the console shows them. The picture fades in
//! as the game's process starts, stays while its window appears (and, in
//! fullscreen, loses its frame), then fades away to show the game. Clicking it
//! lets it go at once.
//!
//! Windows only: elsewhere the game's window cannot be followed. Without the
//! window (the `--fix` command) or the picture, nothing shows.

use std::borrow::Cow;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "splash";
pub const SCHEME: &str = "vilsplash";

/// How long the picture fades in and out, in milliseconds. Kept in step with the page.
const FADE_IN_MS: u64 = 700;
const FADE_OUT_MS: u64 = 900;
/// How long the game's window must have been shown before the picture goes: its
/// first frames settle and the frame change of fullscreen happens out of sight.
const SETTLE: Duration = Duration::from_millis(1500);
/// A fullscreen game whose window keeps its frame this long is shown anyway.
const FRAME_WAIT: Duration = Duration::from_secs(4);
/// The picture never stays longer than this.
const LONGEST: Duration = Duration::from_secs(180);
/// How long the window stays after the fade-out starts, beyond the fade itself, in
/// milliseconds: the page's last frame is drawn before it closes.
const FADE_OUT_MARGIN_MS: u64 = 100;
/// How long a new start waits for an earlier start's closing window to go.
const CLOSING_WAIT: Duration = Duration::from_secs(3);
/// How often the closing window is looked for.
const CLOSING_POLL: Duration = Duration::from_millis(50);
/// How often the game's window is looked at while the picture shows.
const GAME_POLL: Duration = Duration::from_millis(100);
/// A `#rrggbb` colour's length in characters.
const HEX_COLOUR_LEN: usize = 7;

static APP: OnceLock<AppHandle> = OnceLock::new();
/// The current showing and what its page serves, under one lock: a showing that ends
/// checks it is still the current one, closes its window and clears the picture in one
/// step, so it never takes down a newer start's (an F1 restart's) splash.
static SHOWN: Mutex<Showing> = Mutex::new(Showing::new());
/// Set when the player clicks the picture.
static DISMISSED: AtomicBool = AtomicBool::new(false);

/// The picture's bytes, its type, and the colour around it.
type Picture = (Vec<u8>, &'static str, String);

struct Showing {
    /// Which showing is current: a newer one takes over from an older.
    generation: u64,
    picture: Option<Picture>,
    /// Set when a showing closed its window: the next one waits for that window to go
    /// instead of reusing it.
    closing: bool,
}

impl Showing {
    const fn new() -> Self {
        Self {
            generation: 0,
            picture: None,
            closing: false,
        }
    }

    /// A new showing of `picture`; any older one is no longer current.
    fn begin(&mut self, picture: Picture) -> u64 {
        self.generation += 1;
        self.picture = Some(picture);
        self.generation
    }

    fn current(&self, showing: u64) -> bool {
        self.generation == showing
    }

    /// Ends `showing` if it is still current: its picture goes and its window is to be
    /// closed. False when a newer showing took over, which keeps both.
    fn end(&mut self, showing: u64) -> bool {
        if !self.current(showing) {
            return false;
        }
        self.picture = None;
        self.closing = true;
        true
    }
}

/// Called once the window exists, so a start can show the picture.
pub fn init(app: AppHandle) {
    let _ = APP.set(app);
}

/// The picture and colour `MicrosoftGame.Config` names, if both are sound.
fn splash_of(config: &str) -> Option<(String, String)> {
    let start = config.find("<ShellVisuals")?;
    let tag = &config[start..];
    let tag = &tag[..tag.find('>')?];
    let attribute = |name: &str| {
        let opening = format!(" {name}=\"");
        let at = tag.find(&opening)? + opening.len();
        let value = &tag[at..];
        Some(value[..value.find('"')?].to_string())
    };
    let picture = attribute("SplashScreenImage")?;
    // A plain file in the game's folder, nothing above or beside it.
    let safe = !picture.is_empty()
        && !picture.contains("..")
        && !picture.contains(':')
        && !picture.starts_with(['/', '\\']);
    if !safe {
        return None;
    }
    let colour = attribute("BackgroundColor")
        .filter(|code| {
            code.len() == HEX_COLOUR_LEN
                && code.starts_with('#')
                && code[1..].chars().all(|digit| digit.is_ascii_hexdigit())
        })
        .unwrap_or_else(|| "#000000".into());
    Some((picture, colour))
}

fn kind_of(file: &Path) -> Option<&'static str> {
    match file.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        _ => None,
    }
}

/// Shows the game's splash for the process `pid` just started from `game_dir`, and
/// lets it go once the game's window is up. `running` says whether that process
/// still runs. Returns at once; the rest happens on its own thread.
pub fn cover_start(
    game_dir: &Path,
    pid: u32,
    fullscreen: bool,
    running: impl Fn() -> bool + Send + 'static,
) {
    if !cfg!(windows) {
        return;
    }
    let Some(app) = APP.get().cloned() else {
        return;
    };
    let Some((name, colour)) = std::fs::read_to_string(game_dir.join("MicrosoftGame.Config"))
        .ok()
        .as_deref()
        .and_then(splash_of)
    else {
        return;
    };
    let file = game_dir.join(name);
    let (Some(kind), Ok(bytes)) = (kind_of(&file), std::fs::read(&file)) else {
        return;
    };
    let showing = {
        let mut shown = SHOWN.lock().unwrap();
        DISMISSED.store(false, Ordering::Relaxed);
        shown.begin((bytes, kind, colour))
    };
    std::thread::spawn(move || {
        let Some(window) = open(&app) else {
            SHOWN.lock().unwrap().end(showing);
            return;
        };
        wait_for_game(pid, fullscreen, &running, showing);
        {
            let shown = SHOWN.lock().unwrap();
            if !shown.current(showing) {
                // A newer start shows its own picture in this same window.
                return;
            }
            let _ = window.eval("document.documentElement.classList.add('out')");
        }
        std::thread::sleep(Duration::from_millis(FADE_OUT_MS + FADE_OUT_MARGIN_MS));
        let mut shown = SHOWN.lock().unwrap();
        if shown.end(showing) {
            let _ = window.close();
        }
    });
}

/// The splash window over the primary screen, opened unfocused so the game can take the
/// keyboard. A window still showing an earlier start's picture is reused; one an earlier
/// start already closed is waited out, then a new one is made.
fn open(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    let closing = SHOWN.lock().unwrap().closing;
    if let Some(window) = app.get_webview_window(LABEL) {
        if !closing {
            let _ = window.eval("location.reload()");
            return Some(window);
        }
        let since = Instant::now();
        while app.get_webview_window(LABEL).is_some() {
            if since.elapsed() >= CLOSING_WAIT {
                return None;
            }
            std::thread::sleep(CLOSING_POLL);
        }
    }
    SHOWN.lock().unwrap().closing = false;
    let url = format!("http://{SCHEME}.localhost/").parse().ok()?;
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::CustomProtocol(url))
        .title(crate::core::brand::NAME)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible(false)
        .build()
        .ok()?;
    let monitor = app
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| window.current_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let _ = window.set_position(*monitor.position());
        let _ = window.set_size(*monitor.size());
    }
    let _ = window.show();
    Some(window)
}

/// Waits until the game's window has settled, the game ended, the player clicked
/// the picture, a newer start took over, or the longest wait passed.
fn wait_for_game(pid: u32, fullscreen: bool, running: &impl Fn() -> bool, showing: u64) {
    let started = Instant::now();
    // The picture is up before anything can take it down.
    std::thread::sleep(Duration::from_millis(FADE_IN_MS));
    let mut shown: Option<Instant> = None;
    let mut ready: Option<Instant> = None;
    while started.elapsed() < LONGEST
        && !DISMISSED.load(Ordering::Relaxed)
        && SHOWN.lock().unwrap().current(showing)
        && running()
    {
        match crate::play::fullscreen::game_window(pid) {
            Some(borderless) => {
                let since = *shown.get_or_insert_with(Instant::now);
                let placed = !fullscreen || borderless || since.elapsed() >= FRAME_WAIT;
                if placed && ready.get_or_insert_with(Instant::now).elapsed() >= SETTLE {
                    return;
                }
            }
            None => {
                shown = None;
                ready = None;
            }
        }
        std::thread::sleep(GAME_POLL);
    }
}

/// Serves the splash page, its picture, and the player's click.
pub fn serve(request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let reply = |status: StatusCode, kind: &str, body: Vec<u8>| {
        Response::builder()
            .status(status)
            .header("Content-Type", kind)
            .header("Cache-Control", "no-store")
            .body(Cow::Owned(body))
            .unwrap()
    };
    let shown = SHOWN.lock().unwrap();
    match (request.uri().path(), shown.picture.as_ref()) {
        ("/picture", Some((bytes, kind, _))) => reply(StatusCode::OK, kind, bytes.clone()),
        ("/", Some((_, _, colour))) => reply(
            StatusCode::OK,
            "text/html; charset=utf-8",
            page(colour).into_bytes(),
        ),
        ("/dismiss", _) => {
            DISMISSED.store(true, Ordering::Relaxed);
            reply(StatusCode::NO_CONTENT, "text/plain", Vec::new())
        }
        _ => reply(StatusCode::NOT_FOUND, "text/plain", Vec::new()),
    }
}

/// The picture on its colour, fitted to the screen like the console does. It fades in
/// once decoded (never half drawn) and settles from a hair larger; the `out` class
/// fades it away.
fn page(colour: &str) -> String {
    format!(
        r#"<!doctype html>
<html><head><meta charset="utf-8"><style>
html,body{{margin:0;height:100%;overflow:hidden;background:transparent;cursor:none;user-select:none}}
#s{{position:fixed;inset:0;background:{colour};opacity:0;
  transition:opacity {FADE_IN_MS}ms cubic-bezier(.33,0,.2,1)}}
#s img{{width:100%;height:100%;object-fit:contain;transform:scale(1.015);
  transition:transform 2400ms cubic-bezier(.16,1,.3,1)}}
.in #s{{opacity:1}}
.in #s img{{transform:none}}
.out #s{{opacity:0;transition:opacity {FADE_OUT_MS}ms cubic-bezier(.65,0,.35,1)}}
@media (prefers-reduced-motion:reduce){{#s img{{transform:none;transition:none}}}}
</style></head><body><div id="s"><img alt="" src="/picture"></div><script>
const img=document.querySelector('img');
const show=()=>requestAnimationFrame(()=>document.documentElement.classList.add('in'));
img.decode().then(show,show);
addEventListener('mousedown',()=>fetch('/dismiss').catch(()=>{{}}));
</script></body></html>"#
    )
}

#[test]
fn reads_the_splash_from_the_game_config() {
    let config = r##"<Game><ShellVisuals DefaultDisplayName="Game" Square150x150Logo="logo.png" BackgroundColor="#1a0b2E" SplashScreenImage="xbs_splash.png" StoreLogo="store.png" /></Game>"##;
    assert_eq!(
        splash_of(config),
        Some(("xbs_splash.png".into(), "#1a0b2E".into()))
    );
    let plain = r#"<ShellVisuals SplashScreenImage="art\splash.png" BackgroundColor="black"/>"#;
    assert_eq!(
        splash_of(plain),
        Some(("art\\splash.png".into(), "#000000".into()))
    );
    for bad in ["..\\up.png", "C:\\x.png", "/etc/x.png", ""] {
        let config = format!(r#"<ShellVisuals SplashScreenImage="{bad}"/>"#);
        assert_eq!(splash_of(&config), None, "{bad}");
    }
    assert_eq!(
        splash_of(r#"<ShellVisuals Square44x44Logo="a.png"/>"#),
        None
    );
    assert_eq!(kind_of(Path::new("a.PNG")), Some("image/png"));
    assert_eq!(kind_of(Path::new("a.gif")), None);
}

#[test]
fn the_page_carries_the_colour_and_fades() {
    let html = page("#123456");
    assert!(html.contains("background:#123456"));
    assert!(html.contains(&format!("{FADE_OUT_MS}ms")));
}

#[test]
fn an_older_showing_never_ends_a_newer_one() {
    let picture = || (vec![1u8], "image/png", "#000000".to_string());
    let mut shown = Showing::new();
    let first = shown.begin(picture());
    assert!(shown.current(first));
    // An F1 restart starts a second showing before the first one's thread ends.
    let second = shown.begin(picture());
    assert!(!shown.current(first));
    assert!(
        !shown.end(first),
        "the first showing must leave the second's window"
    );
    assert!(shown.picture.is_some() && !shown.closing);
    assert!(shown.end(second));
    assert!(shown.picture.is_none() && shown.closing);
    // Ending twice does nothing more; a later start is current again.
    let third = shown.begin(picture());
    assert!(!shown.end(second));
    assert!(shown.current(third) && shown.picture.is_some());
}
