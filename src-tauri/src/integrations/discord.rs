// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Discord Rich Presence: what the player is doing, on their Discord profile, while Settings ›
//! General › "Show what I'm playing on Discord" is on (the default).
//!
//! - In the launcher: "In the launcher".
//! - A build of the list being played (a custom build is "a custom build", so a private
//!   repository never shows), and for how long.
//! - On a server of the portal's server list: its name, how many play there of how many it takes,
//!   for how long, its logo in the corner of ROME VI's, and Join. Of any other server (on this PC,
//!   the home network, not listed) nothing shows but "Playing online". The server's scripts may
//!   set their own lines, pictures, buttons and even Discord application ([`Custom`],
//!   romevi-server's `SetRichPresence` family); what they leave unset stays ROME VI's.
//! - With "Show the server and let friends join" off, only "Playing online".
//!
//! - In single player of a game another launcher started ([`beside_single_player`]): nothing. Its
//!   runtime may show a presence of its own. A Join the player presses in Discord is heard all the
//!   same, while they show their servers.
//!
//! **One launcher speaks.** The open launcher and the one beside another launcher's game may both
//! run. Only the one that has the [`floor`] connects; the one beside a game keeps it for as long as
//! it runs ([`keep_the_floor`]), and the other shows itself again after it.
//!
//! **Joining.** The party is the server and the join secret names it by its public id
//! (`online::links::join_secret`): nothing in it is secret. A friend who presses Join, or an
//! invite the player sent into a chat, gets it from Discord over their own launcher's connection
//! (`link::Heard`). A launcher that is not connected is started by Discord first, with the launch
//! command `discord-<application id>://` (tauri.conf.json registers it), and hears the join once
//! it connects ([`asked_to_join`]). The secret then goes to [`on_join`]'s taker, which checks it
//! as the untrusted text it is.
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
//! It connects when Discord is there, tries again every `RETRY` while it is not, and sends the
//! activity again every `RESEND` so a Discord started or restarted later shows it too. A change
//! of the same kind (a server's text, its player count) waits until `MIN_GAP` has passed since
//! the last one, so a busy server cannot flood Discord.
//!
//! ROME VI's own presence needs [`brand::DISCORD_APP_ID`]; without it only a server with its own
//! application shows anything. That, and Discord refusing an application or an activity, goes to
//! the launcher's log (stderr) once each.

use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::core::brand;

mod custom;
mod floor;
mod link;
mod speaker;

use custom::{rules, Custom};
use floor::Floor;
use link::{Link, Missed};
use speaker::Speaker;

/// Discord's mark of a party anyone may join: the button reads Join, not Ask to Join.
const PUBLIC_PARTY: u8 = 1;
/// Discord shows at most 128 characters of a line.
const LINE_MAX: usize = 120;

/// What the player is doing, as Discord is told.
#[derive(Clone, Debug, PartialEq)]
enum Doing {
    Launcher,
    /// Single player of a game another launcher started: nothing of ROME VI's shows.
    Quiet,
    /// A game plays: the listed project's name (none: a custom build), and since when (Unix
    /// seconds).
    Playing {
        name: Option<String>,
        since: u64,
    },
    /// On a ROME VI server.
    Server(Box<OnServer>),
    /// On a ROME VI server the player keeps to themselves (the setting is off): since when.
    Hidden {
        since: u64,
    },
}

impl Doing {
    /// Changes between kinds go to Discord at once; changes within one wait `MIN_GAP`.
    fn kind(&self) -> u8 {
        match self {
            Doing::Launcher => 0,
            Doing::Playing { .. } => 1,
            Doing::Server(_) => 2,
            Doing::Hidden { .. } => 3,
            Doing::Quiet => 4,
        }
    }

    /// What may be shown when the player does not show the server.
    fn hide_server(self) -> Doing {
        match self {
            Doing::Server(server) => Doing::Hidden {
                since: server.since,
            },
            other => other,
        }
    }
}

