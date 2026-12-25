// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! The in-game bar: a thin strip at the top of the game's screen while it plays, with the
//! build's name, how long it has run, Show launcher and Stop. It shows only while the game
//! has the keyboard (so it goes with the game behind another window), never takes the
//! keyboard itself, and Ctrl+Shift+H hides it or brings it back. The player turns it on in
//! Settings › Shaders and launch; it is off by default, as an always-on-top window over a fullscreen game
//! is something to ask for.
//!
//! The page is the launcher's own (`src/features/overlay`), told apart by this window's
//! label; it asks `info` once a second and sends the two buttons back (main.rs).
//!
//! Windows only: elsewhere the game's window cannot be followed, and nothing opens.
//! Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), launcher/src/shell/FloatingBar.cpp.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "ingame-bar";

/// The bar's size and its gap from the top of the screen, in logical pixels. Kept in step
/// with the page's layout.
const WIDTH: f64 = 520.0;
const HEIGHT: f64 = 40.0;
const TOP_GAP: f64 = 12.0;
/// How often the game's window and the hot key are looked at.
const POLL: Duration = Duration::from_millis(250);
/// A built commit is at least this many hex characters (a release's tag is shorter or not hex).
const COMMIT_MIN_CHARS: usize = 12;
/// How many of a commit's characters the bar shows.
const SHORT_COMMIT_CHARS: usize = 7;
/// The most characters of a release's tag the bar shows.
const TAG_MAX_CHARS: usize = 32;

static APP: OnceLock<AppHandle> = OnceLock::new();
static SHOWN: Mutex<Showing> = Mutex::new(Showing::new());

/// What the bar's page shows.
#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct Info {
    /// The build's name, as the library shows it.
    name: String,
    /// The build's version: a short commit or a release's tag; none for a build found on the PC.
    build: Option<String>,
    /// When Play started the game, in milliseconds since 1970: the page counts the time from it.
    started_at: u64,
    /// The player pressed Stop: the game is closing.
    stopping: bool,
    /// Ctrl+Shift+H works (another program may hold those keys).
    hotkey: bool,
}

struct Showing {
    /// Which showing is current: an F1 restart's new start takes over from the old one.
    generation: u64,
    info: Option<Info>,
    /// Hidden with Ctrl+Shift+H.
    hidden: bool,
}

impl Showing {
    const fn new() -> Self {
        Self {
            generation: 0,
            info: None,
            hidden: false,
        }
    }

    fn begin(&mut self, info: Info) -> u64 {
        // A restart keeps what the player chose: hidden stays hidden.
        if self.info.is_none() {
            self.hidden = false;
        }
        self.generation += 1;
        self.info = Some(info);
        self.generation
    }

    fn current(&self, showing: u64) -> bool {
        self.generation == showing && self.info.is_some()
    }

    /// Ends `showing` if it is still current; false when a newer one took over.
    fn end(&mut self, showing: u64) -> bool {
        if !self.current(showing) {
            return false;
        }
        self.info = None;
        self.hidden = false;
        true
    }
}

/// Called once the launcher's window exists, so Play can open the bar.
pub fn init(app: AppHandle) {
    let _ = APP.set(app);
}

/// Now, in milliseconds since 1970: when a Play started.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The version shown beside the name: a commit's first seven characters, a release's tag as
/// it is, nothing for a build found on the PC (`local`) or none recorded.
pub fn build_label(built: Option<&str>) -> Option<String> {
    let built = built?.trim();
    if built.is_empty() || built == "local" {
        return None;
    }
    let commit = built.len() >= COMMIT_MIN_CHARS && built.chars().all(|c| c.is_ascii_hexdigit());
    Some(if commit {
        built[..SHORT_COMMIT_CHARS].to_string()
    } else {
        built.chars().take(TAG_MAX_CHARS).collect()
    })
}

/// What the page shows; none when no game is followed.
pub fn info() -> Option<Info> {
    SHOWN.lock().unwrap().info.clone()
}

/// The player pressed Stop on the bar: it says so until the game has closed.
pub fn mark_stopping() {
    if let Some(info) = SHOWN.lock().unwrap().info.as_mut() {
        info.stopping = true;
    }
}

