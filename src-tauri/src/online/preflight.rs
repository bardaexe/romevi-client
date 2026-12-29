// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Before the game starts into a server, or switches to one: the launcher joins it itself
//! first, so a join that cannot work is told at once, before a game process exists (or while
//! the game stays where it is).
//!
//! The steps are the join's own ([`super::join`]): connect with the server's key pinned,
//! `PUBLIC 1` and the protocol check against the game client build's mark
//! ([`super::build_protocol`]), the portal's join ticket, `AUTH`, the `LAUNCHER` lease. Then the
//! server's streamed assets come down on that connection as the player allows
//! ([`super::asset_download`]). The lease of a start is kept until the game joins with its own: the
//! server knows from it that the player comes, and what became of a game that never got there. A
//! switch gives it back at once: it only proved the join works. Any failure of the join is the
//! start's error; only the asset download is tolerated.
//!
//! Everything the player is asked is asked here, before the join ([`super::join_prompt`]): whether the
//! files come down, and what the server wants to be allowed ([`super::wishes`], [`super::permissions`]).
//! The lease is given back first (it would run out while the player reads), and their answer joins again:
//! two short joins rather than one held open. Nothing is downloaded on a join that has to ask.
//!
//! The portal's join ticket is asked every time and never kept: while the portal cannot be
//! reached, no server can be joined ([`portal_down`]).

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt::Display;
use std::net::SocketAddr;
use std::path::Path;

use super::asset_consent::{Remembered, Survey};
use super::asset_download::{self, Over, Prepared};
use super::asset_game;
use super::assets::Choice;
use super::join::{Joined, Lease, Purpose};
use super::join_prompt::{Answer, FilesChoice, Question, Said};
use super::permissions::{self, Choice as Allowed, Permission, PROFILE};
use super::profile_shares::{self, Mine};
use super::server_mods::listing::Set;
use super::server_mods::{self, Ask, Asked, Brought};
use super::wishes::Wish;

/// The server a start goes to: where it is, the id the portal knows it by, its key, the STUN
/// servers when the launcher punches through its router ([`super::punch`]), and the session
/// protocol the game client build speaks when its mark says.
pub(crate) struct Target<'a> {
    pub address: &'a str,
    /// Its name as the launcher knows it.
    pub name: &'a str,
    pub server_id: &'a str,
    pub key: Option<&'a str>,
    pub punch: Option<&'a [String]>,
    pub protocol: Option<&'a str>,
    /// How the game that runs already is now; none when the game starts for this join.
    pub running: Option<&'a dyn Fn() -> Running>,
    /// What the player said about a restart of it before.
    pub restart: RestartYes,
}

impl Target<'_> {
    fn running_now(&self) -> Running {
        self.running.map(|now| now()).unwrap_or_default()
    }

    /// Whether the running game must start anew for this server: programs among the mods the player is
    /// `asked` about, or something only a starting game takes in, as the server `says`.
    fn needs_start(&self, asked: Option<&Asked>, says: bool) -> bool {
        let programs = asked.is_some_and(|asked| asked.set.has_programs());
        self.running.is_some() && programs || says && self.running_now().started_alone
    }

    /// Whether the player is to be asked about a restart now, after what they said `so_far`.
    fn asks_restart(&self, needs_start: bool, so_far: &SoFar) -> bool {
        let restarts = self.running_now().restarts;
        !so_far.restart && self.restart.is_to_be_asked(needs_start, restarts)
    }
}

/// What a game that runs already says of a join.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Running {
    /// It cannot join as it runs now.
    pub restarts: bool,
    /// It was started into single player: a server that has something only a starting game takes in needs a
    /// restart.
    pub started_alone: bool,
}

/// What the player said about a restart of the running game before the server was looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RestartYes {
    /// They agreed to a join in the running game: any restart is asked about.
    Missing,
    /// They switch servers, which they know may restart the game: only one this server needs is asked about.
    Switch,
    /// They agreed to a restart.
    Given,
}

impl RestartYes {
    /// Whether the player is to be asked: this server needs a start, or the game cannot join as it runs.
    fn is_to_be_asked(self, needs_start: bool, restarts: bool) -> bool {
        match self {
            RestartYes::Missing => needs_start || restarts,
            RestartYes::Switch => needs_start,
            RestartYes::Given => false,
        }
    }
}

/// What the player allows of a server's streamed assets, their kept answer for the server, and
/// the most the cache may keep.
#[derive(Clone, Copy)]
pub(crate) struct Assets {
    pub choice: Choice,
    pub cache_gb: u64,
    pub remembered: Option<Remembered>,
}

