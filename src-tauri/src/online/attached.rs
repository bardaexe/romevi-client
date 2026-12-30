// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game another launcher started that this launcher answers ([`super::attach`]): one at a time,
//! from its first line until its process ends. In single player it has a link that joins nothing,
//! and through it the player's overlay.

pub(crate) mod after;
mod others;

pub(crate) use after::close;
use after::tells_its_end;
use others::others;
pub(crate) use others::VIPER;

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use super::attach::{Attach, Kept, Link, Runtime, Start, Switches};
use super::join::{GameLink, LinkControl, LinkShared};
use super::overlay::Playing;

/// What else is in the game, by the files' names (romevi-server `platform/self_check.rs`). It
/// informs the player; what a server relies on is not this.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Found {
    /// Other mods and loaders.
    #[serde(default)]
    pub loaders: Vec<String>,
    /// Those of `loaders` that are VIper's, which every start into a server switches off.
    #[serde(default)]
    pub viper: Vec<String>,
    /// VISE's files.
    #[serde(default)]
    pub vise: Vec<String>,
}

/// ROME VI's own file in a mods folder.
pub(crate) const OWN_MOD: &str = "romevi.dll";

/// How the player's game was started, and what its runtime can be told: what a start of it into a
/// server, and back, needs.
#[derive(Clone)]
pub(crate) struct Game {
    /// Its program, as Windows names it.
    pub program: PathBuf,
    /// The folder of the version of ROME VI in it.
    pub version: PathBuf,
    pub switches: Switches,
    pub mods_folders: Vec<PathBuf>,
    /// What of the player's settings a server's run starts with.
    pub kept: Vec<Kept>,
    /// The start the player's launcher made, whatever this launcher started since.
    pub start: Start,
}

struct Attached {
    /// The number of this run of the game: a start by this launcher is the next one.
    run: u64,
    pid: u32,
    /// The version of ROME VI in the game.
    version: String,
    runtime: Runtime,
    game: Game,
    found: Option<Found>,
    /// The game is on a server: this launcher started it into one, or it joined one from its story.
    on_server: bool,
    question: Question,
    link: GameLink,
    /// Its overlay's program is of its version.
    _overlay: Playing,
}

/// What a join asks the player first ([`asks_first`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Asks {
    /// To leave the story, in the running game.
    Join,
    /// To restart the game, without the other mods it named (often none).
    Restart(Vec<String>),
}

/// The question before a join, which ends the story that runs: the player's yes is to this one alone, and
/// to one join.
#[derive(Default)]
struct Question {
    asked: Option<Asks>,
    agreed: Option<Asks>,
}

impl Question {
    /// Whether the player must be asked this first. A yes is used up. One to a restart is one to a join in
    /// the running game too, which takes less from them.
    fn is_due(&mut self, asks: &Asks) -> bool {
        let agreed = self.agreed.take();
        let enough = agreed.is_some_and(|agreed| agreed == *asks || *asks == Asks::Join);
        let due = !enough;
        self.asked = due.then(|| asks.clone());
        due
    }

    /// The player's yes, to what the window said when they gave it: it follows the game, so whether that
    /// restarts (`restart`) may be another than when it was asked.
    fn agree(&mut self, restart: bool) {
        self.agreed = self.asked.take().map(|asked| match asked {
            Asks::Restart(mods) if !mods.is_empty() => Asks::Restart(mods),
            _ if restart => Asks::Restart(Vec::new()),
            _ => Asks::Join,
        });
    }
}

/// The game, and when the last one ended.
#[derive(Default)]
struct Now {
    game: Option<Attached>,
    ended: Option<Instant>,
    /// This launcher closes the game and starts it again.
    restarting: bool,
    /// The number of the last run.
    runs: u64,
    /// The last game's link and how the player's launcher started it, once it ended.
    last: Option<(String, Start)>,
    /// The mods folders of the last game, once it ended.
    mods_folders: Vec<std::path::PathBuf>,
    /// What a run started here told of itself before it was known ([`started`]): it tells it once.
    early: Option<Found>,
}