/// Brings the launcher's window to the front (the game goes behind it, and the bar with it).
pub fn show_launcher(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.unminimize();
        let _ = main.set_focus();
    }
}

/// The player left their server and the game has closed: the launcher is what they look at next.
pub fn show_after_the_game() {
    if let Some(app) = APP.get() {
        show_launcher(app);
    }
}

/// Follows the game process `pid` that Play just started: the bar shows over its window
/// while it has the keyboard, until `running` says the game has ended. Returns at once.
pub fn follow(
    pid: u32,
    name: String,
    build: Option<String>,
    started_at: u64,
    running: impl Fn() -> bool + Send + 'static,
) {
    if !cfg!(windows) {
        return;
    }
    let Some(app) = APP.get().cloned() else {
        return;
    };
    let showing = SHOWN.lock().unwrap().begin(Info {
        name,
        build,
        started_at,
        stopping: false,
        hotkey: false,
    });
    std::thread::spawn(move || watch(&app, pid, showing, &running));
}

fn watch(app: &AppHandle, pid: u32, showing: u64, running: &impl Fn() -> bool) {
    let mut hotkey: Option<crate::platform::Hotkey> = None;
    let mut window: Option<isize> = None;
    let mut placed: Option<Rect> = None;
    let mut visible = false;
    while SHOWN.lock().unwrap().current(showing) && running() {
        // An F1 restart's old watcher may still hold the keys for a moment: asked again.
        if hotkey.is_none() {
            hotkey = crate::platform::Hotkey::ctrl_shift('H');
            if let Some(info) = SHOWN.lock().unwrap().info.as_mut() {
                info.hotkey = hotkey.is_some();
            }
        }
        let pressed = match &hotkey {
            Some(keys) => keys.pressed(POLL),
            None => {
                std::thread::sleep(POLL);
                false
            }
        };
        let hidden = {
            let mut shown = SHOWN.lock().unwrap();
            if !shown.current(showing) {
                break;
            }
            if pressed {
                shown.hidden = !shown.hidden;
            }
            shown.hidden
        };
        let ours = window.unwrap_or(0);
        let game = crate::play::fullscreen::game_rect(pid);
        // The game's own splash covers the start: the bar waits for it to go.
        let splash = app
            .get_webview_window(crate::window::splash::LABEL)
            .is_some();
        let wanted = !hidden && !splash && crate::platform::in_front(pid, ours);
        // A click on the bar leaves the keyboard with the game; should the system hand it
        // to the bar anyway, it goes back to the game.
        if ours != 0 && crate::platform::is_front(ours) {
            crate::play::fullscreen::focus_game(pid);
        }
        let (Some(game), true) = (game, wanted) else {
            if visible {
                if let Some(hwnd) = window {
                    crate::platform::hide_bar(hwnd);
                }
                visible = false;
            }
            continue;
        };
        if window.is_none() {
            window = open(app);
        }
        let Some(hwnd) = window else {
            continue;
        };
        let monitors = monitors(app);
        let Some(target) = place(game, &monitors) else {
            continue;
        };
        if !visible || placed != Some(target) {
            crate::platform::show_bar(hwnd, target);
            placed = Some(target);
            visible = true;
        }
    }
    let ended = SHOWN.lock().unwrap().end(showing);
    if ended {
        if let Some(window) = app.get_webview_window(LABEL) {
            let _ = window.close();
        }
    }
}

/// The bar's window, made hidden and unfocused; an earlier start's (an F1 restart's) is
/// reused. Its native handle, which the system calls below take.
fn open(app: &AppHandle) -> Option<isize> {
    if let Some(window) = app.get_webview_window(LABEL) {
        return Some(native(&window)).filter(|hwnd| *hwnd != 0);
    }
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title(crate::core::brand::NAME)
        .inner_size(WIDTH, HEIGHT)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build()
        .ok()?;
    let hwnd = native(&window);
    crate::platform::keep_unfocused(hwnd);
    Some(hwnd).filter(|hwnd| *hwnd != 0)
}

#[cfg(windows)]
fn native(window: &tauri::WebviewWindow) -> isize {
    window.hwnd().map_or(0, |hwnd| hwnd.0 as isize)
}

#[cfg(not(windows))]
fn native(_window: &tauri::WebviewWindow) -> isize {
    0
}