/// What a preflight has of the player while it runs (tests answer themselves).
pub(crate) struct Player<'a> {
    /// Asks about a server's files and what it wants to be allowed.
    pub ask: &'a mut dyn FnMut(&Question) -> Answer,
    /// Hears the asset bytes here and their total.
    pub progress: &'a mut dyn FnMut(u64, u64),
    /// Whether they pressed Stop, or there is nobody left to do this for.
    pub stopped: &'a dyn Fn() -> bool,
}

/// How a preflight joins: address, portal id, pinned key, the build's protocol (tests replace
/// the network).
pub(crate) type Joiner<'a> =
    &'a dyn Fn(SocketAddr, &str, Option<&str>, Option<&str>) -> Result<Joined, String>;

/// How a refused portal reads, and the code the game's pipe gives such a refusal.
const PORTAL_DOWN_START: &str =
    "The ROME VI portal cannot be reached, so no server can be joined right now.";
pub(crate) const PORTAL_DOWN_CODE: &str = "portal_unreachable";

/// The player's words for a portal that cannot be reached when a join asks it for a ticket.
pub(crate) fn portal_down(error: impl Display) -> String {
    msg!(
        "The ROME VI portal cannot be reached, so no server can be joined right now. Check your connection and try again in a few minutes. ({e})",
        e = error
    )
}

/// Whether a join failed because the portal could not be reached.
pub(crate) fn is_portal_down(error: &str) -> bool {
    error.starts_with(PORTAL_DOWN_START)
}

/// How a refusal for a server that said nothing begins: to a line, and to the connection itself
/// ([`super::quic::Failure::message`]).
const SERVER_SILENT_WORDS: [&str; 2] = [
    "The server did not answer",
    "Could not reach the server at ",
];

/// Whether a join failed because the server said nothing, or not in time: it may the next moment. By
/// the launcher's own English, as such errors are until the window translates them.
pub(crate) fn is_server_silent(error: &str) -> bool {
    SERVER_SILENT_WORDS
        .iter()
        .any(|words| error.starts_with(words))
}

/// The preflight, then `start` with what the game starts with and the lease of the start, which the
/// game's link keeps; `start` runs only when the join worked.
pub(crate) fn before_start<T>(
    target: &Target,
    home: &Path,
    assets: Assets,
    player: &mut Player,
    start: impl FnOnce(Prepared, Option<Lease>) -> Result<T, String>,
) -> Result<T, String> {
    let (prepared, lease) = visit(target, home, assets, player)?;
    if let Some(lease) = &lease {
        lease.game_starts();
    }
    start(prepared, lease)
}

/// The preflight of a switch while the game plays elsewhere ([`super::switch`]): the same
/// checks, the game told nothing until they passed. What the player said holds for the visit that begins.
pub(crate) fn before_switch(
    target: &Target,
    home: &Path,
    assets: Assets,
    player: &mut Player,
) -> Result<Prepared, String> {
    // The game joins with a lease of its own, from where it is: this one only proved the join works.
    visit(target, home, assets, player).map(|(prepared, _)| prepared)
}

/// The preflight, and the player's visit to the server begun with what they said.
fn visit(
    target: &Target,
    home: &Path,
    assets: Assets,
    player: &mut Player,
) -> Result<(Prepared, Option<Lease>), String> {
    let server = super::sites::key(target.server_id, target.address);
    super::sites::named(server, target.name);
    let (prepared, lease) = check(target, &launchers_join(target), home, assets, player)?;
    asset_game::begins(server, &prepared.agreed);
    permissions::begins(server, &prepared.this_visit);
    server_mods::watch(server);
    Ok((prepared, lease))
}

/// What the player said so far on one join.
#[derive(Default)]
struct SoFar {
    /// The files they let come down.
    approved: Option<Survey>,
    /// The wishes they answered, or could not be asked about.
    answered: BTreeSet<Permission>,
    /// What they allowed for this visit only.
    this_visit: BTreeSet<Permission>,
    /// They agreed to a restart of the game.
    restart: bool,
    log: Vec<String>,
}

/// What one join of the launcher's found.
enum Look {
    /// What the game starts with, and the lease this was found out on.
    Done(Prepared, Option<Lease>),
    /// The player must say first: nothing was downloaded.
    Ask(Question),
    /// Something else is to be asked now than when it began: a new look.
    Again,
    /// The player pressed Stop while the files came down.
    Stopped,
}