/// The server the game plays on.
#[derive(Clone, Debug, PartialEq)]
struct OnServer {
    /// Tells it from another server on this PC; never shown.
    key: String,
    /// Its place in the portal's server list; none for a server that is not listed, of which
    /// nothing shows but what its own scripts set.
    listed: Option<Listed>,
    players: u32,
    capacity: u32,
    /// When this visit began (Unix seconds).
    since: u64,
    /// What its scripts set, checked.
    custom: Option<Custom>,
}

/// A server as the portal's public server list names it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Listed {
    /// The portal's id for it (a UUID): the party, the join secret and the "View server" button.
    pub(crate) id: String,
    pub(crate) name: String,
    /// Its logo's https address.
    pub(crate) logo: Option<String>,
    /// Friends can reach it: the portal does, from the internet.
    pub(crate) open: bool,
}

/// What the talking thread goes by.
#[derive(Clone, Debug, PartialEq)]
struct Wish {
    /// The player shows what they play.
    on: bool,
    /// The player shows the server too, and lets friends join it.
    show_server: bool,
    doing: Doing,
    /// When Discord started the launcher for a join, which it hands over once the launcher
    /// connects ([`asked_to_join`]).
    asked: Option<Instant>,
    /// This program keeps the floor for as long as it runs.
    keeps_floor: bool,
    /// The game lost the server it played on, and tries to get back.
    server_lost: bool,
}

impl Wish {
    /// What is shown: nothing of a server the game lost, and of one the player keeps to themselves
    /// only that they play online.
    fn shown(&self) -> Doing {
        match self.doing.clone() {
            Doing::Server(_) if self.server_lost => Doing::Quiet,
            doing if self.show_server => doing,
            doing => doing.hide_server(),
        }
    }

    /// Nothing is shown, but a Join pressed in Discord is heard.
    fn only_hears(&self) -> bool {
        self.on && self.show_server && self.doing == Doing::Quiet
    }
}

struct State {
    wish: Wish,
    started: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    wish: Wish {
        on: false,
        show_server: true,
        doing: Doing::Launcher,
        asked: None,
        keeps_floor: false,
        server_lost: false,
    },
    started: false,
});
static WAKE: Condvar = Condvar::new();

/// Who takes the join secret of a Join the player pressed in Discord.
type JoinTaker = Box<dyn Fn(&str) + Send + Sync>;
static JOIN_TAKER: OnceLock<JoinTaker> = OnceLock::new();

/// ROME VI's own application, when this build has one.
fn platform_app() -> Option<&'static str> {
    Some(brand::DISCORD_APP_ID.trim()).filter(|id| rules::app_id(id))
}

/// The player's settings: `on` shows the presence, off clears it and closes the connection;
/// `show_server` shows the server played on and lets friends join it.
pub(crate) fn configure(on: bool, show_server: bool) {
    let mut state = STATE.lock().unwrap();
    state.wish.on = on;
    state.wish.show_server = show_server;
    wake(&mut state, on);
}

/// `taker` hears the secret of every Join the player presses in Discord, untrusted.
pub(crate) fn on_join(taker: JoinTaker) {
    let _ = JOIN_TAKER.set(taker);
}

/// Whether `link` is the launch command Discord starts this program with for a join:
/// `discord-<application id>://`. It names no server: Discord says which over its connection.
pub(crate) fn is_launch(link: &str) -> bool {
    launches(platform_app(), link)
}

fn launches(app: Option<&str>, link: &str) -> bool {
    let scheme = link.split_once(':').map(|(scheme, _)| scheme);
    app.is_some() && scheme.and_then(|scheme| scheme.strip_prefix("discord-")) == app
}

/// Discord started the launcher for a join: connects for [`JOIN_HELD`] to hear it, also while
/// the presence is off or speaks as a server's own application.
pub(crate) fn asked_to_join() {
    let mut state = STATE.lock().unwrap();
    state.wish.asked = Some(Instant::now());
    wake(&mut state, true);
}