static NOW: Mutex<Now> = Mutex::new(Now {
    game: None,
    ended: None,
    restarting: false,
    runs: 0,
    last: None,
    mods_folders: Vec::new(),
    early: None,
});
/// One game asks at a time.
static ASKING: Mutex<()> = Mutex::new(());
/// Hears of every change, for the overlay to ask again.
static CHANGED: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);

fn now() -> std::sync::MutexGuard<'static, Now> {
    NOW.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(super) fn changed() {
    let hears = CHANGED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hears) = hears.as_ref() {
        hears();
    }
}

/// `hears` is called whenever what [`view`] says may have changed.
pub(crate) fn on_change(hears: impl Fn() + Send + 'static) {
    *CHANGED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(hears));
}

/// Takes a game home that lost its server, with why, for the player.
type TakesHome = Box<dyn Fn(String) + Send>;
static LOST_SERVER: Mutex<Option<TakesHome>> = Mutex::new(None);

/// `takes_home` is called for a game that is not on its server any more ([`lost_server`]).
pub(crate) fn on_lost_server(takes_home: impl Fn(String) + Send + 'static) {
    *LOST_SERVER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(takes_home));
}

/// The game of `link` is not on its server any more, for good, for `reason`: it goes back to single
/// player as when the player leaves. Refused for any other game than the one another launcher
/// started; that one closes.
pub(super) fn lost_server(link: &LinkShared, reason: String) -> Result<(), String> {
    let refused = || msg_str!("The game is not on a server.").to_owned();
    if run().is_none_or(|(_, control)| !control.is_of(link)) {
        return Err(refused());
    }
    let takes_home = LOST_SERVER.lock().unwrap_or_else(|e| e.into_inner());
    takes_home.as_ref().ok_or_else(refused)?(reason);
    Ok(())
}

/// Tells how the game is connected ([`super::connection`]) when it says nothing itself any more:
/// looked at beside [`look`].
pub(crate) fn tell_connection() {
    if let Some((_, control)) = run() {
        super::connection::tell(control.connection());
    }
}

/// Whether the process `pid` may have the link of the game there is: that game itself, started again
/// by itself with the link it had, or the next one after it ended.
#[derive(Debug, PartialEq, Eq)]
enum LinkFor {
    /// It keeps the link there is.
    Same,
    /// It gets a new one.
    New,
    /// Another game has it and still runs.
    Taken,
}

fn asks(has: Option<(u32, &str, bool)>, pid: u32, link: Option<&str>) -> LinkFor {
    match has {
        None => LinkFor::New,
        Some((_, secret, _)) if link == Some(secret) => LinkFor::Same,
        Some((game, _, true)) if game != pid => LinkFor::Taken,
        Some(_) => LinkFor::New,
    }
}

