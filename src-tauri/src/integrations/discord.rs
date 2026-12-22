// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Discord Rich Presence: what the player is doing, on their Discord profile, while Settings ›
//! General › "Show what I'm playing on Discord" is on (the default).
//!
//! - In the launcher: "In the launcher".
//! - A build of the list being played (a custom build is "a custom build", so a private
//!   repository never shows), and for how long.
//! - On a ROME VI server: the server's name, how many play there of how many it takes, for how
//!   long, and a "View server" button to its page on the portal. The server's scripts may set
//!   their own lines, pictures, buttons and even Discord application ([`Custom`], romevi-server's
//!   `SetRichPresence` family); what they leave unset stays ROME VI's.
//!
//! The launcher, not the game, speaks to Discord: it stays open while the game plays, holds the
//! player's setting, and already hears from the server every two seconds through the lease
//! (online::join). The server's part arrives in the lease's answers, and is checked again here
//! as it came from a server, not from us.
//!
//! The launcher speaks to the Discord app over its local IPC (a named pipe on Windows, a socket
//! elsewhere: `platform::discord_ipc`) with Discord's framed JSON ([`link`]). No library, and
//! nothing goes anywhere but to the Discord app on this PC. Without Discord nothing fails and
//! nothing is logged.
//!
//! One thread does the talking and waits on nothing the window or a job waits on ([`Speaker`]).
//! It connects when Discord is there, tries again every [`RETRY`] while it is not, and sends the
//! activity again every [`RESEND`] so a Discord started or restarted later shows it too. A change
//! of the same kind (a server's text, its player count) waits until [`MIN_GAP`] has passed since
//! the last one, so a busy server cannot flood Discord.
//!
//! ROME VI's own presence needs [`brand::DISCORD_APP_ID`]; without it only a server with its own
//! application shows anything. That, and Discord refusing an application or an activity, goes to
//! the launcher's log (stderr) once each.

use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::core::brand;

mod link;

use link::{Link, Missed};

/// The most buttons Discord shows under an activity.
const MAX_BUTTONS: usize = 2;
/// How often a missing Discord is looked for again.
const RETRY: Duration = Duration::from_secs(20);
/// How often an unchanged activity is sent again (Discord allows 5 in 20 seconds).
const RESEND: Duration = Duration::from_secs(60);
/// The least time between two changes of the same kind (Discord asks for one per 15 seconds).
const MIN_GAP: Duration = Duration::from_secs(15);
/// Discord shows at most 128 characters of a line.
const LINE_MAX: usize = 120;

/// What the player is doing, as Discord is told.
#[derive(Clone, Debug, PartialEq)]
enum Doing {
    Launcher,
    /// A game plays: the listed project's name (none: a custom build), and since when (Unix
    /// seconds).
    Playing {
        name: Option<String>,
        since: u64,
    },
    /// On a ROME VI server.
    Server(Box<OnServer>),
}

impl Doing {
    /// Changes between kinds go to Discord at once; changes within one wait [`MIN_GAP`].
    fn kind(&self) -> u8 {
        match self {
            Doing::Launcher => 0,
            Doing::Playing { .. } => 1,
            Doing::Server(_) => 2,
        }
    }
}

/// The server the game plays on.
#[derive(Clone, Debug, PartialEq)]
struct OnServer {
    /// The portal's id for it (a UUID), for the "View server" button; empty: no button.
    id: String,
    name: String,
    players: u32,
    capacity: u32,
    since: u64,
    /// What its scripts set, checked.
    custom: Option<Custom>,
}

/// A server's own presence, as romevi-server sends it in its lease answers (`"presence"`). Every
/// field is optional; a field that breaks a rule is left out, the others stay.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Custom {
    app_id: Option<String>,
    details: Option<String>,
    state: Option<String>,
    large_image: Option<String>,
    large_text: Option<String>,
    small_image: Option<String>,
    small_text: Option<String>,
    buttons: Vec<(String, String)>,
}

