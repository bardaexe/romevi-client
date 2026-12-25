// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Profile prompts: a game server asks for some of the player's ROME VI profile
//! (`GetPlayerProfile` in its scripts), and the player decides, here and in the game at once.
//!
//! 1. The server names the portal's request on the lease, in its answers to the launcher's pings
//!    (`profile_asks`, request ids), once the launcher said it shows prompts (`"features":
//!    ["profile-ask"]` when it opened the lease, [`FEATURE`]). An older launcher says nothing,
//!    and the server answers from the player's stored decisions alone.
//! 2. The launcher reads each request from the portal (`GET /api/v1/launcher/profile-requests/{id}`):
//!    the server's name as the portal lists it, never anything the server sent, the fields, and
//!    the seconds left. The prompt goes in the snapshot (the window's dialog) and the window comes
//!    to the front, above every other window, until the prompt is answered, closed or expired.
//! 3. The game asks the launcher about once a second (`profile-prompt` on its pipe, online.rs) and
//!    shows the same prompt on a page of its own, with the words in the player's language
//!    ([`game_prompt`]). Its answer comes back on the pipe (`profile-answer`).
//! 4. The first answer, from either, goes to the portal (`POST` the same address) and closes the
//!    prompt in both. Closing the prompt is an answer too (`dismiss`): nothing is decided.
//!
//! Profile values never pass through the launcher: only the server's name and the fields' names.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

/// What a launcher that shows profile prompts says it has, opening a lease.
pub(crate) const FEATURE: &str = "profile-ask";
/// The fields a server may ask for, in the order they are shown. `screenshots` is a permission:
/// the server may take photos of the player's game.
pub(crate) const FIELDS: [&str; 6] = [
    "avatar",
    "username",
    "nickname",
    "email",
    "about",
    "screenshots",
];
/// The fields every server gets: shown as always shared, and shared in every answer.
pub(crate) const ALWAYS_SHARED: [&str; 3] = ["avatar", "username", "nickname"];
/// The longest a prompt stays: the portal's two minutes.
const LONGEST: Duration = Duration::from_secs(120);
/// The most requests remembered as read, so a ping that lists one again does not read it again.
const REMEMBERED: usize = 64;
/// The longest request id, in bytes.
const REQUEST_ID_MAX_LEN: usize = 64;
/// The most requests one lease answer may name.
const ASKS_MAX: usize = 8;
/// The longest server name shown in a prompt, in characters.
const SERVER_NAME_MAX_CHARS: usize = 100;

/// A prompt the player is answering.
#[derive(Clone, Debug, PartialEq)]
struct Prompt {
    id: String,
    /// The server's name as the portal lists it.
    server: String,
    fields: Vec<String>,
    email_verified: bool,
    until: Instant,
}

/// The prompt as the window shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct PromptView {
    pub id: String,
    pub server: String,
    pub fields: Vec<String>,
    pub email_verified: bool,
    /// Seconds left to answer.
    pub expires_in: u64,
}

/// The player's answer, from the window or the game.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(crate) struct Answer {
    pub id: String,
    /// The fields shared; every other one asked about is refused.
    #[serde(default)]
    pub share: Vec<String>,
    /// "Don't ask again for this server".
    #[serde(default)]
    pub never_ask: bool,
    /// Closed without an answer.
    #[serde(default)]
    pub dismiss: bool,
}

#[derive(Default)]
struct Book {
    /// Open prompts, oldest first; the window and the game show the first.
    prompts: Vec<Prompt>,
    /// Requests read (or being read), newest last.
    seen: VecDeque<String>,
    /// The window was brought to the front for a prompt and is still on top.
    raised: bool,
}

impl Book {
    /// The ids a ping listed that are new: remembered, to be read once.
    fn heard(&mut self, asks: &[String]) -> Vec<String> {
        let mut new = Vec::new();
        for id in asks {
            if self.seen.contains(id) {
                continue;
            }
            self.seen.push_back(id.clone());
            while self.seen.len() > REMEMBERED {
                self.seen.pop_front();
            }
            new.push(id.clone());
        }
        new
    }

    /// Reading the request failed: it may be read again at the next ping.
    fn unread(&mut self, id: &str) {
        self.seen.retain(|seen| seen != id);
    }

    fn add(&mut self, prompt: Prompt) {
        if !self.prompts.iter().any(|p| p.id == prompt.id) {
            self.prompts.push(prompt);
        }
    }

    /// Drops the prompts whose time is up; whether any was.
    fn expire(&mut self, now: Instant) -> bool {
        let before = self.prompts.len();
        self.prompts.retain(|p| p.until > now);
        self.prompts.len() != before
    }