/// The game of process `pid` is this launcher's to answer from now on.
pub(super) fn attach(attach: Attach, pid: u32) -> Result<Link, String> {
    let _turn = ASKING.lock().unwrap_or_else(|e| e.into_inner());
    let before = {
        let mut now = now();
        let alive = crate::platform::process_alive;
        let has = now.game.as_ref();
        let has = has.map(|game| (game.pid, game.link.secret(), alive(game.pid)));
        match asks(has, pid, attach.link.as_deref()) {
            LinkFor::Taken => {
                return Err(msg_str!("ROME VI already runs with another game.").into());
            }
            LinkFor::Same => {
                let game = now.game.as_mut().expect("the game whose link it is");
                game.pid = pid;
                tells_its_end(pid, &game.link);
                return Ok(link_of(&game.link));
            }
            LinkFor::New => {}
        }
        // A game this launcher started is followed by its own job.
        if now.game.is_none() && super::overlay::has_game() {
            return Err(msg_str!("ROME VI already runs with another game.").into());
        }
        let last = now.game.as_ref().map(ended);
        now.last = last.or(now.last.take());
        now.game.take()
    };
    // The one before goes first: its overlay ends with it. Its link may be asked something, so the
    // state is free meanwhile.
    drop(before);
    let program = crate::platform::program_of(pid)
        .ok_or(msg_str!("The launcher could not tell which game asks."))?;
    let folder = super::mod_home::version(&super::mod_home::home(), &attach.version).ok_or(
        msg_str!("ROME VI's files are not complete. Install ROME VI for your launcher again."),
    )?;
    let link = GameLink::idle()?;
    tells_its_end(pid, &link);
    let answer = link_of(&link);
    let game = Game {
        program,
        version: folder.clone(),
        switches: attach.switches,
        mods_folders: attach.mods_folders,
        kept: attach.settings.into_iter().chain(attach.carry).collect(),
        start: attach.start,
    };
    let mut now = now();
    let game = Game {
        start: first_start(now.last.take(), attach.link.as_deref(), game.start),
        ..game
    };
    now.runs += 1;
    now.game = Some(Attached {
        run: now.runs,
        pid,
        version: attach.version,
        runtime: attach.runtime,
        game,
        found: None,
        on_server: false,
        question: Question::default(),
        link,
        _overlay: Playing::as_a_mod(folder.clone()),
    });
    drop(now);
    changed();
    after::follow(&folder);
    Ok(answer)
}

fn ended(game: &Attached) -> (String, Start) {
    (game.link.secret().to_owned(), game.game.start.clone())
}

/// How the player's launcher started a game that asks with `link`. A title that started itself again
/// after its first process was let go of has the variables of its first run in it, so what that one
/// told counts.
fn first_start(last: Option<(String, Start)>, link: Option<&str>, told: Start) -> Start {
    match last {
        Some((secret, first)) if link == Some(secret.as_str()) => first,
        _ => told,
    }
}

fn link_of(link: &GameLink) -> Link {
    let (pipe, secret) = link.ends();
    Link { pipe, secret }
}

/// The game told what else is in it.
pub(super) fn found(found: Found) {
    let mut now = now();
    if now.game.is_none() && now.restarting {
        now.early = Some(found);
        return;
    }
    let Some(game) = now.game.as_mut() else {
        return;
    };
    if game.found.as_ref() != Some(&found) {
        game.found = Some(found);
        drop(now);
        changed();
    }
}

/// How it is with such games: one runs, or none has for this long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Playing,
    /// Since the last one ended; none if there was none yet.
    Without(Option<std::time::Duration>),
}

/// Looks whether the game still runs, and lets go of one that does not. A runtime may start itself
/// again as another process, which keeps its link without asking. Another process of its program, one
/// that prepares its shaders for instance, is not the game.
pub(crate) fn look() -> State {
    let mut now = now();
    if now.restarting {
        return State::Playing;
    }
    let Some(game) = now.game.as_mut() else {
        return State::Without(now.ended.map(|ended| ended.elapsed()));
    };
    if crate::platform::process_alive(game.pid) {
        return State::Playing;
    }
    if let Some(next) = crate::platform::started_by(game.pid, &game.game.program) {
        game.pid = next;
        tells_its_end(next, &game.link);
        return State::Playing;
    }
    let gone = now.game.take();
    now.last = gone.as_ref().map(ended);
    now.ended = Some(Instant::now());
    now.mods_folders = after::folders_of(gone.as_ref());
    drop(now);
    // Its link and its overlay close without holding anyone up.
    drop(gone);
    after::renew_first_dll();
    changed();
    State::Without(Some(std::time::Duration::ZERO))
}

/// The run there is, by its number, and its link to queue a way to a server on.
pub(crate) fn run() -> Option<(u64, LinkControl)> {
    let now = now();
    let game = now.game.as_ref()?;
    Some((game.run, game.link.control()))
}