/// The rules, the same as romevi-server's `presence.rs`: Discord's own limits, and a size that
/// fits the lease's answer.
mod rules {
    /// A Discord application ID (a snowflake) has 17 to 20 digits.
    const APP_ID_DIGITS: std::ops::RangeInclusive<usize> = 17..=20;
    /// A line's length in characters.
    const TEXT_CHARS: std::ops::RangeInclusive<usize> = 2..=128;
    /// The most bytes of a line or an image's key or address.
    const TEXT_MAX_BYTES: usize = 256;
    /// The most characters of a button's label.
    pub const LABEL_MAX_CHARS: usize = 32;
    /// The most bytes of a button's label.
    const LABEL_MAX_BYTES: usize = 96;
    /// The most characters of a button's address.
    const URL_MAX_LEN: usize = 512;
    /// The shortest host an https address may have after `https://`, in bytes.
    const HOST_MIN_LEN: usize = 3;

    /// A Discord application ID: a snowflake, 17 to 20 digits.
    pub fn app_id(text: &str) -> bool {
        APP_ID_DIGITS.contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
    }

    /// A line (details, state, an image's text): 2 to 128 characters, at most 256 bytes, no
    /// control characters.
    pub fn text(text: &str) -> bool {
        let chars = text.chars().count();
        TEXT_CHARS.contains(&chars)
            && text.len() <= TEXT_MAX_BYTES
            && !text.chars().any(char::is_control)
    }

    /// An image: one of the application's asset keys, or an https address.
    pub fn image(text: &str) -> bool {
        text.len() <= TEXT_MAX_BYTES
            && (https(text)
                || (!text.is_empty()
                    && text
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))))
    }

    /// A button's label: 1 to 32 characters, at most 96 bytes, no control characters.
    pub fn label(text: &str) -> bool {
        let chars = text.chars().count();
        (1..=LABEL_MAX_CHARS).contains(&chars)
            && text.len() <= LABEL_MAX_BYTES
            && !text.chars().any(char::is_control)
    }

    /// A button's address: https, at most 512 characters, printable ASCII without quotes,
    /// backslashes or spaces.
    pub fn url(text: &str) -> bool {
        text.len() <= URL_MAX_LEN && https(text)
    }

    fn https(text: &str) -> bool {
        text.strip_prefix("https://")
            .is_some_and(|rest| rest.len() >= HOST_MIN_LEN && !rest.starts_with('/'))
            && text
                .bytes()
                .all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\\'))
    }
}

impl Custom {
    /// The server's presence from its lease answer; none when nothing in it passes.
    pub(crate) fn parse(value: &Value) -> Option<Custom> {
        let text = |key: &str, rule: fn(&str) -> bool| {
            value[key]
                .as_str()
                .map(str::trim)
                .filter(|t| rule(t))
                .map(str::to_owned)
        };
        let buttons = value["buttons"]
            .as_array()
            .map(|all| {
                all.iter()
                    .filter_map(|button| {
                        let label = button["label"].as_str()?.trim();
                        let url = button["url"].as_str()?.trim();
                        (rules::label(label) && rules::url(url))
                            .then(|| (label.to_owned(), url.to_owned()))
                    })
                    .take(MAX_BUTTONS)
                    .collect()
            })
            .unwrap_or_default();
        let custom = Custom {
            app_id: text("app_id", rules::app_id),
            details: text("details", rules::text),
            state: text("state", rules::text),
            large_image: text("large_image", rules::image),
            large_text: text("large_text", rules::text),
            small_image: text("small_image", rules::image),
            small_text: text("small_text", rules::text),
            buttons,
        };
        (custom != Custom::default()).then_some(custom)
    }
}

struct State {
    on: bool,
    doing: Doing,
    started: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    on: false,
    doing: Doing::Launcher,
    started: false,
});
static WAKE: Condvar = Condvar::new();

/// ROME VI's own application, when this build has one.
fn platform_app() -> Option<&'static str> {
    Some(brand::DISCORD_APP_ID.trim()).filter(|id| rules::app_id(id))
}

/// The player's setting: on shows the presence, off clears it and closes the connection. The
/// thread starts the first time it is turned on.
pub(crate) fn configure(on: bool) {
    let mut state = STATE.lock().unwrap();
    state.on = on;
    if on && !state.started {
        state.started = true;
        std::thread::Builder::new()
            .name("discord".into())
            .spawn(worker)
            .ok();
    }
    WAKE.notify_all();
}

