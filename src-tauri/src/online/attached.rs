// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game another launcher started that this launcher answers ([`super::attach`]): one at a time,
//! from its first line until its process ends. In single player it has a link that joins nothing,
//! and through it the player's overlay.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use super::attach::{Attach, Link, Runtime, Settings, Start, Switches};
use super::join::{GameLink, LinkControl};
use super::overlay::Playing;

/// What else is in the game, by the files' names (romevi-server `platform/self_check.rs`). It
/// informs the player; what a server relies on is not this.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Found {
    /// Other mods and loaders.
    #[serde(default)]
    pub loaders: Vec<String>,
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
    pub settings: Option<Settings>,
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
    /// This run was started by this launcher, into a server.
    by_us: bool,
    /// The player agreed to a start without their other mods.
    agreed: bool,
    link: GameLink,
    /// Its overlay's program is of its version.
    _overlay: Playing,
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
}

static NOW: Mutex<Now> = Mutex::new(Now {
    game: None,
    ended: None,
    restarting: false,
    runs: 0,
});
/// One game asks at a time.
static ASKING: Mutex<()> = Mutex::new(());
/// Hears of every change, for the overlay to ask again.
static CHANGED: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);

fn now() -> std::sync::MutexGuard<'static, Now> {
    NOW.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn changed() {
    let hears = CHANGED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hears) = hears.as_ref() {
        hears();
    }
}

/// `hears` is called whenever what [`view`] says may have changed.
pub(crate) fn on_change(hears: impl Fn() + Send + 'static) {
    *CHANGED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(hears));
}

/// Whether the process `pid` may have the link of the game there is: that game itself, started again
/// by itself with the link it had, or the next one after it ended.
#[derive(Debug, PartialEq, Eq)]
enum Asks {
    /// It keeps the link there is.
    Same,
    /// It gets a new one.
    New,
    /// Another game has it and still runs.
    Taken,
}

fn asks(has: Option<(u32, &str, bool)>, pid: u32, link: Option<&str>) -> Asks {
    match has {
        None => Asks::New,
        Some((_, secret, _)) if link == Some(secret) => Asks::Same,
        Some((game, _, true)) if game != pid => Asks::Taken,
        Some(_) => Asks::New,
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
            Asks::Taken => {
                return Err(msg_str!("ROME VI already runs with another game.").into());
            }
            Asks::Same => {
                let game = now.game.as_mut().expect("the game whose link it is");
                game.pid = pid;
                return Ok(link_of(&game.link));
            }
            Asks::New => {}
        }
        // A game this launcher started is followed by its own job.
        if now.game.is_none() && super::overlay::has_game() {
            return Err(msg_str!("ROME VI already runs with another game.").into());
        }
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
    let answer = link_of(&link);
    let game = Game {
        program,
        version: folder.clone(),
        switches: attach.switches,
        mods_folders: attach.mods_folders,
        settings: attach.settings,
        start: attach.start,
    };
    let mut now = now();
    now.runs += 1;
    now.game = Some(Attached {
        run: now.runs,
        pid,
        version: attach.version,
        runtime: attach.runtime,
        game,
        found: None,
        by_us: false,
        agreed: false,
        link,
        _overlay: Playing::as_a_mod(folder.clone()),
    });
    drop(now);
    changed();
    super::mod_feed::follow(&folder, changed);
    Ok(answer)
}

fn link_of(link: &GameLink) -> Link {
    let (pipe, secret) = link.ends();
    Link { pipe, secret }
}

/// The game told what else is in it.
pub(super) fn found(found: Found) {
    let mut now = now();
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
/// again as another process, which keeps its link without asking.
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
    if let Some(next) = crate::platform::pid_of_program(&game.game.program) {
        game.pid = next;
        return State::Playing;
    }
    let gone = now.game.take();
    now.ended = Some(Instant::now());
    drop(now);
    // Its link and its overlay close without holding anyone up.
    drop(gone);
    changed();
    State::Without(Some(std::time::Duration::ZERO))
}

/// Closes the game as its window's close button does; false without one.
pub(crate) fn close() -> bool {
    let pid = now().game.as_ref().map(|game| game.pid);
    if let Some(pid) = pid {
        crate::platform::close_program(pid);
    }
    pid.is_some()
}

/// The run there is, by its number, and its link to queue a way to a server on.
pub(crate) fn run() -> Option<(u64, LinkControl)> {
    let now = now();
    let game = now.game.as_ref()?;
    Some((game.run, game.link.control()))
}

/// The player agreed to a start without their other mods, for this run of the game.
pub(crate) fn agree() {
    if let Some(game) = now().game.as_mut() {
        game.agreed = true;
    }
}