/// How a game is: none, in single player, or on a server where this launcher took it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Plays {
    Nothing,
    SinglePlayer,
    Online,
}

pub(crate) fn plays() -> Plays {
    let now = now();
    match &now.game {
        // Between two runs nothing changes.
        None if now.restarting => Plays::Online,
        None => Plays::Nothing,
        Some(game) if game.on_server => Plays::Online,
        Some(_) => Plays::SinglePlayer,
    }
}

/// What the player agreed to and no join has used up yet.
pub(crate) fn agreed() -> Option<Asks> {
    now().game.as_ref()?.question.agreed.clone()
}

/// The run `run` of the game went to a server from its story, or back, without a new start.
pub(crate) fn went(run: u64, on_server: bool) {
    if let Some(game) = now().game.as_mut().filter(|game| game.run == run) {
        game.on_server = on_server;
    }
    changed();
}

/// Why the game has to restart for a server, in a short sentence for the player; none when there is
/// nothing they could do about it. `why` is the game's word (romevi-server `frame/switch/entering`).
fn why_restart(why: Option<&str>) -> Option<&'static str> {
    match why? {
        "mission" => Some(msg_str!(
            "You are in a mission. Outside of one you can join without a restart."
        )),
        "starting" => Some(msg_str!(
            "Your story is still loading. Once you can play, you can join without a restart."
        )),
        "scene" => Some(msg_str!(
            "A scene is playing. Once you can play, you can join without a restart."
        )),
        _ => None,
    }
}

/// The player agreed to what the last join asked ([`asks_first`]), when the window said that the game
/// restarts for it, or that it does not.
pub(crate) fn agree(restart: bool) {
    if let Some(game) = now().game.as_mut() {
        game.question.agree(restart);
    }
}

/// What a join from the story asks the player first: whether it may end, in the running game when that says
/// it can, else by a restart, with a word on why if there is one. An error says what stays in the way.
pub(crate) fn asks_first() -> Result<Option<(Asks, Option<&'static str>)>, String> {
    let mut now = now();
    let game = now.game.as_mut().ok_or(msg_str!("No game is running"))?;
    if game.on_server {
        return Ok(None);
    }
    // The game would close, and nobody would be left to start it again.
    if crate::platform::ends_with(game.pid) {
        return Err(msg_str!(
            "The launcher you started the game with ends ROME VI together with the game, so the game can't restart into a server. Open ROME VI's launcher first, start the game again, then join."
        )
        .into());
    }
    let found = game.found.as_ref().ok_or(msg_str!(
        "ROME VI is still looking which other mods are in the game. Try again in a moment."
    ))?;
    let folders = &game.game.mods_folders;
    let beside = game.game.program.parent();
    let place_of = |name: &str| {
        let has = |folder: &std::path::Path| folder.join(name).is_file();
        let plain = !name.contains(['\\', '/']) && !beside.is_some_and(has);
        folders
            .iter()
            .find(|folder| plain && has(folder))
            .map(|folder| folder.join(name).display().to_string())
    };
    let can = game.game.switches.holds_mods_back();
    let mods = others(found, &place_of, can, &game.runtime.name)?;
    let says = game.link.control().switch_now().1.unwrap_or_default();
    let (asks, why) = if says.in_place && mods.is_empty() {
        (Asks::Join, None)
    } else {
        (Asks::Restart(mods), why_restart(says.why.as_deref()))
    };
    Ok(game.question.is_due(&asks).then_some((asks, why)))
}

/// The game, for a start of it by this launcher, and its process.
pub(crate) fn game() -> Option<(Game, u32)> {
    let now = now();
    now.game.as_ref().map(|game| (game.game.clone(), game.pid))
}