/// This program runs beside a game of another launcher: it alone speaks to Discord until it ends.
/// Said before [`configure`], so nothing is connected or shown against the player's settings.
pub(crate) fn keep_the_floor() {
    let mut state = STATE.lock().unwrap();
    state.wish.keeps_floor = true;
    state.wish.doing = Doing::Quiet;
}

/// A game another launcher started is in single player.
pub(crate) fn beside_single_player() {
    set(Doing::Quiet);
}

/// Wakes the talking thread, which starts the first time it is `needed`.
fn wake(state: &mut State, needed: bool) {
    if needed && !state.started {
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

/// The game started into a ROME VI server, or switched to it: `key` tells it from another,
/// `listed` is its place in the server list (none: not listed), `players` and `capacity` what the
/// list said (the lease's answers keep them current). The time shown is the visit's: the game
/// started again on the same server goes on counting and keeps what was found of it
/// ([`found_listed`]), another server counts from `now`.
pub(crate) fn on_server(key: &str, listed: Option<Listed>, players: u32, capacity: u32, now: u64) {
    let (since, found) = match &STATE.lock().unwrap().wish.doing {
        Doing::Server(server) if server.key == key => (server.since, server.listed.clone()),
        _ => (now, None),
    };
    set(Doing::Server(Box::new(OnServer {
        key: key.to_owned(),
        listed: listed.filter(has_an_id).or(found),
        players,
        capacity,
        since,
        custom: None,
    })));
}

fn has_an_id(listed: &Listed) -> bool {
    crate::online::servers::server_id(&listed.id).is_some()
}

/// What the portal lists of the server `key` the game was told to be on ([`on_server`]); none: it
/// is not listed, or nobody vouched for it. Nothing changes when the game has left it meanwhile.
pub(crate) fn found_listed(key: &str, listed: Option<Listed>) {
    let mut state = STATE.lock().unwrap();
    if let Doing::Server(server) = &mut state.wish.doing {
        let listed = listed.filter(has_an_id);
        if server.key == key && server.listed != listed {
            server.listed = listed;
            WAKE.notify_all();
        }
    }
}

/// What the server said in a lease answer (`players`, `capacity`, `presence`), or none when the
/// lease ended: the server's own presence goes, ROME VI's stays until the game ends.
pub(crate) fn server_said(reply: Option<&Value>) {
    let mut state = STATE.lock().unwrap();
    let Doing::Server(server) = &state.wish.doing else {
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
        state.wish.doing = Doing::Server(Box::new(next));
        WAKE.notify_all();
    }
}

/// Whether the game lost the server it plays on: nothing of it shows until the game is back.
pub(crate) fn server_lost(lost: bool) {
    let mut state = STATE.lock().unwrap();
    if state.wish.server_lost != lost {
        state.wish.server_lost = lost;
        WAKE.notify_all();
    }
}

/// The game ended: back to "In the launcher".
pub(crate) fn stopped_playing() {
    set(Doing::Launcher);
}

fn set(doing: Doing) {
    let mut state = STATE.lock().unwrap();
    if state.wish.doing != doing {
        state.wish.doing = doing;
        WAKE.notify_all();
    }
}

/// Connects as `app`; as ROME VI's own application, also to hear of joins.
fn connect(app: &str) -> Result<Link, Missed> {
    let mut link = Link::connect(app)?;
    if platform_app() == Some(app) {
        link.subscribe().map_err(|_| Missed::NoDiscord)?;
    }
    Ok(link)
}

/// The file whose holder speaks to Discord, in the settings folder all of ROME VI's launchers share.
const FLOOR: &str = "discord.lock";
/// How often a connected Discord is looked at for a join, and noticed gone.
const LISTEN_EVERY: Duration = Duration::from_secs(1);
/// How long Discord holds a join for a launcher it started.
const JOIN_HELD: Duration = Duration::from_secs(180);

fn worker() {
    let mut speaker = Speaker::new(platform_app());
    let folder = crate::core::dirs::settings_folder();
    let mut floor =
        Floor::new(move || crate::platform::Turn::take(&folder.join(FLOOR), Duration::ZERO));
    loop {
        if let Some(secret) = speaker.listen() {
            STATE.lock().unwrap().wish.asked = None;
            if let Some(taker) = JOIN_TAKER.get() {
                taker(&secret);
            }
        }
        let wish = STATE.lock().unwrap().wish.clone();
        let doing = wish.shown();
        let now = Instant::now();
        let asked = wish
            .asked
            .is_some_and(|at| now.saturating_duration_since(at) < JOIN_HELD);
        if wish.keeps_floor {
            floor.taken();
        }
        let mut connect = |app: &str| floor.connect(|| connect(app));
        let mut wait = speaker.step(wish.on, &doing, now, &mut connect);
        speaker.lend_ear(asked || wish.only_hears(), &mut connect);
        if !wish.keeps_floor && speaker.link.is_none() && speaker.ear.is_none() {
            floor.give_back();
        }
        if asked || speaker.link.is_some() || speaker.ear.is_some() {
            wait = wait.min(LISTEN_EVERY);
        }
        let state = STATE.lock().unwrap();
        let _ = WAKE
            .wait_timeout_while(state, wait, |state| state.wish == wish)
            .unwrap();
    }
}

/// The application and activity Discord is told for `doing`: the server's own application, else
/// `platform` (ROME VI's); none when there is no application to speak as.
fn wanted(doing: &Doing, platform: Option<&str>) -> Option<(String, Value)> {
    if *doing == Doing::Quiet {
        return None;
    }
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
        // Never sent ([`wanted`]).
        Doing::Quiet => return Value::Null,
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
        Doing::Hidden { since } => json!({
            "details": cut(&localize(msg_str!("Playing online"))),
            "timestamps": { "start": since },
        }),
    };
    if platform {
        activity["assets"] =
            json!({ "large_image": brand::DISCORD_LOGO, "large_text": brand::NAME });
    }
    activity
}

/// On a server: its own presence where it set one, ROME VI's for the rest. A listed server also
/// shows its name, logo and how full it is, and friends may join it; Discord takes no buttons
/// beside that, so they show only where there is no joining.
fn server_activity(server: &OnServer, platform: bool) -> Value {
    use crate::core::i18n::localize;
    let custom = server.custom.clone().unwrap_or_default();
    let online = localize(msg_str!("Playing online"));
    let listed = server.listed.as_ref();
    let (details, state) = match listed {
        Some(listed) => (listed.name.clone(), Some(online)),
        None => (online, None),
    };
    let mut activity = json!({
        "details": cut(custom.details.as_ref().unwrap_or(&details)),
        "timestamps": { "start": server.since },
    });
    if let Some(state) = custom.state.as_ref().or(state.as_ref()) {
        activity["state"] = cut(state).into();
    }
    if let Some(listed) = listed.filter(|_| server.capacity > 0) {
        // "(3 of 32)" after the state.
        activity["party"] = json!({
            "id": listed.id,
            "size": [server.players.clamp(1, server.capacity), server.capacity],
        });
        // A join comes back through the application it was shown with: only ROME VI's own reaches
        // a friend's launcher. A full server takes no one, one the portal can't reach no friend.
        if platform && listed.open && server.players < server.capacity {
            activity["party"]["privacy"] = PUBLIC_PARTY.into();
            activity["secrets"] = json!({ "join": crate::online::links::join_secret(&listed.id) });
        }
    }
    let assets = server_assets(&custom, listed, platform);
    if !assets.is_empty() {
        activity["assets"] = assets.into();
    }
    if activity.get("secrets").is_none() {
        let buttons = server_buttons(&custom, listed);
        if !buttons.is_empty() {
            activity["buttons"] = buttons.into();
        }
    }
    activity
}

/// The pictures on a server: its own, else ROME VI's logo with the server's in its corner.
fn server_assets(
    custom: &Custom,
    listed: Option<&Listed>,
    platform: bool,
) -> serde_json::Map<String, Value> {
    let mut assets = serde_json::Map::new();
    let ours = platform.then_some(brand::DISCORD_LOGO);
    if let Some(large) = custom.large_image.as_deref().or(ours) {
        let text = custom.large_text.as_deref().unwrap_or(brand::NAME);
        assets.insert("large_image".into(), large.into());
        assets.insert("large_text".into(), cut(text).into());
    }
    let logo = listed.and_then(|listed| {
        let logo = listed.logo.as_deref().filter(|logo| rules::image(logo))?;
        Some((logo, Some(listed.name.as_str())))
    });
    let own = custom.small_image.as_deref().map(|image| (image, None));
    if let Some((small, name)) = own.or(logo) {
        assets.insert("small_image".into(), small.into());
        if let Some(text) = custom.small_text.as_deref().or(name) {
            assets.insert("small_text".into(), cut(text).into());
        }
    }
    assets
}

/// The buttons on a server: its own, else "View server" for a listed one. Discord shows them to
/// others, never to the player.
fn server_buttons(custom: &Custom, listed: Option<&Listed>) -> Vec<Value> {
    use crate::core::i18n::localize;
    if !custom.buttons.is_empty() {
        return custom
            .buttons
            .iter()
            .map(|(label, url)| json!({ "label": label, "url": url }))
            .collect();
    }
    let page = listed.map(|listed| format!("{}/browse/{}", brand::portal_url(), listed.id));
    page.filter(|page| rules::url(page))
        .map(|page| {
            let label: String = localize(msg_str!("View server"))
                .chars()
                .take(rules::LABEL_MAX_CHARS)
                .collect();
            json!({ "label": label, "url": page })
        })
        .into_iter()
        .collect()
}

fn cut(text: &str) -> String {
    text.chars().take(LINE_MAX).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use link::fake;
    use speaker::{due, Shown, MIN_GAP, NO_APPLICATION, RESEND, RETRY};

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

    const LOGO: &str = "https://portal.example/api/v1/public/servers/s/pictures/icon/t";

    fn listed() -> Listed {
        Listed {
            id: SERVER_ID.into(),
            name: "Vice Nights".into(),
            logo: Some(LOGO.into()),
            open: true,
        }
    }

    /// `doing` with its server changed by `change`.
    fn changed(doing: Doing, change: impl FnOnce(&mut OnServer)) -> Doing {
        let Doing::Server(mut server) = doing else {
            panic!("not on a server")
        };
        change(&mut server);
        Doing::Server(server)
    }

    fn on_server(custom: Option<Custom>) -> Doing {
        Doing::Server(Box::new(OnServer {
            key: SERVER_ID.into(),
            listed: Some(listed()),
            players: 3,
            capacity: 32,
            since: 1_800_000_000,
            custom,
        }))
    }

    #[test]
    fn a_listed_server_shows_its_name_logo_players_and_time_and_lets_friends_join() {
        let shown = activity(&on_server(None), true);
        assert_eq!(
            shown,
            json!({
                "details": "Vice Nights",
                "state": "Playing online",
                "timestamps": { "start": 1_800_000_000u64 },
                "party": { "id": SERVER_ID, "size": [3, 32], "privacy": 1 },
                "secrets": { "join": format!("romevi-join:{SERVER_ID}") },
                "assets": {
                    "large_image": brand::DISCORD_LOGO,
                    "large_text": "ROME VI",
                    "small_image": LOGO,
                    "small_text": "Vice Nights",
                },
            })
        );
        // Nobody counted yet still counts the player; no logo, no small picture.
        let bare = changed(on_server(None), |server| {
            server.players = 0;
            server.listed.as_mut().unwrap().logo = None;
        });
        let shown = activity(&bare, true);
        assert_eq!(shown["party"]["size"], json!([1, 32]));
        assert!(shown["assets"].get("small_image").is_none());
    }

    #[test]
    fn a_full_or_unreachable_server_or_another_application_offers_its_page_instead_of_join() {
        let button = json!([{ "label": "View server", "url": format!("{}/browse/{SERVER_ID}", brand::portal_url()) }]);
        let full = changed(on_server(None), |server| server.players = 32);
        let unreachable = changed(on_server(None), |server| {
            server.listed.as_mut().unwrap().open = false;
        });
        for shown in [
            activity(&full, true),
            activity(&unreachable, true),
            activity(&on_server(None), false),
        ] {
            assert_eq!(shown["details"], "Vice Nights");
            assert!(shown.get("secrets").is_none());
            assert!(shown["party"].get("privacy").is_none());
            assert_eq!(shown["party"]["size"][1], 32);
            assert_eq!(shown["buttons"], button);
        }
    }

    #[test]
    fn a_server_that_is_not_listed_shows_nothing_of_itself() {
        let local = changed(on_server(None), |server| server.listed = None);
        let playing_online = json!({
            "details": "Playing online",
            "timestamps": { "start": 1_800_000_000u64 },
            "assets": { "large_image": brand::DISCORD_LOGO, "large_text": "ROME VI" },
        });
        assert_eq!(activity(&local, true), playing_online);
        // What its own scripts set still shows, for whoever writes them.
        let custom = Custom::parse(&json!({ "state": "Testing" }));
        let scripted = changed(local, |server| server.custom = custom);
        assert_eq!(activity(&scripted, true)["state"], "Testing");
        // The setting off: the same of any server, its scripts' part included.
        assert_eq!(activity(&scripted.hide_server(), true), playing_online);
        assert_eq!(
            activity(&on_server(None).hide_server(), true),
            playing_online
        );
        assert_eq!(Doing::Launcher.hide_server(), Doing::Launcher);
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
        // Discord takes no buttons beside Join.
        assert!(shown.get("buttons").is_none() && shown.get("secrets").is_some());
        // Its own application: no Join, so its buttons; ROME VI's picture is not one of its
        // assets, the server's logo is an address.
        let custom = Custom::parse(&json!({
            "app_id": "123456789012345678",
            "details": "Vice",
            "buttons": [{ "label": "Discord", "url": "https://discord.gg/vice" }],
        }));
        let shown = activity(&on_server(custom), false);
        assert_eq!(
            shown["buttons"],
            json!([{ "label": "Discord", "url": "https://discord.gg/vice" }])
        );
        assert!(shown["assets"].get("large_image").is_none());
        assert_eq!(shown["assets"]["small_image"], LOGO);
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
        let Doing::Server(server) = STATE.lock().unwrap().wish.doing.clone() else {
            panic!("not on a server")
        };
        assert_eq!((server.players, server.capacity), (7, 64));
        assert_eq!(server.custom.unwrap().state.as_deref(), Some("Downtown"));
        server_said(None);
        let Doing::Server(server) = STATE.lock().unwrap().wish.doing.clone() else {
            panic!("not on a server")
        };
        assert_eq!(server.custom, None);
        assert_eq!(server.players, 7);
        // The game started again on the same server goes on counting; another one starts anew.
        super::on_server(SERVER_ID, Some(listed()), 3, 32, 90);
        let since = || match &STATE.lock().unwrap().wish.doing {
            Doing::Server(server) => server.since,
            _ => panic!("not on a server"),
        };
        assert_eq!(since(), 5);
        super::on_server("local-0f3c", None, 0, 8, 90);
        assert_eq!(since(), 90);
        // Joined by its address: the portal's page comes later, for the server it was read for.
        let shown = || match &STATE.lock().unwrap().wish.doing {
            Doing::Server(server) => server.listed.clone(),
            _ => panic!("not on a server"),
        };
        found_listed("another", Some(listed()));
        assert_eq!(shown(), None);
        found_listed("local-0f3c", Some(listed()));
        assert_eq!(shown(), Some(listed()));
        super::on_server("local-0f3c", None, 0, 8, 91);
        assert_eq!(shown(), Some(listed()), "the same server started again");
        found_listed("local-0f3c", None);
        assert_eq!(shown(), None);
        stopped_playing();
        server_said(Some(&json!({ "players": 1, "capacity": 2 })));
        assert_eq!(STATE.lock().unwrap().wish.doing, Doing::Launcher);
    }

    fn on_server_for_test() {
        super::on_server(SERVER_ID, Some(listed()), 3, 32, 5);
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
    fn beside_single_player_nothing_shows_and_a_join_is_heard() {
        let mut speaker = Speaker::new(Some(ROME_VI));
        let at = Instant::now();
        let join = r#"{"cmd":"DISPATCH","evt":"ACTIVITY_JOIN","data":{"secret":"romevi-join:x"}}"#;
        let (link, written) = fake::link(ROME_VI, &[(link::FRAME, join)]);
        let mut discord = Some(link);
        let mut connect = |_: &str| discord.take().ok_or(Missed::NoDiscord);
        assert_eq!(wanted(&Doing::Quiet, Some(ROME_VI)), None);
        speaker.step(true, &Doing::Quiet, at, &mut connect);
        assert!(speaker.link.is_none() && speaker.reported.is_empty());
        speaker.lend_ear(true, &mut connect);
        assert_eq!(speaker.listen().as_deref(), Some("romevi-join:x"));
        assert!(activities(&written).is_empty());
        // Only while the player shows their servers.
        let wish = |on, show_server| Wish {
            on,
            show_server,
            doing: Doing::Quiet,
            asked: None,
            keeps_floor: true,
            server_lost: false,
        };
        assert!(wish(true, true).only_hears());
        assert!(!wish(true, false).only_hears() && !wish(false, true).only_hears());
    }

    #[test]
    fn nothing_shows_of_a_server_the_game_lost_until_it_is_back() {
        let wish = |doing, server_lost| Wish {
            on: true,
            show_server: true,
            doing,
            asked: None,
            keeps_floor: false,
            server_lost,
        };
        let server = Doing::Server(Box::new(OnServer {
            key: SERVER_ID.into(),
            listed: Some(listed()),
            players: 3,
            capacity: 32,
            since: 5,
            custom: None,
        }));
        assert_eq!(wish(server.clone(), true).shown(), Doing::Quiet);
        assert_eq!(
            wanted(&wish(server.clone(), true).shown(), Some(ROME_VI)),
            None
        );
        assert_eq!(wish(server.clone(), false).shown(), server);
        // A game on no server has none to lose.
        assert_eq!(wish(Doing::Launcher, true).shown(), Doing::Launcher);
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

    const JOINED: (u32, &str) = (
        link::FRAME,
        r#"{"cmd":"DISPATCH","evt":"ACTIVITY_JOIN","data":{"secret":"romevi-join:x"}}"#,
    );
    const ASKS: (u32, &str) = (
        link::FRAME,
        r#"{"cmd":"DISPATCH","evt":"ACTIVITY_JOIN_REQUEST","data":{"user":{"id":"100000000000000042"}}}"#,
    );

    fn let_in(written: &fake::Written) -> usize {
        let frames = fake::frames(&written.lock().unwrap());
        let invites = frames
            .iter()
            .filter(|(_, body)| body["cmd"] == "SEND_ACTIVITY_JOIN_INVITE");
        invites.count()
    }

    #[test]
    fn a_join_is_heard_and_a_friend_who_asks_is_let_in_only_while_joinable() {
        let mut speaker = Speaker::new(Some(ROME_VI));
        let at = Instant::now();
        let (link, written) = fake::link(ROME_VI, &[TAKEN, ASKS, TAKEN, JOINED]);
        let mut discord = vec![Ok(link)];
        speaker.step(true, &on_server(None), at, &mut |_| discord.pop().unwrap());
        assert_eq!(speaker.listen().as_deref(), Some("romevi-join:x"));
        assert_eq!(speaker.listen(), None, "once");
        assert_eq!(let_in(&written), 1);

        let mut speaker = Speaker::new(Some(ROME_VI));
        let (link, written) = fake::link(ROME_VI, &[TAKEN, ASKS]);
        let mut discord = vec![Ok(link)];
        speaker.step(true, &Doing::Launcher, at, &mut |_| discord.pop().unwrap());
        assert_eq!(speaker.listen(), None);
        assert_eq!(let_in(&written), 0);
    }

    #[test]
    fn a_launch_for_a_join_is_heard_without_showing_anything_while_the_presence_is_off() {
        let mut speaker = Speaker::new(Some(ROME_VI));
        let at = Instant::now();
        let (link, written) = fake::link(ROME_VI, &[JOINED]);
        let mut discord = vec![Ok(link)];
        speaker.lend_ear(false, &mut |_| panic!("not asked"));
        speaker.step(false, &Doing::Launcher, at, &mut |_| panic!("off"));
        speaker.lend_ear(true, &mut |app| {
            assert_eq!(app, ROME_VI);
            discord.pop().unwrap()
        });
        assert_eq!(speaker.listen().as_deref(), Some("romevi-join:x"));
        assert!(activities(&written).is_empty());
        speaker.lend_ear(false, &mut |_| panic!("connected"));
        assert!(speaker.ear.is_none());
        // Shown as ROME VI already: that connection hears it.
        let (link, _) = fake::link(ROME_VI, &[]);
        speaker.link = Some(link);
        speaker.lend_ear(true, &mut |_| panic!("connected twice"));
        // Shown as a server's own application: a second one listens.
        let (link, _) = fake::link("123456789012345678", &[]);
        speaker.link = Some(link);
        let (ear, _) = fake::link(ROME_VI, &[]);
        let mut discord = vec![Ok(ear)];
        speaker.lend_ear(true, &mut |_| discord.pop().unwrap());
        assert!(speaker.ear.is_some());
    }

    #[test]
    fn a_discord_that_refuses_the_join_still_shows_the_server() {
        let refusal =
            r#"{"cmd":"SET_ACTIVITY","evt":"ERROR","data":{"code":4000,"message":"secrets"}}"#;
        let mut speaker = Speaker::new(Some(ROME_VI));
        let (link, written) = fake::link(ROME_VI, &[(link::FRAME, refusal), TAKEN]);
        let mut discord = vec![Ok(link)];
        let at = Instant::now();
        let wait = speaker.step(true, &on_server(None), at, &mut |_| discord.pop().unwrap());
        assert_eq!(wait, RESEND);
        assert!(!speaker.joinable);
        let sent = activities(&written);
        assert_eq!(sent.len(), 2);
        assert!(sent[0].get("secrets").is_some());
        assert!(sent[1].get("secrets").is_none());
        assert_eq!(
            sent[1]["party"],
            json!({ "id": SERVER_ID, "size": [3, 32] })
        );
    }

    #[test]
    fn only_the_launch_command_of_rome_vis_application_asks_for_a_join() {
        let own = Some(ROME_VI);
        assert!(launches(own, "discord-100000000000000001://"));
        assert!(launches(own, "discord-100000000000000001:///x"));
        assert!(!launches(own, "discord-100000000000000002://"));
        assert!(!launches(own, "romevi://connect/x"));
        assert!(!launches(own, "discord-100000000000000001"));
        assert!(!launches(None, "discord-://"));
        assert!(!launches(None, "romevi://"));
    }

    #[test]
    fn the_launch_command_registered_is_the_applications() {
        let config: Value = serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let schemes = config["plugins"]["deep-link"]["desktop"]["schemes"].clone();
        let own = platform_app().expect("ROME VI has a Discord application");
        assert_eq!(schemes, json!(["romevi", format!("discord-{own}")]));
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