    fn current(&mut self, now: Instant) -> Option<PromptView> {
        self.expire(now);
        self.prompts.first().map(|prompt| PromptView {
            id: prompt.id.clone(),
            server: prompt.server.clone(),
            fields: prompt.fields.clone(),
            email_verified: prompt.email_verified,
            expires_in: prompt
                .until
                .saturating_duration_since(now)
                .as_secs_f64()
                .ceil() as u64,
        })
    }

    fn take(&mut self, id: &str) -> Option<Prompt> {
        let at = self.prompts.iter().position(|p| p.id == id)?;
        Some(self.prompts.remove(at))
    }
}

static BOOK: Mutex<Book> = Mutex::new(Book {
    prompts: Vec::new(),
    seen: VecDeque::new(),
    raised: false,
});
static APP: OnceLock<AppHandle> = OnceLock::new();

fn book() -> std::sync::MutexGuard<'static, Book> {
    BOOK.lock().unwrap_or_else(|e| e.into_inner())
}

/// A request id as the portal makes them (a UUID): nothing else is put in an address.
fn request_id(text: &str) -> Option<&str> {
    (!text.is_empty()
        && text.len() <= REQUEST_ID_MAX_LEN
        && text.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
    .then_some(text)
}

/// The requests a lease answer names (`profile_asks`).
fn asks_of(reply: &Value) -> Vec<String> {
    reply["profile_asks"]
        .as_array()
        .map(|asks| {
            asks.iter()
                .filter_map(|id| request_id(id.as_str()?))
                .take(ASKS_MAX)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// The portal's request `id` (`{server: {id, name}, fields, email_verified, expires_in}`) as a
/// prompt; none when it asks about nothing this launcher knows.
fn prompt_of(id: &str, value: &Value, now: Instant) -> Option<Prompt> {
    let fields: Vec<String> = FIELDS
        .iter()
        .copied()
        .filter(|field| {
            value["fields"]
                .as_array()
                .is_some_and(|asked| asked.iter().any(|a| a.as_str() == Some(*field)))
        })
        .map(str::to_owned)
        .collect();
    let server: String = value["server"]["name"]
        .as_str()?
        .chars()
        .filter(|c| !c.is_control())
        .take(SERVER_NAME_MAX_CHARS)
        .collect();
    let left = value["expires_in"]
        .as_u64()
        .map_or(LONGEST, Duration::from_secs)
        .min(LONGEST);
    if fields.is_empty() || server.trim().is_empty() || left.is_zero() {
        return None;
    }
    Some(Prompt {
        id: id.to_owned(),
        server,
        fields,
        email_verified: value["email_verified"].as_bool().unwrap_or(false),
        until: now + left,
    })
}

/// Called once the window exists: prompts may bring it to the front, and a prompt's time running
/// out closes it.
pub(crate) fn init(app: AppHandle) {
    if APP.set(app).is_err() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("romevi-profile-prompts".into())
        .spawn(|| loop {
            std::thread::sleep(Duration::from_secs(1));
            let expired = book().expire(Instant::now());
            if expired {
                changed();
            }
        });
}

/// What the server said in a lease answer: requests the player is being asked about now are
/// read from the portal (each once), on threads of their own.
pub(crate) fn lease_said(reply: Option<&Value>) {
    let Some(reply) = reply else { return };
    let asks = asks_of(reply);
    if asks.is_empty() {
        return;
    }
    for id in book().heard(&asks) {
        let _ = std::thread::Builder::new()
            .name("romevi-profile-request".into())
            .spawn(move || read(&id));
    }
}

fn read(id: &str) {
    match super::account::profile_request(id) {
        Ok(Some(value)) => {
            if let Some(prompt) = prompt_of(id, &value, Instant::now()) {
                book().add(prompt);
                changed();
            }
        }
        // Answered or expired already, or not this player's.
        Ok(None) => {}
        Err(_) => book().unread(id),
    }
}

/// The prompt the window shows; none when nothing is asked.
pub(crate) fn current() -> Option<PromptView> {
    book().current(Instant::now())
}

/// The player's answer, from the window or the game: the prompt closes in both, and the answer
/// goes to the portal. A prompt already answered or expired takes no answer, quietly.
pub(crate) fn answer(answer: &Answer) -> Result<(), String> {
    let Some(prompt) = book().take(&answer.id) else {
        return Ok(());
    };
    changed();
    let share = shared(&prompt.fields, answer);
    let body = json!({
        "share": share,
        "never_ask": answer.never_ask && !answer.dismiss,
        "dismiss": answer.dismiss,
    });
    super::account::answer_profile_request(&prompt.id, &body).inspect_err(|_| {
        // Not sent: the player may answer again while there is time.
        if prompt.until > Instant::now() {
            book().prompts.insert(0, prompt.clone());
            changed();
        }
    })
}

/// The fields an answer shares of those asked: the ones every server gets, and the ones the
/// player ticked unless they closed the prompt.
fn shared<'a>(fields: &'a [String], answer: &Answer) -> Vec<&'a str> {
    fields
        .iter()
        .filter(|field| {
            ALWAYS_SHARED.contains(&field.as_str())
                || (!answer.dismiss && answer.share.contains(field))
        })
        .map(String::as_str)
        .collect()
}

/// Whether the launcher has a window to ask the player in (not `romevi cli`).
pub(super) fn has_window() -> bool {
    APP.get().is_some()
}

/// The window shows what changed, and comes to the front for a new prompt, a profile prompt or
/// the question before a join downloads a server's files ([`super::asset_prompt`]), or goes back
/// among the other windows when none is left.
pub(super) fn changed() {
    let Some(app) = APP.get() else { return };
    let asking = current().is_some() || super::asset_prompt::a_join_asks();
    let raise = {
        let mut book = book();
        let was = std::mem::replace(&mut book.raised, asking);
        (asking, was)
    };
    if let Some(window) = app.get_webview_window("main") {
        match raise {
            (true, false) => bring_to_front(&window),
            (false, true) => {
                let _ = window.set_always_on_top(false);
                let _ = window.request_user_attention(None);
            }
            _ => {}
        }
    }
    let _ = app.emit("launcher://changed", ());
}

/// The windows show what is new now.
pub(crate) fn tell_window() {
    if let Some(app) = APP.get() {
        let _ = app.emit("launcher://changed", ());
    }
}

/// Above every other window, with the keyboard. Windows gives the foreground only to the program
/// the player last used, so: the window shows and leaves the taskbar (`unminimize`), goes on top
/// of all windows (`set_always_on_top`, which needs no foreground), takes the focus
/// (`set_focus`: tao's own way past the foreground lock, a synthetic Alt press before
/// `SetForegroundWindow`), and flashes in the taskbar until the player looks
/// (`request_user_attention`), for when the system still refuses. A game in exclusive fullscreen
/// may still cover it; the game shows the prompt itself.
fn bring_to_front(window: &tauri::WebviewWindow) {
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_always_on_top(true);
    let _ = window.set_focus();
    let _ = window.request_user_attention(Some(tauri::UserAttentionType::Critical));
}

/// What the game's `profile-prompt` is answered: `{prompt: null}`, or the prompt with the words
/// to show it in, in the player's language (`text`; the game has English for any left out).
pub(crate) fn game_prompt() -> Value {
    json!({ "prompt": current().map(|prompt| {
        json!({
            "id": prompt.id,
            "server": prompt.server,
            "fields": prompt.fields,
            "email_verified": prompt.email_verified,
            "expires_in": prompt.expires_in,
            "text": game_text(),
            "rtl": crate::core::i18n::current().is_some_and(|pack| pack.rtl),
        })
    }) })
}

/// The game page's words. `{server}` and `{seconds}` stay for the page to fill.
fn game_text() -> Value {
    use crate::core::i18n::localize;
    json!({
        "title": localize(msg_str!("Share your ROME VI profile?")),
        "asks": localize(&msg!("{server} asks to see:", server = "{server}")),
        "avatar": localize(msg_str!("Your picture")),
        "username": localize(msg_str!("Your username")),
        "nickname": localize(msg_str!("Your nickname")),
        "email": localize(msg_str!("Your email address")),
        "about": localize(msg_str!("About you")),
        "screenshots": localize(msg_str!("Screenshots of your game")),
        "always": localize(msg_str!("Always shared")),
        "screenshots_warning": localize(msg_str!(
            "Screenshots let the server take pictures of your game's screen while you play, without asking each time."
        )),
        "email_warning": localize(msg_str!(
            "Your email address lets the server's owner contact you outside the game. Share it only with a server you trust."
        )),
        "never_ask": localize(msg_str!("Don't ask again for this server")),
        "share": localize(msg_str!("Share")),
        "refuse": localize(msg_str!("Don't share")),
        "later": localize(msg_str!("You can change this at any time on the ROME VI portal.")),
        "seconds": localize(&msg!("{seconds} s left", seconds = "{seconds}")),
        "close": localize(msg_str!("Close")),
    })
}

/// How the player's answer from the game is taken ([`answer`]).
type Answerer = Box<dyn Fn(&Answer) -> Result<(), String> + Send + Sync>;

/// The profile prompts the game shows and answers (this module; tests replace them).
pub(crate) struct Prompts {
    /// What `profile-prompt` is answered.
    pub prompt: Box<dyn Fn() -> Value + Send + Sync>,
    /// The player's answer, given in the game.
    pub answer: Answerer,
}

impl Prompts {
    pub(super) fn launchers() -> Self {
        Self {
            prompt: Box::new(game_prompt),
            answer: Box::new(answer),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0193b7d2-aaaa-7000-8000-000000000001";

    fn request() -> Value {
        json!({ "id": ID, "server": { "id": "0193b7d2-4c1e-7a00-8f00-00000000beef", "name": "Vice Roleplay" },
            "fields": ["email", "nickname", "password"], "email_verified": true, "expires_in": 118 })
    }

    #[test]
    fn a_lease_answer_names_the_requests_to_read_once_each() {
        let mut book = Book::default();
        let reply = json!({ "sequence": 3, "players": 2,
            "profile_asks": [ID, "not an id!", 7, "0193b7d2-aaaa-7000-8000-000000000002"] });
        let asks = asks_of(&reply);
        assert_eq!(asks, [ID, "0193b7d2-aaaa-7000-8000-000000000002"]);
        assert_eq!(book.heard(&asks), asks);
        // The next ping lists them again while the player decides: nothing new.
        assert!(book.heard(&asks).is_empty());
        // A read that failed is read again.
        book.unread(ID);
        assert_eq!(book.heard(&asks), [ID]);
        // A server that does not list any (an older one, or none open).
        assert!(asks_of(&json!({ "sequence": 4 })).is_empty());
    }

    #[test]
    fn the_portals_request_becomes_the_prompt_shown() {
        let now = Instant::now();
        let prompt = prompt_of(ID, &request(), now).unwrap();
        // Known fields only, in the portal's order of display.
        assert_eq!(prompt.fields, ["nickname", "email"]);
        assert_eq!(prompt.server, "Vice Roleplay");
        assert!(prompt.email_verified);
        assert_eq!(prompt.until, now + Duration::from_secs(118));
        // Never longer than two minutes; nothing to ask, or no name: no prompt.
        let mut long = request();
        long["expires_in"] = json!(9999);
        assert_eq!(prompt_of(ID, &long, now).unwrap().until, now + LONGEST);
        assert!(prompt_of(
            ID,
            &json!({ "server": { "name": "x" }, "fields": ["password"] }),
            now
        )
        .is_none());
        assert!(prompt_of(ID, &json!({ "server": {}, "fields": ["about"] }), now).is_none());
    }

    #[test]
    fn an_answer_always_shares_the_names_every_server_gets() {
        let fields: Vec<String> = ["avatar", "nickname", "email", "screenshots"]
            .map(String::from)
            .to_vec();
        let answer = |share: &[&str], dismiss: bool| Answer {
            id: ID.into(),
            share: share.iter().map(|f| (*f).to_owned()).collect(),
            never_ask: false,
            dismiss,
        };
        // Refused: the picture and the nickname still go.
        assert_eq!(shared(&fields, &answer(&[], false)), ["avatar", "nickname"]);
        assert_eq!(
            shared(&fields, &answer(&["screenshots"], false)),
            ["avatar", "nickname", "screenshots"]
        );
        // Closed: nothing the player decides goes.
        assert_eq!(
            shared(&fields, &answer(&["email"], true)),
            ["avatar", "nickname"]
        );
    }

    #[test]
    fn the_first_prompt_shows_until_answered_or_expired() {
        let now = Instant::now();
        let mut book = Book::default();
        book.add(prompt_of(ID, &request(), now).unwrap());
        book.add(prompt_of(ID, &request(), now).unwrap());
        let mut second = request();
        second["expires_in"] = json!(30);
        book.add(prompt_of("bb-2", &second, now).unwrap());
        let shown = book.current(now + Duration::from_millis(500)).unwrap();
        assert_eq!((shown.id.as_str(), shown.expires_in), (ID, 118));
        // Answered (in the window or the game): the next one shows.
        assert!(book.take(ID).is_some());
        assert!(book.take(ID).is_none(), "an answer counts once");
        assert_eq!(book.current(now).unwrap().id, "bb-2");
        // Its time is up: none.
        assert!(book.current(now + Duration::from_secs(30)).is_none());
    }

    #[test]
    fn the_game_gets_the_prompt_with_its_words() {
        assert_eq!(game_prompt(), json!({ "prompt": null }));
        let text = game_text();
        for key in [
            "title",
            "asks",
            "avatar",
            "username",
            "nickname",
            "email",
            "about",
            "screenshots",
            "always",
            "screenshots_warning",
            "email_warning",
            "never_ask",
            "share",
            "refuse",
            "later",
            "seconds",
            "close",
        ] {
            assert!(text[key].as_str().is_some_and(|t| !t.is_empty()), "{key}");
        }
        // The page fills these in itself.
        assert_eq!(text["asks"], "{server} asks to see:");
        assert_eq!(text["seconds"], "{seconds} s left");
        // Small enough for the game's pipe, whose lines are at most 8 KiB.
        assert!(text.to_string().len() < 3000);
    }
}