/// The version of ROME VI the game loads at its next start is used for it from then on: a newer one
/// may have come while it ran.
pub(crate) fn next_version() {
    let next = super::mod_home::next(&super::mod_home::home());
    let name = |folder: &PathBuf| Some(folder.file_name()?.to_str()?.to_owned());
    if let (Some(folder), Some(game)) = (next, now().game.as_mut()) {
        if let Some(version) = name(&folder) {
            game.version = version;
            game.game.version = folder;
        }
    }
}

/// While held, the game is on its way from one run to the next: it counts as running.
pub(crate) struct Restarting(());

impl Restarting {
    pub(crate) fn begin() -> Self {
        now().restarting = true;
        Self(())
    }
}

impl Drop for Restarting {
    fn drop(&mut self) {
        now().restarting = false;
    }
}

/// This launcher started the game again, as process `pid` with `link`; `online`: into a server. The
/// run's number, or none when nothing is known of a game any more.
pub(crate) fn started(pid: u32, link: GameLink, online: bool) -> Option<u64> {
    let before = {
        let mut now = now();
        now.early = None;
        now.game.take()?
    };
    let Attached {
        version,
        runtime,
        game,
        link: before,
        _overlay: overlay,
        ..
    } = before;
    // Both end before the new run's are there.
    drop((overlay, before));
    tells_its_end(pid, &link);
    let mut now = now();
    now.runs += 1;
    let run = now.runs;
    let found = now.early.take();
    now.game = Some(Attached {
        run,
        pid,
        version,
        runtime,
        found,
        on_server: online,
        question: Question::default(),
        link,
        _overlay: Playing::as_a_mod(game.version.clone()),
        game,
    });
    drop(now);
    changed();
    Some(run)
}

/// The game as the pages show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct View {
    /// The runtime's name and version.
    runtime: String,
    /// Whether that release was checked with ROME VI.
    known: bool,
    /// The version of ROME VI in the game.
    version: String,
    /// The runtime's program, by its file name.
    program: String,
    /// What else is in the game; null until it told.
    found: Option<Found>,
    /// The next version of ROME VI on its way; null when there is none.
    update: Option<after::Update>,
    /// The player pressed Join in Discord: the overlay takes the server (`take_link`) and joins.
    invited: bool,
    /// What a join from the story does now; null on a server.
    join: Option<JoinNow>,
}

/// Whether a join from the story restarts the game now, for the window that asks about one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct JoinNow {
    restart: bool,
    /// Why, when the player can do something about it.
    why: Option<String>,
}

impl JoinNow {
    fn of(can_join: Option<(bool, Option<String>)>) -> Self {
        let (in_place, why) = can_join.unwrap_or_default();
        let why = why_restart(why.as_deref()).filter(|_| !in_place);
        Self {
            restart: !in_place,
            why: why.map(crate::core::i18n::localize),
        }
    }
}