/// A game started. `listed_name` is the project's name from the list, none for a custom build.
pub(crate) fn playing(listed_name: Option<&str>, since: u64) {
    set(Doing::Playing {
        name: listed_name.map(str::to_owned),
        since,
    });
}

/// The game started into a ROME VI server: `id` is the portal's id for it, `players` and
/// `capacity` what the server list said (the lease's answers keep them current).
pub(crate) fn on_server(id: &str, name: &str, players: u32, capacity: u32, since: u64) {
    set(Doing::Server(Box::new(OnServer {
        id: crate::online::servers::server_id(id).unwrap_or_default(),
        name: name.to_owned(),
        players,
        capacity,
        since,
        custom: None,
    })));
}

/// What the server said in a lease answer (`players`, `capacity`, `presence`), or none when the
/// lease ended: the server's own presence goes, ROME VI's stays until the game ends.
pub(crate) fn server_said(reply: Option<&Value>) {
    let mut state = STATE.lock().unwrap();
    let Doing::Server(server) = &state.doing else {
        return;
    };
    let mut next = (**server).clone();
    match reply {
        Some(reply) => {
            let count = |key: &str| reply[key].as_u64().and_then(|n| u32::try_from(n).ok());
            if let (Some(players), Some(capacity)) = (count("players"), count("capacity")) {
                (next.players, next.capacity) = (players, capacity);
            }
            next.custom = Custom::parse(&reply["presence"]);
        }
        None => next.custom = None,
    }
    if **server != next {
        state.doing = Doing::Server(Box::new(next));
        WAKE.notify_all();
    }
}

/// The game ended: back to "In the launcher".
pub(crate) fn stopped_playing() {
    set(Doing::Launcher);
}

fn set(doing: Doing) {
    let mut state = STATE.lock().unwrap();
    if state.doing != doing {
        state.doing = doing;
        WAKE.notify_all();
    }
}

/// The activity last sent: to which application, what, of which kind, and when.
struct Shown {
    app: String,
    text: String,
    kind: u8,
    at: Instant,
}

/// When the activity `text` may go to Discord after `shown`: now, or after the time given.
fn due(shown: Option<&Shown>, app: &str, text: &str, kind: u8, now: Instant) -> Duration {
    let Some(shown) = shown else {
        return Duration::ZERO;
    };
    let gap = if shown.app != app || shown.kind != kind {
        Duration::ZERO
    } else if shown.text != text {
        MIN_GAP
    } else {
        RESEND
    };
    gap.saturating_sub(now.saturating_duration_since(shown.at))
}

/// What goes in the log when ROME VI's presence has no application to speak as.
const NO_APPLICATION: &str =
    "this launcher has no Discord application ID (brand::DISCORD_APP_ID), \
     so only servers with an application of their own show on Discord";
/// The most problems written to the log, each once, before the rest go unsaid.
const MAX_REPORTED: usize = 32;

/// Connects to Discord as an application (`Link::connect`; another in the tests).
type Connect<'a> = &'a mut dyn FnMut(&str) -> Result<Link, Missed>;

/// The talking thread's side: the connection, what Discord last showed, and what was logged.
struct Speaker {
    /// ROME VI's own application, if this build has one.
    platform: Option<String>,
    link: Option<Link>,
    shown: Option<Shown>,
    /// The problems already written to the log.
    reported: Vec<String>,
}

impl Speaker {
    fn new(platform: Option<&str>) -> Self {
        Speaker {
            platform: platform.map(str::to_owned),
            link: None,
            shown: None,
            reported: Vec::new(),
        }
    }