/// A screen rectangle in pixels: left, top, width, height.
pub type Rect = (i32, i32, i32, i32);

/// The screens: their rectangles in pixels and their scale.
fn monitors(app: &AppHandle) -> Vec<(Rect, f64)> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|monitor| {
            let (position, size) = (monitor.position(), monitor.size());
            let rect = (
                position.x,
                position.y,
                i32::try_from(size.width).unwrap_or(i32::MAX),
                i32::try_from(size.height).unwrap_or(i32::MAX),
            );
            (rect, monitor.scale_factor())
        })
        .collect()
}

/// Where the bar goes for a game window at `game`: centred at the top of the screen that
/// holds the middle of the game (else the one it overlaps most), in that screen's scale.
fn place(game: Rect, monitors: &[(Rect, f64)]) -> Option<Rect> {
    let (middle_x, middle_y) = (game.0 + game.2 / 2, game.1 + game.3 / 2);
    let contains = |rect: &Rect| {
        middle_x >= rect.0
            && middle_x < rect.0 + rect.2
            && middle_y >= rect.1
            && middle_y < rect.1 + rect.3
    };
    let overlap = |rect: &Rect| {
        let width = (game.0 + game.2).min(rect.0 + rect.2) - game.0.max(rect.0);
        let height = (game.1 + game.3).min(rect.1 + rect.3) - game.1.max(rect.1);
        i64::from(width.max(0)) * i64::from(height.max(0))
    };
    let (screen, scale) = monitors
        .iter()
        .find(|(rect, _)| contains(rect))
        .or_else(|| monitors.iter().max_by_key(|(rect, _)| overlap(rect)))?;
    let pixels = |logical: f64| (logical * scale).round() as i32;
    let (width, height) = (pixels(WIDTH).min(screen.2), pixels(HEIGHT));
    Some((
        screen.0 + (screen.2 - width) / 2,
        screen.1 + pixels(TOP_GAP),
        width,
        height,
    ))
}

#[test]
fn the_bar_sits_at_the_top_middle_of_the_games_screen() {
    let left = ((0, 0, 1920, 1080), 1.0);
    let right = ((1920, -200, 2560, 1440), 1.5);
    // A fullscreen game on the second screen, scaled 150 %.
    assert_eq!(
        place((1920, -200, 2560, 1440), &[left, right]),
        Some((1920 + (2560 - 780) / 2, -200 + 18, 780, 60))
    );
    // A window whose middle is on the first screen.
    assert_eq!(
        place((100, 100, 1280, 720), &[left, right]),
        Some(((1920 - 520) / 2, 12, 520, 40))
    );
    // Its middle off every screen: the one it overlaps most.
    assert_eq!(
        place((1800, 1000, 400, 400), &[left, right]).map(|r| r.0),
        Some(1920 + (2560 - 780) / 2)
    );
    assert_eq!(place((0, 0, 10, 10), &[]), None);
}

#[test]
fn the_version_is_short() {
    assert_eq!(
        build_label(Some("0123456789abcdef0123456789abcdef01234567\n")),
        Some("0123456".into())
    );
    assert_eq!(build_label(Some("v1.4.2")), Some("v1.4.2".into()));
    assert_eq!(build_label(Some("local")), None);
    assert_eq!(build_label(Some("  ")), None);
    assert_eq!(build_label(None), None);
}

#[test]
fn a_restart_keeps_the_bar_and_its_choice() {
    let info = |name: &str| Info {
        name: name.into(),
        build: None,
        started_at: 1,
        stopping: false,
        hotkey: false,
    };
    let mut shown = Showing::new();
    let first = shown.begin(info("a"));
    shown.hidden = true;
    // The F1 menu's restart: a new start before the first watcher ends.
    let second = shown.begin(info("a"));
    assert!(shown.hidden, "hidden stays hidden across a restart");
    assert!(
        !shown.end(first),
        "the old watcher leaves the new one's bar"
    );
    assert!(shown.current(second));
    assert!(shown.end(second));
    assert!(shown.info.is_none() && !shown.hidden);
    // The next Play starts shown again.
    let mut shown = Showing::new();
    shown.hidden = true;
    let third = shown.begin(info("b"));
    assert!(!shown.hidden && shown.current(third));
}