/// An answer to keep for the server.
enum Keep<'a> {
    Wish(&'a Permission, bool),
    Files(&'a Survey),
    /// All of the server's mods.
    Mods(&'a Asked),
    /// The program that ended the game is tried again.
    TryAgain,
}

/// The join made, the assets downloaded on its connection: what the game starts with, and the
/// join's lease; or why no join can work.
pub(crate) fn check(
    target: &Target,
    join: Joiner,
    home: &Path,
    assets: Assets,
    player: &mut Player,
) -> Result<(Prepared, Option<Lease>), String> {
    let address = super::join::resolve(target.address)?;
    let key = super::sites::key(target.server_id, target.address);
    let mut assets = assets;
    // The portal is asked about profile fields once, and only for a server it knows that wants some.
    let mut shares: Option<Option<Mine>> = None;
    let mods = RefCell::new(server_mods::Visit::to(key, target.name));
    let look = |so_far: &SoFar, player: &mut Player| {
        let mut joined = join(address, target.server_id, target.key, target.protocol)?;
        let wishes = joined.lease.as_mut().map(|l| std::mem::take(&mut l.wishes));
        let wishes = wishes.unwrap_or_default();
        let on_the_portal = super::servers::server_id(key).is_some();
        if on_the_portal && wishes.iter().any(|wish| wish.permission.kind == PROFILE) {
            shares.get_or_insert_with(|| profile_shares::mine().ok());
        }
        let mine = shares.as_ref().and_then(Option::as_ref);
        let answered = |permission: &Permission| {
            so_far.answered.contains(permission) || permissions::kept(key, permission).is_some()
        };
        let wishes = to_ask(wishes, key, mine, &answered);
        let needs_start = joined.lease.as_ref().is_some_and(|lease| lease.needs_start);
        let mut mods = mods.borrow_mut();
        let (told, mut asked, try_again) = about_mods(&mut joined, &mut mods)?;
        let needs_start = target.needs_start(asked.as_ref(), needs_start);
        let asks_restart = target.asks_restart(needs_start, so_far);
        let asks = asks_restart || !wishes.is_empty() || asked.is_some() || try_again.is_some();
        // After the check the build's protocol and the server's are the same; an unknown build
        // asks at the server's.
        let protocol = target.protocol.unwrap_or(&joined.protocol).to_owned();
        assets.remembered = super::asset_consent::remembered(key);
        if !told.is_empty() {
            assets = with_mods(assets, asked.is_some());
        }
        if !asks && !told.is_empty() {
            if let Some(ended) = ended(mods.bring(&told, &joined, &protocol, home, player))? {
                return Ok(ended);
            }
        }
        let yes = (so_far.approved.as_ref(), asks);
        let over = asset_download::over(&joined, &protocol, home, &assets, yes, player);
        if !asks && !told.is_empty() && matches!(over, Over::Done(_)) {
            asset_download::whole(&joined, &protocol, home)?;
        }
        // The game makes its own join, on a connection of its own. A lease that is not handed on closes
        // before the player is asked anything.
        let lease = joined.lease.take();
        drop(joined);
        // The files took a while: the game may have to restart by now.
        let asks_restart = target.asks_restart(needs_start, so_far);
        let files = match over {
            Over::Stopped => return Ok(Look::Stopped),
            Over::Done(mut prepared) if !asks && !asks_restart => {
                let of_mods = target.running.is_some() && server_mods::needs_a_start(key);
                prepared.restart = needs_start || of_mods;
                return Ok(Look::Done(prepared, lease));
            }
            Over::Done(_) | Over::Held => None,
            Over::Ask(survey) => Some(survey),
        };
        let files = beside_mods(&mut asked, files);
        drop(lease);
        Ok(Look::Ask(Question {
            files,
            wishes,
            email_verified: mine.is_some_and(|mine| mine.email_verified),
            needs_start,
            asks_restart,
            mods: asked,
            try_again,
            vice_mods: None,
        }))
    };
    let keep = |answer: Keep| match answer {
        Keep::Wish(permission, allow) => permissions::keep(key, permission, allow),
        Keep::Files(survey) => {
            super::asset_consent::remember(key, target.name, true, survey.total);
            Ok(())
        }
        Keep::Mods(asked) => {
            mods.borrow().allow(&asked.set);
            Ok(())
        }
        Keep::TryAgain => {
            server_mods::try_again();
            Ok(())
        }
    };
    joins_asking(look, keep, player)
}

/// The mods the server told on `joined`, with what the player is to be asked about them: all of them, or
/// whether the program that ended the game is tried again.
fn about_mods(
    joined: &mut Joined,
    mods: &mut server_mods::Visit,
) -> Result<(Set, Option<Asked>, Option<String>), String> {
    let told = joined.lease.as_mut().map(|l| std::mem::take(&mut l.mods));
    let told = told.unwrap_or_default();
    Ok(match mods.question(&told)? {
        None => (told, None, None),
        Some(Ask::Mods(asked)) => (told, Some(asked), None),
        Some(Ask::TryAgain(names)) => (told, None, Some(names)),
    })
}

/// How a look ends when not every mod is here now; none when they are.
fn ended(brought: Result<Brought, String>) -> Result<Option<Look>, String> {
    match brought {
        Ok(Brought::Ready) => Ok(None),
        // Looked at anew: this time the player is asked about it as a program.
        Ok(Brought::AskAgain) => Ok(Some(Look::Again)),
        Ok(Brought::NeedsToken(why)) => Ok(Some(Look::Ask(Question {
            vice_mods: Some(why),
            ..Question::default()
        }))),
        Err(error) if error == crate::net::transfer::STOPPED => Ok(Some(Look::Stopped)),
        Err(error) => Err(error),
    }
}

/// On a server with mods one yes is for them and for the server's files: while it is `asked` for, only
/// the size of the files is looked at.
fn with_mods(assets: Assets, asked: bool) -> Assets {
    Assets {
        choice: if asked { Choice::Ask } else { Choice::Always },
        remembered: None,
        ..assets
    }
}

/// The `files` to ask about; beside mods they only add to what those download.
fn beside_mods(asked: &mut Option<Asked>, files: Option<Survey>) -> Option<Survey> {
    match (asked, files) {
        (Some(asked), Some(survey)) => {
            asked.download += survey.missing;
            None
        }
        (_, files) => files,
    }
}

/// The `wishes` of server `key` the player is to be asked about: those without an answer. Profile fields
/// only with the portal's word (`mine`), which holds their answers; and an email address nobody can get, as
/// it is not confirmed, is no reason to ask by itself.
fn to_ask(
    mut wishes: Vec<Wish>,
    key: &str,
    mine: Option<&Mine>,
    answered: &dyn Fn(&Permission) -> bool,
) -> Vec<Wish> {
    wishes.retain(|wish| {
        let permission = &wish.permission;
        let on_the_portal = permission.kind != PROFILE
            || permission
                .what
                .as_deref()
                .zip(mine)
                .is_some_and(|(field, mine)| !mine.answered(key, field));
        on_the_portal && !answered(permission)
    });
    let verified = mine.is_some_and(|mine| mine.email_verified);
    let cannot_be_given =
        |wish: &Wish| !verified && wish.permission.what.as_deref() == Some(permissions::EMAIL);
    if wishes.iter().all(cannot_be_given) {
        wishes.clear();
    }
    wishes
}

/// Joins with `look` until there is nothing left to ask: a join that must ask gives its lease back,
/// asks for as long as the player takes, and joins again with what they said. What the server wants or
/// streams by then is looked at anew.
fn joins_asking(
    mut look: impl FnMut(&SoFar, &mut Player) -> Result<Look, String>,
    mut keep: impl FnMut(Keep) -> Result<(), String>,
    player: &mut Player,
) -> Result<(Prepared, Option<Lease>), String> {
    let mut so_far = SoFar::default();
    let mut needs_start = false;
    let (mut prepared, lease) = loop {
        let question = match look(&so_far, player)? {
            Look::Done(prepared, lease) => break (prepared, lease),
            Look::Ask(question) => question,
            Look::Again => continue,
            Look::Stopped => return Err(cancelled()),
        };
        needs_start = question.needs_start;
        let asked = question.wishes.iter().map(|wish| wish.permission.clone());
        let (files, said, restart) = match (player.ask)(&question) {
            Answer::Join {
                files,
                wishes,
                restart,
            } => (files, wishes, restart),
            Answer::Cancel => return Err(cancelled()),
            Answer::Unasked if question.asks_restart => return Err(has_to_restart()),
            // Without a window only a kept yes joins.
            Answer::Unasked if question.is_about_mods() => {
                return Err(needs_its_mods());
            }
            Answer::Unasked => {
                so_far.answered.extend(asked);
                if question.files.is_some() {
                    let without = Prepared::without(
                        "Streamed assets: not downloaded, as there is no launcher window to ask you in; the game starts without them.".into(),
                    );
                    break (without, None);
                }
                continue;
            }
        };
        // Only what the window said: a restart that came up after they pressed Join is asked about.
        so_far.restart |= restart;
        if let Some(mods) = &question.mods {
            keep(Keep::Mods(mods))?;
        }
        if question.try_again.is_some() {
            keep(Keep::TryAgain)?;
        }
        let asked: BTreeSet<Permission> = asked.collect();
        for said in said.iter().filter(|said| asked.contains(&said.permission)) {
            so_far.hears(said, &mut keep);
        }
        // One without an answer is refused on this visit, and asked about again at the next join.
        so_far.answered.extend(asked);
        let Some(survey) = question.files else {
            continue;
        };
        match files.unwrap_or(FilesChoice::Without) {
            FilesChoice::Without => {
                let without = Prepared::without(
                    "Streamed assets: you chose to join without this server's; the game starts without them.".into(),
                );
                break (without, None);
            }
            FilesChoice::Once => so_far.approved = Some(survey),
            FilesChoice::Always => {
                so_far.approved = Some(survey);
                keep(Keep::Files(&survey))?;
            }
        }
    };
    prepared.this_visit = so_far.this_visit;
    // Without the server's files nothing was looked at again.
    prepared.restart |= needs_start;
    prepared.restart_agreed = so_far.restart;
    prepared.log.extend(so_far.log);
    Ok((prepared, lease))
}

impl SoFar {
    /// The player's answer to one wish.
    fn hears(&mut self, said: &Said, keep: &mut impl FnMut(Keep) -> Result<(), String>) {
        let permission = &said.permission;
        let allow = match said.choice {
            // The portal keeps a yes to a profile field, and what a server got cannot be taken back.
            Allowed::Visit if permission.kind == PROFILE => return,
            Allowed::Visit => {
                self.this_visit.insert(permission.clone());
                return;
            }
            Allowed::Allow => true,
            Allowed::Refuse => false,
        };
        if let Err(error) = keep(Keep::Wish(permission, allow)) {
            self.log.push(format!(
                "Your answer about {} was not kept: {error}",
                permission.kind
            ));
            if allow && permission.kind != PROFILE {
                self.this_visit.insert(permission.clone());
            }
        }
    }
}

/// The game has to restart, and nobody was there to agree to that.
pub(crate) fn has_to_restart() -> String {
    msg_str!("The game has to restart for this server.").into()
}

/// Nobody was there to allow the server's mods, and there is no join without them.
fn needs_its_mods() -> String {
    msg_str!(
        "This server needs its mods. Join it from ROME VI's window, which asks you about them."
    )
    .into()
}

/// The player cancelled the join at the question before it.
pub(crate) fn cancelled() -> String {
    msg_str!("The join was cancelled.").into()
}

/// Whether a join ended because the player ended it: nothing to tell them.
pub(crate) fn is_cancelled(error: &str) -> bool {
    error == cancelled()
}

/// The launcher's own join for `target`: straight, or punched through the server's router.
fn launchers_join(
    target: &Target,
) -> impl Fn(SocketAddr, &str, Option<&str>, Option<&str>) -> Result<Joined, String> {
    let stun = target.punch.map(<[String]>::to_vec);
    move |address, server_id, key, protocol| match &stun {
        Some(stun) => {
            super::punch::join_punched(address, server_id, key, protocol, stun, Purpose::Look)
        }
        None => super::join::join(address, server_id, key, protocol, Purpose::Look),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(address: &str) -> Target<'_> {
        Target {
            address,
            name: "Leaf City",
            server_id: "0193b3f2-7c1a-7d2e-9f00-1234567890ab",
            key: None,
            punch: None,
            protocol: Some("25"),
            running: None,
            restart: RestartYes::Switch,
        }
    }

    fn assets() -> Assets {
        Assets {
            choice: Choice::Always,
            cache_gb: 1,
            remembered: None,
        }
    }

    /// A player who only answers, with `ask`.
    fn asking<'a>(ask: &'a mut dyn FnMut(&Question) -> Answer) -> Player<'a> {
        Player {
            ask,
            progress: Box::leak(Box::new(|_, _| {})),
            stopped: &|| false,
        }
    }

    /// A portal that refuses connections: a port on this PC nothing listens on, asked as the
    /// launcher asks the portal for a join ticket.
    fn refusing_portal() -> String {
        let free = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        match ureq::post(&format!("http://127.0.0.1:{free}/api/v1/launcher/join"))
            .send_json(serde_json::json!({}))
        {
            Err(ureq::Error::Transport(error)) => portal_down(error),
            other => panic!("the port answered: {other:?}"),
        }
    }

    #[test]
    fn a_portal_that_cannot_be_reached_stops_the_start_before_any_game_process() {
        let started = std::cell::Cell::new(0);
        let joins = std::cell::Cell::new(0);
        let join = |_: SocketAddr, _: &str, _: Option<&str>, _: Option<&str>| {
            joins.set(joins.get() + 1);
            Err(refusing_portal())
        };
        let home = std::env::temp_dir().join("romevi-preflight-never-written");
        let result = check(
            &target("127.0.0.1:46060"),
            &join,
            &home,
            assets(),
            &mut asking(&mut |_| panic!("nothing to ask")),
        )
        .inspect(|_| started.set(started.get() + 1));
        let error = result.err().unwrap();
        assert!(error.starts_with(PORTAL_DOWN_START), "{error}");
        assert!(is_portal_down(&error));
        assert_eq!((joins.get(), started.get()), (1, 0), "nothing started");
        assert!(!home.exists());
    }

    #[test]
    fn the_start_waits_for_the_preflight_and_runs_only_after_it() {
        // An address that cannot be found: the preflight fails, `start` never runs.
        let mut started = 0;
        let error = before_start(
            &target("no-such-host.invalid:46060"),
            Path::new("unused"),
            assets(),
            &mut asking(&mut |_| panic!("nothing to ask")),
            |_, _| {
                started += 1;
                Ok(())
            },
        )
        .unwrap_err();
        assert!(error.contains("could not be found"), "{error}");
        assert_eq!(started, 0);
    }

    #[test]
    fn the_portals_words_say_that_no_server_can_be_joined() {
        let text = portal_down("connection refused");
        assert!(text.starts_with(PORTAL_DOWN_START));
        assert!(text.ends_with("(connection refused)"));
        assert!(!is_portal_down("Could not reach the ROME VI portal: x"));
    }

    /// The sizes a fake server asks about.
    const SURVEY: Survey = Survey {
        files: 412,
        missing: 1800,
        total: 2300,
    };

    fn wish(kind: &str, what: Option<&str>) -> Wish {
        Wish {
            permission: Permission::of(kind, what).unwrap(),
            reasons: Vec::new(),
            more: 0,
        }
    }

    fn said(kind: &str, what: Option<&str>, choice: Allowed) -> Said {
        Said {
            permission: Permission::of(kind, what).unwrap(),
            choice,
        }
    }

    /// What one run of the joins came to.
    struct Run {
        result: Result<Prepared, String>,
        joins: usize,
        asked: Vec<Question>,
        kept: Vec<String>,
    }

    /// Runs the joins against a server that wants the `wishes` not answered yet, and whose files (with
    /// `files`) need a yes; the player answers `answer` each time.
    fn run(files: bool, wishes: &[Wish], answer: &Answer) -> Run {
        let (mut joins, mut asked, mut kept) = (0, Vec::new(), Vec::new());
        let look = |so_far: &SoFar, _: &mut Player| {
            joins += 1;
            let wishes: Vec<Wish> = wishes
                .iter()
                .filter(|wish| !so_far.answered.contains(&wish.permission))
                .cloned()
                .collect();
            let files = (files && so_far.approved != Some(SURVEY)).then_some(SURVEY);
            if files.is_none() && wishes.is_empty() {
                return Ok(Look::Done(Prepared::default(), None));
            }
            Ok(Look::Ask(Question {
                files,
                wishes,
                email_verified: true,
                ..Question::default()
            }))
        };
        let keep = |answer: Keep| {
            kept.push(match answer {
                Keep::Wish(permission, allow) => format!("{} {allow}", permission.kind),
                Keep::Files(survey) => format!("files {}", survey.total),
                Keep::Mods(asked) => format!("mods {}", asked.set.mods.len()),
                Keep::TryAgain => "try again".to_owned(),
            });
            Ok(())
        };
        let result = joins_asking(
            look,
            keep,
            &mut asking(&mut |question| {
                asked.push(question.clone());
                answer.clone()
            }),
        );
        Run {
            result: result.map(|(prepared, _)| prepared),
            joins,
            asked,
            kept,
        }
    }

    fn join_with(files: Option<FilesChoice>, wishes: Vec<Said>) -> Answer {
        Answer::Join {
            files,
            wishes,
            restart: false,
        }
    }

    #[test]
    fn a_yes_to_the_files_asks_once_and_joins_again() {
        for (choice, kept) in [
            (FilesChoice::Once, vec![]),
            (FilesChoice::Always, vec!["files 2300".to_owned()]),
        ] {
            let run = run(true, &[], &join_with(Some(choice), Vec::new()));
            assert!(run.result.is_ok());
            assert_eq!((run.joins, run.asked.len()), (2, 1));
            assert_eq!(run.asked[0].files, Some(SURVEY));
            assert_eq!(run.kept, kept);
        }
    }

    #[test]
    fn joining_without_the_files_starts_the_game_taking_none() {
        for answer in [
            join_with(Some(FilesChoice::Without), Vec::new()),
            join_with(None, Vec::new()),
            Answer::Unasked,
        ] {
            let run = run(true, &[], &answer);
            let prepared = run.result.unwrap();
            assert!(prepared.agreed.without, "the game takes none either");
            assert_eq!((run.joins, run.asked.len()), (1, 1), "no second join");
        }
    }

    #[test]
    fn everything_is_asked_at_once_and_each_answer_goes_where_it_belongs() {
        let wishes = [
            wish("microphone", None),
            wish("screen", None),
            wish("screenshots", None),
            wish("profile", Some("email")),
        ];
        let answers = vec![
            said("microphone", None, Allowed::Visit),
            said("screen", None, Allowed::Refuse),
            said("profile", Some("email"), Allowed::Visit),
            // One the server never asked for allows nothing.
            said("late_files", None, Allowed::Allow),
        ];
        let run = run(true, &wishes, &join_with(Some(FilesChoice::Once), answers));
        assert_eq!(run.asked.len(), 1, "one window");
        assert_eq!(run.asked[0].wishes.len(), 4);
        assert_eq!(
            run.kept,
            ["screen false"],
            "a no is kept, a visit's yes is not"
        );
        let allowed = run.result.unwrap().this_visit;
        assert_eq!(allowed.len(), 1);
        assert_eq!(allowed.first().unwrap().kind, "microphone");
    }

    #[test]
    fn a_no_to_everything_joins_all_the_same() {
        let no = vec![said("microphone", None, Allowed::Refuse)];
        let run = run(false, &[wish("microphone", None)], &join_with(None, no));
        let prepared = run.result.unwrap();
        assert!(prepared.this_visit.is_empty() && !prepared.agreed.without);
        assert_eq!(run.kept, ["microphone false"]);
    }

    #[test]
    fn without_a_window_a_wish_is_refused_for_the_visit_and_not_kept() {
        let run = run(false, &[wish("screen", None)], &Answer::Unasked);
        assert!(run.result.unwrap().this_visit.is_empty());
        assert!(run.kept.is_empty());
    }

    #[test]
    fn a_yes_that_cannot_be_kept_holds_for_this_visit() {
        let mut so_far = SoFar::default();
        let mut keep = |_: Keep| Err("no room".to_owned());
        so_far.hears(&said("microphone", None, Allowed::Allow), &mut keep);
        so_far.hears(&said("screen", None, Allowed::Refuse), &mut keep);
        so_far.hears(&said("profile", Some("about"), Allowed::Allow), &mut keep);
        assert_eq!(so_far.this_visit.len(), 1);
        assert_eq!(so_far.log.len(), 3);
    }

    #[test]
    fn cancel_ends_the_join_and_keeps_nothing() {
        let run = run(true, &[wish("microphone", None)], &Answer::Cancel);
        assert!(is_cancelled(&run.result.unwrap_err()));
        assert_eq!(run.joins, 1);
        assert!(run.kept.is_empty());
    }

    #[test]
    fn stop_during_the_download_ends_the_join() {
        let result = joins_asking(
            |_, _| Ok(Look::Stopped),
            |_| Ok(()),
            &mut asking(&mut |_| panic!("nothing to ask")),
        );
        assert!(is_cancelled(&result.map(|_| ()).unwrap_err()));
    }

    #[test]
    fn a_restart_is_asked_about_once_and_told_to_whoever_starts_the_game() {
        let look = |so_far: &SoFar, _: &mut Player| {
            if so_far.restart {
                return Ok(Look::Done(Prepared::default(), None));
            }
            Ok(Look::Ask(Question {
                needs_start: true,
                asks_restart: true,
                ..Question::default()
            }))
        };
        let run = |answer: Answer| {
            let mut asked = 0;
            let mut ask = |_: &Question| {
                asked += 1;
                answer.clone()
            };
            let result = joins_asking(look, |_| Ok(()), &mut asking(&mut ask));
            (result.map(|(prepared, _)| prepared.restart), asked)
        };
        let yes = Answer::Join {
            files: None,
            wishes: Vec::new(),
            restart: true,
        };
        assert_eq!(run(yes), (Ok(true), 1));
        let (cancelled, _) = run(Answer::Cancel);
        assert!(is_cancelled(&cancelled.unwrap_err()));
        assert!(run(Answer::Unasked).0.is_err(), "nobody agreed");
    }

    #[test]
    fn a_restart_the_window_did_not_speak_of_is_asked_about_then() {
        // The game cannot join as it runs any more once the player pressed a plain Join.
        let look = |so_far: &SoFar, _: &mut Player| {
            if so_far.restart {
                return Ok(Look::Done(Prepared::default(), None));
            }
            Ok(Look::Ask(Question {
                asks_restart: true,
                ..Question::default()
            }))
        };
        let mut said = vec![false, true].into_iter();
        let mut ask = |_: &Question| Answer::Join {
            files: None,
            wishes: Vec::new(),
            restart: said.next().expect("asked twice"),
        };
        let (prepared, _) = joins_asking(look, |_| Ok(()), &mut asking(&mut ask)).unwrap();
        assert!(prepared.restart_agreed);
        assert!(!prepared.restart, "the server itself needs none");
    }

    #[test]
    fn a_restart_is_asked_about_unless_the_player_knows_of_it() {
        use RestartYes::{Given, Missing, Switch};
        for (yes, needs_start, restarts, asked) in [
            (Missing, false, false, false),
            (Missing, false, true, true),
            (Missing, true, false, true),
            (Switch, false, true, false),
            (Switch, true, false, true),
            (Given, true, true, false),
        ] {
            assert_eq!(yes.is_to_be_asked(needs_start, restarts), asked, "{yes:?}");
        }
    }

    #[test]
    fn a_servers_mods_need_one_yes_and_nobody_joins_without_it() {
        let asks = |so_far: &mut Vec<String>, answer: Answer| {
            let kept = RefCell::new(Vec::new());
            let look = |_: &SoFar, _: &mut Player| {
                if kept.borrow().is_empty() {
                    return Ok(Look::Ask(Question {
                        mods: Some(Asked {
                            set: Default::default(),
                            news: Default::default(),
                            download: 5,
                        }),
                        ..Question::default()
                    }));
                }
                Ok(Look::Done(Prepared::default(), None))
            };
            let keep = |answer: Keep| {
                if let Keep::Mods(_) = answer {
                    kept.borrow_mut().push("all".to_owned());
                }
                Ok(())
            };
            let result = joins_asking(look, keep, &mut asking(&mut |_| answer.clone()));
            so_far.extend(kept.into_inner());
            result.map(|_| ())
        };
        let mut kept = Vec::new();
        assert!(is_cancelled(&asks(&mut kept, Answer::Cancel).unwrap_err()));
        assert_eq!(asks(&mut kept, Answer::Unasked), Err(needs_its_mods()));
        assert!(kept.is_empty(), "no yes was given");
        assert_eq!(asks(&mut kept, join_with(None, Vec::new())), Ok(()));
        assert_eq!(kept, ["all"]);
    }

    #[test]
    fn a_join_with_nothing_new_asks_nothing() {
        let run = run(false, &[], &Answer::Cancel);
        assert_eq!(run.result, Ok(Prepared::default()));
        assert_eq!((run.joins, run.asked.len()), (1, 0));
    }

    #[test]
    fn only_wishes_without_an_answer_are_asked_and_profile_fields_with_the_portals_word() {
        let wishes = || {
            vec![
                wish("microphone", None),
                wish("screen", None),
                wish("profile", Some("email")),
                wish("profile", Some("about")),
            ]
        };
        let answered = |permission: &Permission| permission.kind == "microphone";
        let kinds = |wishes: Vec<Wish>| -> Vec<String> {
            let name = |wish: Wish| wish.permission.what.unwrap_or(wish.permission.kind);
            wishes.into_iter().map(name).collect()
        };
        let mine: Mine = serde_json::from_value(serde_json::json!({ "email_verified": true,
            "servers": [{ "server_id": "srv", "fields": { "about": "refused" } }] }))
        .unwrap();
        let ask = |mine| kinds(to_ask(wishes(), "srv", mine, &answered));
        assert_eq!(ask(Some(&mine)), ["screen", "email"]);
        assert_eq!(ask(None), ["screen"], "the portal could not be reached");
        // An address that is not confirmed: shown among others, never asked about alone.
        let unconfirmed = Mine::default();
        let email = || vec![wish("profile", Some("email"))];
        let nobody = |_: &Permission| false;
        assert!(to_ask(email(), "srv", Some(&unconfirmed), &nobody).is_empty());
        assert_eq!(to_ask(email(), "srv", Some(&mine), &nobody).len(), 1);
    }
}