    /// Brings Discord in line with the setting (`on`) and `doing` at `now`, connecting through
    /// `connect` when there is no connection (Discord not found yet, or lost). Gives how long
    /// until the next turn, unless the state changes first.
    fn step(&mut self, on: bool, doing: &Doing, now: Instant, connect: Connect) -> Duration {
        let Some((app, activity)) = on
            .then(|| wanted(doing, self.platform.as_deref()))
            .flatten()
        else {
            // Off, or nothing to show: cleared at once (closing alone would clear it too, a
            // little later).
            self.clear();
            if on {
                self.report(NO_APPLICATION.to_owned());
            }
            return RETRY;
        };
        let text = activity.to_string();
        let after = due(self.shown.as_ref(), &app, &text, doing.kind(), now);
        if !after.is_zero() {
            return after;
        }
        // Another application: the old one's activity goes with its connection.
        if self.link.as_ref().is_some_and(|link| link.app != app) {
            self.clear();
        }
        self.shown = None;
        let link = match self.link.take().map_or_else(|| connect(&app), Ok) {
            Ok(link) => self.link.insert(link),
            Err(Missed::NoDiscord) => return RETRY,
            Err(Missed::Refused(why)) => {
                self.report(format!("Discord refused the application {app}: {why}"));
                return RETRY;
            }
        };
        match link.set_activity(Some(&activity)) {
            Ok(refused) => {
                if let Some(why) = refused {
                    self.report(format!("Discord refused the activity: {why}"));
                }
                self.shown = Some(Shown {
                    app,
                    text,
                    kind: doing.kind(),
                    at: now,
                });
                RESEND
            }
            // Discord closed or stopped answering: connect again next turn.
            Err(_) => {
                self.link = None;
                RETRY
            }
        }
    }

    /// Clears the activity and closes the connection.
    fn clear(&mut self) {
        if let Some(mut open) = self.link.take() {
            let _ = open.set_activity(None);
        }
        self.shown = None;
    }

    /// Writes `problem` to the log the first time it happens.
    fn report(&mut self, problem: String) {
        if self.reported.len() < MAX_REPORTED && !self.reported.contains(&problem) {
            eprintln!("Discord Rich Presence: {problem}");
            self.reported.push(problem);
        }
    }
}

fn worker() {
    let mut speaker = Speaker::new(platform_app());
    loop {
        let (on, doing) = {
            let state = STATE.lock().unwrap();
            (state.on, state.doing.clone())
        };
        let wait = speaker.step(on, &doing, Instant::now(), &mut Link::connect);
        let state = STATE.lock().unwrap();
        let _ = WAKE
            .wait_timeout_while(state, wait, |s| s.on == on && s.doing == doing)
            .unwrap();
    }
}

/// The application and activity Discord is told for `doing`: the server's own application, else
/// `platform` (ROME VI's); none when there is no application to speak as.
fn wanted(doing: &Doing, platform: Option<&str>) -> Option<(String, Value)> {
    let own = match doing {
        Doing::Server(server) => server.custom.as_ref().and_then(|c| c.app_id.clone()),
        _ => None,
    };
    let app = own.clone().or_else(|| platform.map(str::to_owned))?;
    Some((app, activity(doing, own.is_none())))
}

/// The activity Discord shows for `doing`, in the window's language. `platform`: it goes to
/// ROME VI's own application, whose pictures it may name.
fn activity(doing: &Doing, platform: bool) -> Value {
    use crate::core::i18n::localize;
    let mut activity = match doing {
        Doing::Launcher => json!({ "details": cut(&localize(msg_str!("In the launcher"))) }),
        Doing::Playing { name, since } => {
            let details = match name {
                Some(name) => localize(&msg!("Playing {name}")),
                None => localize(msg_str!("Playing a custom build")),
            };
            json!({
                "details": cut(&details),
                "timestamps": { "start": since },
            })
        }
        Doing::Server(server) => return server_activity(server, platform),
    };
    if platform {
        activity["assets"] =
            json!({ "large_image": brand::DISCORD_LOGO, "large_text": brand::NAME });
    }
    activity
}