/// The other mods that a start into a server holds back: none, or those the player has not agreed
/// to yet. An error says what stays in the way, for the player.
pub(crate) fn held_back() -> Result<Vec<String>, String> {
    let now = now();
    let game = now.game.as_ref().ok_or(msg_str!("No game is running"))?;
    if game.by_us || game.agreed {
        return Ok(Vec::new());
    }
    let found = game.found.as_ref().ok_or(msg_str!(
        "ROME VI is still looking which other mods are in the game. Try again in a moment."
    ))?;
    let folders = &game.game.mods_folders;
    let beside = game.game.program.parent();
    let can = game.game.switches.holds_mods_back();
    let holds = |name: &str| {
        let has = |folder: &std::path::Path| folder.join(name).is_file();
        !name.contains(['\\', '/'])
            && folders.iter().any(|folder| has(folder))
            && !beside.is_some_and(has)
    };
    others(found, can.then_some(&holds), &game.runtime.name)
}

/// What [`held_back`] says of `found`: `holds` tells whether a start can leave a file out, and is none
/// for a runtime that always loads its mods.
fn others(
    found: &Found,
    holds: Option<&dyn Fn(&str) -> bool>,
    runtime: &str,
) -> Result<Vec<String>, String> {
    if !found.vise.is_empty() {
        return Err(msg_str!("VISE is installed in this game's folder. Turn it off in the launcher you started the game with, then start the game again.").into());
    }
    if found.loaders.is_empty() {
        return Ok(Vec::new());
    }
    let Some(holds) = holds else {
        let names = found.loaders.join(", ");
        return Err(msg!("ROME VI cannot start {runtime} without your other mods ({names}). Turn them off in the launcher you started the game with, then start the game again."));
    };
    let stay: Vec<&str> = (found.loaders.iter().map(String::as_str))
        .filter(|name| !holds(name))
        .collect();
    if stay.is_empty() {
        return Ok(found.loaders.clone());
    }
    let names = stay.join(", ");
    Err(msg!("ROME VI cannot leave out {names}, which loads with the game itself. Turn it off in the launcher you started the game with, then start the game again."))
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
    let before = now().game.take()?;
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
    let mut now = now();
    now.runs += 1;
    let run = now.runs;
    now.game = Some(Attached {
        run,
        pid,
        version,
        runtime,
        found: None,
        by_us: online,
        agreed: false,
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
    update: Option<super::mod_feed::Update>,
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
        update: super::mod_feed::update(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_game_at_a_time_has_the_link_and_keeps_it_when_it_starts_itself_again() {
        let (mine, other) = ("the link's secret", "another");
        assert_eq!(asks(None, 10, None), Asks::New);
        // The game's own relaunch is another process with the link it had.
        assert_eq!(asks(Some((10, mine, false)), 11, Some(mine)), Asks::Same);
        assert_eq!(asks(Some((10, mine, true)), 11, Some(mine)), Asks::Same);
        // A second game while the first runs.
        assert_eq!(asks(Some((10, mine, true)), 11, None), Asks::Taken);
        assert_eq!(asks(Some((10, mine, true)), 11, Some(other)), Asks::Taken);
        // The next game, and the same process asking anew.
        assert_eq!(asks(Some((10, mine, false)), 11, Some(other)), Asks::New);
        assert_eq!(asks(Some((10, mine, true)), 10, None), Asks::New);
    }

    #[test]
    fn a_mod_is_held_back_only_where_the_start_can_leave_it_out() {
        let names = |names: &[&str]| -> Vec<String> { names.iter().map(|&n| n.into()).collect() };
        let found = |loaders: &[&str], vise: &[&str]| Found {
            loaders: names(loaders),
            vise: names(vise),
        };
        let holds = |name: &str| name.starts_with("mod");
        let asked = |found: &Found| others(found, Some(&holds), "A runtime 1.0");
        assert_eq!(asked(&found(&[], &[])), Ok(vec![]));
        assert_eq!(
            asked(&found(&["mod-a.dll", "mod-b.asi"], &[])),
            Ok(names(&["mod-a.dll", "mod-b.asi"]))
        );
        // One that stays is named alone, and nothing is offered.
        let refused = asked(&found(&["mod-a.dll", "dinput8.dll"], &[])).unwrap_err();
        assert!(refused.contains("dinput8.dll") && !refused.contains("mod-a.dll"));
        assert!(asked(&found(&[], &["vise.ini"]))
            .unwrap_err()
            .starts_with("VISE"));
        // A runtime that cannot be told to: only with nothing else in it.
        let never = |found: &Found| others(found, None, "A runtime 1.0");
        assert_eq!(never(&found(&[], &[])), Ok(vec![]));
        let refused = never(&found(&["mod-a.dll"], &[])).unwrap_err();
        assert!(refused.contains("A runtime 1.0") && refused.contains("mod-a.dll"));
    }

    #[test]
    fn without_a_game_nothing_is_shown_or_closed() {
        assert_eq!(view(), None);
        assert!(!close());
        assert!(matches!(look(), State::Without(_)));
        found(Found::default());
        assert_eq!(view(), None);
    }
}