/// The game there is, for the pages.
pub(crate) fn view() -> Option<View> {
    let now = now();
    let game = now.game.as_ref()?;
    Some(View {
        runtime: game.runtime.name.clone(),
        known: game.runtime.known,
        version: game.version.clone(),
        program: (game.game.program.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        found: game.found.clone(),
        update: after::update(),
        invited: super::links::waits_for_the_overlay(),
        join: (!game.on_server).then(|| JoinNow::of(game.link.control().can_join())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_game_at_a_time_has_the_link_and_keeps_it_when_it_starts_itself_again() {
        let (mine, other) = ("the link's secret", "another");
        assert_eq!(asks(None, 10, None), LinkFor::New);
        // The game's own relaunch is another process with the link it had.
        assert_eq!(asks(Some((10, mine, false)), 11, Some(mine)), LinkFor::Same);
        assert_eq!(asks(Some((10, mine, true)), 11, Some(mine)), LinkFor::Same);
        // A second game while the first runs.
        assert_eq!(asks(Some((10, mine, true)), 11, None), LinkFor::Taken);
        assert_eq!(
            asks(Some((10, mine, true)), 11, Some(other)),
            LinkFor::Taken
        );
        // The next game, and the same process asking anew.
        assert_eq!(asks(Some((10, mine, false)), 11, Some(other)), LinkFor::New);
        assert_eq!(asks(Some((10, mine, true)), 10, None), LinkFor::New);
    }

    #[test]
    fn a_title_that_started_itself_again_keeps_how_it_was_started_first() {
        let start = |line: &str| Start {
            command_line: line.into(),
            ..Start::default()
        };
        let line = |last: Option<&str>, link: Option<&str>| {
            let last = last.map(|secret| (secret.to_owned(), start("first")));
            first_start(last, link, start("told")).command_line
        };
        assert_eq!(line(Some("mine"), Some("mine")), "first");
        assert_eq!(line(Some("mine"), Some("another")), "told");
        assert_eq!(line(Some("mine"), None), "told");
        assert_eq!(line(None, Some("mine")), "told");
    }

    #[test]
    fn a_yes_is_to_what_was_asked_and_to_one_join() {
        let restart = Asks::Restart(Vec::new());
        let without = Asks::Restart(vec!["fps.dll".to_owned()]);
        let mut question = Question::default();
        // A yes nobody asked for is none.
        question.agree(true);
        assert!(question.is_due(&restart));
        question.agree(true);
        assert!(!question.is_due(&restart));
        // The join was refused, and the story went on.
        assert!(question.is_due(&restart));
        question.agree(true);
        // Another mod was found meanwhile.
        assert!(question.is_due(&without));
        question.agree(true);
        assert!(!question.is_due(&without));
        // A yes to a join in the running game is none to a restart.
        assert!(question.is_due(&Asks::Join));
        question.agree(false);
        assert!(question.is_due(&restart));
    }

    #[test]
    fn a_yes_is_to_what_the_window_said_when_it_was_given() {
        let restart = Asks::Restart(Vec::new());
        let mut question = Question::default();
        // Asked while the story loaded; the game was ready before the player answered.
        assert!(question.is_due(&restart));
        question.agree(false);
        assert!(!question.is_due(&Asks::Join));
        assert!(question.is_due(&restart));
        question.agree(false);
        assert!(question.is_due(&restart), "nobody agreed to a restart");
        // Ready just after they agreed to a restart: the join goes on, with no second question.
        question.agree(true);
        assert!(!question.is_due(&Asks::Join));
        // A mission began while the window was open.
        assert!(question.is_due(&Asks::Join));
        question.agree(true);
        assert!(!question.is_due(&restart));
    }

    #[test]
    fn the_window_hears_whether_a_join_restarts_the_game_now() {
        let says =
            |in_place, why: Option<&str>| JoinNow::of(Some((in_place, why.map(str::to_owned))));
        assert!(says(false, Some("starting")).why.is_some());
        assert!(says(false, Some("starting")).restart);
        assert_eq!(
            says(true, None),
            JoinNow {
                restart: false,
                why: None
            }
        );
        assert!(JoinNow::of(None).restart, "a game that said nothing yet");
    }

    #[test]
    fn a_restart_says_why_only_where_the_player_can_do_something_about_it() {
        assert!(why_restart(Some("mission")).unwrap().contains("mission"));
        assert!(why_restart(Some("starting")).is_some());
        assert!(why_restart(Some("scene")).unwrap().contains("scene"));
        for silent in [None, Some("off"), Some("game"), Some("streamed")] {
            assert_eq!(why_restart(silent), None);
        }
    }

    #[test]
    fn without_a_game_nothing_is_shown_or_closed() {
        assert_eq!(view(), None);
        assert!(!close());
        assert!(matches!(look(), State::Without(_)));
        found(Found::default());
        assert_eq!(view(), None);
        assert!(now().early.is_none());
        // Between two runs it is the next one's, which says it once and may be quicker than us.
        let restarting = Restarting::begin();
        found(Found::default());
        assert_eq!(now().early.take(), Some(Found::default()));
        drop(restarting);
    }
}