/// On a server: its own presence where it set one, ROME VI's for the rest.
fn server_activity(server: &OnServer, platform: bool) -> Value {
    use crate::core::i18n::localize;
    let custom = server.custom.clone().unwrap_or_default();
    let details = custom.details.unwrap_or_else(|| server.name.clone());
    let state = custom
        .state
        .unwrap_or_else(|| localize(msg_str!("Playing online")));
    let mut activity = json!({
        "details": cut(&details),
        "state": cut(&state),
        "timestamps": { "start": server.since },
    });
    // "(3 of 32)" after the state. The party is the server: its public id, no secrets, so no one
    // can join through Discord.
    if server.capacity > 0 && !server.id.is_empty() {
        activity["party"] = json!({
            "id": server.id,
            "size": [server.players.clamp(1, server.capacity), server.capacity],
        });
    }
    let mut assets = serde_json::Map::new();
    let large = custom
        .large_image
        .or_else(|| platform.then(|| brand::DISCORD_LOGO.to_owned()));
    if let Some(large) = large {
        let text = custom.large_text.unwrap_or_else(|| brand::NAME.to_owned());
        assets.insert("large_image".into(), large.into());
        assets.insert("large_text".into(), cut(&text).into());
    }
    if let Some(small) = custom.small_image {
        assets.insert("small_image".into(), small.into());
        if let Some(text) = custom.small_text {
            assets.insert("small_text".into(), cut(&text).into());
        }
    }
    if !assets.is_empty() {
        activity["assets"] = assets.into();
    }
    // Discord shows buttons to others, never to the player.
    let buttons: Vec<Value> = if custom.buttons.is_empty() {
        let page = format!("{}/browse/{}", brand::portal_url(), server.id);
        (!server.id.is_empty() && rules::url(&page))
            .then(|| {
                let label: String = localize(msg_str!("View server"))
                    .chars()
                    .take(rules::LABEL_MAX_CHARS)
                    .collect();
                json!({ "label": label, "url": page })
            })
            .into_iter()
            .collect()
    } else {
        custom
            .buttons
            .iter()
            .map(|(label, url)| json!({ "label": label, "url": url }))
            .collect()
    };
    if !buttons.is_empty() {
        activity["buttons"] = buttons.into();
    }
    activity
}

fn cut(text: &str) -> String {
    text.chars().take(LINE_MAX).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use link::fake;

    #[test]
    fn the_activity_names_only_listed_projects_and_times_the_game() {
        assert_eq!(
            activity(&Doing::Launcher, false),
            json!({ "details": "In the launcher" })
        );
        assert_eq!(
            activity(&Doing::Launcher, true),
            json!({ "details": "In the launcher", "assets": { "large_image": "logo", "large_text": "ROME VI" } })
        );
        let listed = activity(
            &Doing::Playing {
                name: Some("VIctory".into()),
                since: 1_800_000_000,
            },
            false,
        );
        assert_eq!(
            listed,
            json!({ "details": "Playing VIctory", "timestamps": { "start": 1_800_000_000u64 } })
        );
        let custom = activity(
            &Doing::Playing {
                name: None,
                since: 5,
            },
            false,
        );
        assert_eq!(custom["details"], "Playing a custom build");
        assert_eq!(custom["timestamps"]["start"], 5);
        let long = activity(
            &Doing::Playing {
                name: Some("x".repeat(500)),
                since: 5,
            },
            false,
        );
        assert_eq!(long["details"].as_str().unwrap().chars().count(), LINE_MAX);
    }

    const SERVER_ID: &str = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";

    fn on_server(custom: Option<Custom>) -> Doing {
        Doing::Server(Box::new(OnServer {
            id: SERVER_ID.into(),
            name: "Vice Nights".into(),
            players: 3,
            capacity: 32,
            since: 1_800_000_000,
            custom,
        }))
    }

    #[test]
    fn a_server_shows_its_name_players_time_and_page() {
        let shown = activity(&on_server(None), true);
        assert_eq!(shown["details"], "Vice Nights");
        assert_eq!(shown["state"], "Playing online");
        assert_eq!(shown["party"]["id"], SERVER_ID);
        assert_eq!(shown["party"]["size"], json!([3, 32]));
        assert_eq!(shown["timestamps"]["start"], 1_800_000_000u64);
        assert_eq!(shown["assets"]["large_image"], brand::DISCORD_LOGO);
        assert_eq!(
            shown["buttons"],
            json!([{ "label": "View server", "url": format!("{}/browse/{SERVER_ID}", brand::portal_url()) }])
        );
        // No portal id: no party and no button; nobody playing yet still counts the player.
        let Doing::Server(mut bare) = on_server(None) else {
            unreachable!()
        };
        bare.id.clear();
        let shown = activity(&Doing::Server(bare.clone()), true);
        assert!(shown.get("party").is_none() && shown.get("buttons").is_none());
        bare.id = SERVER_ID.into();
        bare.players = 0;
        assert_eq!(
            activity(&Doing::Server(bare), true)["party"]["size"],
            json!([1, 32])
        );
    }

    #[test]
    fn a_servers_own_presence_replaces_only_what_it_sets() {
        let custom = Custom::parse(&json!({
            "state": "Robbing the bank",
            "small_image": "cop",
            "small_text": "On duty",
            "buttons": [{ "label": "Discord", "url": "https://discord.gg/vice" }],
        }))
        .unwrap();
        let shown = activity(&on_server(Some(custom)), true);
        assert_eq!(shown["details"], "Vice Nights");
        assert_eq!(shown["state"], "Robbing the bank");
        assert_eq!(shown["assets"]["large_image"], brand::DISCORD_LOGO);
        assert_eq!(shown["assets"]["small_image"], "cop");
        assert_eq!(shown["assets"]["small_text"], "On duty");
        assert_eq!(
            shown["buttons"],
            json!([{ "label": "Discord", "url": "https://discord.gg/vice" }])
        );
        // Its own application: ROME VI's picture is not one of its assets.
        let custom = Custom::parse(&json!({ "app_id": "123456789012345678", "details": "Vice" }));
        let doing = on_server(custom);
        assert!(activity(&doing, false).get("assets").is_none());
    }

    #[test]
    fn the_application_is_the_servers_own_else_rome_vis() {
        let own = on_server(Custom::parse(&json!({ "app_id": "123456789012345678" })));
        assert_eq!(wanted(&own, Some(ROME_VI)).unwrap().0, "123456789012345678");
        assert_eq!(wanted(&own, None).unwrap().0, "123456789012345678");
        let ours = wanted(&on_server(None), Some(ROME_VI)).map(|(app, _)| app);
        assert_eq!(ours.as_deref(), Some(ROME_VI));
        assert_eq!(wanted(&Doing::Launcher, None), None);
    }

    #[test]
    fn this_launcher_has_rome_vis_application() {
        assert_eq!(platform_app(), Some(brand::DISCORD_APP_ID));
        let (app, shown) = wanted(&Doing::Launcher, platform_app()).unwrap();
        assert_eq!(app, "1584889442659729500");
        assert_eq!(shown["details"], "In the launcher");
    }

    #[test]
    fn a_servers_presence_keeps_only_what_passes_the_rules() {
        let custom = Custom::parse(&json!({
            "app_id": "12345",
            "details": "x",
            "state": "  Downtown  ",
            "large_image": "https://example.com/big.png",
            "large_text": "bad\u{7}text",
            "small_image": "not a key",
            "small_text": "y".repeat(129),
            "buttons": [
                { "label": "Site", "url": "http://example.com" },
                { "label": "", "url": "https://example.com" },
                { "label": "x".repeat(33), "url": "https://example.com" },
                { "label": "One", "url": "https://example.com/1" },
                { "label": "Two", "url": "https://example.com/2" },
                { "label": "Three", "url": "https://example.com/3" },
            ],
        }))
        .unwrap();
        assert_eq!(
            custom,
            Custom {
                state: Some("Downtown".into()),
                large_image: Some("https://example.com/big.png".into()),
                buttons: vec![
                    ("One".into(), "https://example.com/1".into()),
                    ("Two".into(), "https://example.com/2".into()),
                ],
                ..Custom::default()
            }
        );
        assert_eq!(Custom::parse(&Value::Null), None);
        assert_eq!(Custom::parse(&json!({ "details": "" })), None);
        assert!(!rules::url("https://"));
        assert!(!rules::url("https://a b.com"));
        assert!(!rules::url("https://x.com/\"quote"));
        assert!(rules::app_id("123456789012345678"));
        assert!(!rules::app_id("12345678901234567a"));
    }

    #[test]
    fn changes_of_one_kind_wait_fifteen_seconds_and_others_go_at_once() {
        let at = Instant::now();
        let shown = Shown {
            app: "1".into(),
            text: "a".into(),
            kind: 2,
            at,
        };
        assert_eq!(due(None, "1", "a", 2, at), Duration::ZERO);
        // Unchanged: sent again after a minute.
        assert_eq!(due(Some(&shown), "1", "a", 2, at), RESEND);
        assert_eq!(due(Some(&shown), "1", "a", 2, at + RESEND), Duration::ZERO);
        // Changed: after fifteen seconds since the last.
        assert_eq!(
            due(Some(&shown), "1", "b", 2, at + Duration::from_secs(5)),
            Duration::from_secs(10)
        );
        assert_eq!(due(Some(&shown), "1", "b", 2, at + MIN_GAP), Duration::ZERO);
        // Another kind (the game ended) or another application: at once.
        assert_eq!(due(Some(&shown), "1", "b", 0, at), Duration::ZERO);
        assert_eq!(due(Some(&shown), "2", "a", 2, at), Duration::ZERO);
    }

    #[test]
    fn the_lease_keeps_the_count_and_the_servers_presence_until_it_ends() {
        // The one test that touches the shared state.
        on_server_for_test();
        server_said(Some(
            &json!({ "players": 7, "capacity": 64, "presence": { "state": "Downtown" } }),
        ));
        let Doing::Server(server) = STATE.lock().unwrap().doing.clone() else {
            panic!("not on a server")
        };
        assert_eq!((server.players, server.capacity), (7, 64));
        assert_eq!(server.custom.unwrap().state.as_deref(), Some("Downtown"));
        server_said(None);
        let Doing::Server(server) = STATE.lock().unwrap().doing.clone() else {
            panic!("not on a server")
        };
        assert_eq!(server.custom, None);
        assert_eq!(server.players, 7);
        stopped_playing();
        server_said(Some(&json!({ "players": 1, "capacity": 2 })));
        assert_eq!(STATE.lock().unwrap().doing, Doing::Launcher);
    }

    fn on_server_for_test() {
        super::on_server(SERVER_ID, "Vice Nights", 3, 32, 5);
    }

    /// An application ID for the tests of the talking thread.
    const ROME_VI: &str = "100000000000000001";
    /// Discord's answer to a `SET_ACTIVITY` it took.
    const TAKEN: (u32, &str) = (link::FRAME, r#"{"cmd":"SET_ACTIVITY"}"#);

    /// The `SET_ACTIVITY` frames a fake Discord got, with their activity (null: cleared).
    fn activities(written: &fake::Written) -> Vec<Value> {
        fake::frames(&written.lock().unwrap())
            .into_iter()
            .filter(|(_, body)| body["cmd"] == "SET_ACTIVITY")
            .map(|(_, body)| body["args"]["activity"].clone())
            .collect()
    }

    #[test]
    fn the_presence_waits_for_discord_and_shows_once_it_starts() {
        let mut speaker = Speaker::new(Some(ROME_VI));
        let at = Instant::now();
        let (link, written) = fake::link(ROME_VI, &[TAKEN]);
        let mut discord = vec![Ok(link), Err(Missed::NoDiscord)];
        let mut connect = |app: &str| {
            assert_eq!(app, ROME_VI);
            discord.pop().unwrap()
        };
        // Discord not running: looked for again after RETRY, nothing logged.
        assert_eq!(
            speaker.step(true, &Doing::Launcher, at, &mut connect),
            RETRY
        );
        assert!(speaker.link.is_none() && speaker.reported.is_empty());
        // Discord started: connected, and the activity shown.
        let later = at + RETRY;
        assert_eq!(
            speaker.step(true, &Doing::Launcher, later, &mut connect),
            RESEND
        );
        assert_eq!(activities(&written), vec![activity(&Doing::Launcher, true)]);
        // Unchanged: nothing sent until RESEND has passed, and no new connection.
        let soon = later + Duration::from_secs(5);
        let wait = speaker.step(true, &Doing::Launcher, soon, &mut |_| unreachable!());
        assert_eq!(wait, RESEND - Duration::from_secs(5));
        assert_eq!(activities(&written).len(), 1);
    }

    #[test]
    fn a_lost_discord_is_connected_again_and_shown_the_activity_again() {
        let mut speaker = Speaker::new(Some(ROME_VI));
        let at = Instant::now();
        // The first Discord takes one activity, then is gone (Discord quit or restarted).
        let (first, _) = fake::link(ROME_VI, &[TAKEN]);
        let (second, written) = fake::link(ROME_VI, &[TAKEN]);
        let mut discord = vec![Ok(second), Err(Missed::NoDiscord), Ok(first)];
        let mut connect = |_: &str| discord.pop().unwrap();
        assert_eq!(
            speaker.step(true, &Doing::Launcher, at, &mut connect),
            RESEND
        );
        // The resend finds it gone: the connection is dropped and looked for again.
        let resend = at + RESEND;
        assert_eq!(
            speaker.step(true, &Doing::Launcher, resend, &mut connect),
            RETRY
        );
        assert!(speaker.link.is_none() && speaker.shown.is_none());
        // Not back yet, then back: shown again.
        assert_eq!(
            speaker.step(true, &Doing::Launcher, resend + RETRY, &mut connect),
            RETRY
        );
        let back = resend + RETRY + RETRY;
        assert_eq!(
            speaker.step(true, &Doing::Launcher, back, &mut connect),
            RESEND
        );
        assert_eq!(activities(&written), vec![activity(&Doing::Launcher, true)]);
        assert!(speaker.reported.is_empty());
    }

    #[test]
    fn turning_the_setting_off_clears_the_activity_and_closes() {
        let mut speaker = Speaker::new(Some(ROME_VI));
        let at = Instant::now();
        let (link, written) = fake::link(ROME_VI, &[TAKEN, TAKEN]);
        let mut discord = vec![Ok(link)];
        let mut connect = |_: &str| discord.pop().unwrap();
        speaker.step(true, &Doing::Launcher, at, &mut connect);
        speaker.step(false, &Doing::Launcher, at, &mut |_| unreachable!());
        assert_eq!(
            activities(&written),
            vec![activity(&Doing::Launcher, true), Value::Null]
        );
        assert!(speaker.link.is_none() && speaker.shown.is_none());
    }

    #[test]
    fn a_missing_application_is_logged_once_and_discord_is_left_alone() {
        let mut speaker = Speaker::new(None);
        let at = Instant::now();
        for _ in 0..2 {
            let wait = speaker.step(true, &Doing::Launcher, at, &mut |_| unreachable!());
            assert_eq!(wait, RETRY);
        }
        assert_eq!(speaker.reported, vec![NO_APPLICATION.to_owned()]);
        // Off: nothing to say about it.
        let mut off = Speaker::new(None);
        off.step(false, &Doing::Launcher, at, &mut |_| unreachable!());
        assert!(off.reported.is_empty());
        // A server with its own application still shows.
        let own = on_server(Custom::parse(&json!({ "app_id": ROME_VI })));
        let (link, written) = fake::link(ROME_VI, &[TAKEN]);
        let mut discord = vec![Ok(link)];
        assert_eq!(
            speaker.step(true, &own, at, &mut |_: &str| discord.pop().unwrap()),
            RESEND
        );
        assert_eq!(activities(&written).len(), 1);
    }

    #[test]
    fn discords_refusals_are_logged_once_each() {
        let mut speaker = Speaker::new(Some(ROME_VI));
        let at = Instant::now();
        let refused = || Err(Missed::Refused("4000 Invalid Client ID".into()));
        assert_eq!(
            speaker.step(true, &Doing::Launcher, at, &mut |_| refused()),
            RETRY
        );
        speaker.step(true, &Doing::Launcher, at + RETRY, &mut |_| refused());
        let bad_activity =
            r#"{"cmd":"SET_ACTIVITY","evt":"ERROR","data":{"code":4000,"message":"bad party"}}"#;
        let (link, _) = fake::link(ROME_VI, &[(link::FRAME, bad_activity)]);
        let mut discord = vec![Ok(link)];
        let later = at + RETRY + RETRY;
        let wait = speaker.step(true, &Doing::Launcher, later, &mut |_| {
            discord.pop().unwrap()
        });
        // A refused activity is not sent again at once: the connection and the wait stay.
        assert_eq!(wait, RESEND);
        assert!(speaker.link.is_some());
        assert_eq!(
            speaker.reported,
            vec![
                format!("Discord refused the application {ROME_VI}: 4000 Invalid Client ID"),
                "Discord refused the activity: 4000 bad party".to_owned(),
            ]
        );
    }
}
