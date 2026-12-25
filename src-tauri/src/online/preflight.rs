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
//! ([`super::asset_download`]), and the lease is given back at once: it only proved the join
//! works. Any failure of the join is the start's error; only the asset download is tolerated.
//!
//! When the player must be asked before the files come down ([`super::asset_prompt`]), the
//! lease is given back first (it would run out while the player reads), and a "Download and
//! join" joins again: two short joins rather than one held open.
//!
//! The portal's join ticket is asked every time and never kept: while the portal cannot be
//! reached, no server can be joined ([`portal_down`]).

use std::fmt::Display;
use std::net::SocketAddr;
use std::path::Path;

use super::asset_consent::{Remembered, Survey};
use super::asset_download::{self, Over, Prepared};
use super::asset_game;
use super::asset_prompt::Answer;
use super::assets::Choice;
use super::join::Joined;

/// The server a start goes to: where it is, the id the portal knows it by, its key, the STUN
/// servers when the launcher punches through its router ([`super::punch`]), and the session
/// protocol the game client build speaks when its mark says.
pub(crate) struct Target<'a> {
    pub address: &'a str,
    pub server_id: &'a str,
    pub key: Option<&'a str>,
    pub punch: Option<&'a [String]>,
    pub protocol: Option<&'a str>,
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
    /// Asks about a server's files.
    pub ask: &'a mut dyn FnMut(&Survey) -> Answer,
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

/// The preflight, then `start` with what the game starts with; `start` runs only when the join
/// worked.
pub(crate) fn before_start<T>(
    target: &Target,
    home: &Path,
    assets: Assets,
    player: &mut Player,
    start: impl FnOnce(Prepared) -> Result<T, String>,
) -> Result<T, String> {
    let prepared = before_switch(target, home, assets, player)?;
    start(prepared)
}

/// The preflight of a switch while the game plays elsewhere ([`super::switch`]): the same
/// checks, the game told nothing until they passed. What the player said about the server's files
/// holds for what the game asks for there itself.
pub(crate) fn before_switch(
    target: &Target,
    home: &Path,
    assets: Assets,
    player: &mut Player,
) -> Result<Prepared, String> {
    let prepared = check(target, &launchers_join(target), home, assets, player)?;
    let server = super::sites::key(target.server_id, target.address);
    asset_game::begins(server, &prepared.agreed);
    Ok(prepared)
}

/// The join made and given back, the assets downloaded on its connection: what the game
/// starts with, or why no join can work.
pub(crate) fn check(
    target: &Target,
    join: Joiner,
    home: &Path,
    assets: Assets,
    player: &mut Player,
) -> Result<Prepared, String> {
    let address = super::join::resolve(target.address)?;
    let visit = |approved_now: Option<&Survey>, player: &mut Player| {
        let joined = join(address, target.server_id, target.key, target.protocol)?;
        // After the check the build's protocol and the server's are the same; an unknown build
        // asks at the server's.
        let protocol = target.protocol.unwrap_or(&joined.protocol).to_owned();
        let over = asset_download::over(&joined, &protocol, home, &assets, approved_now, player);
        // The lease is given back and the connection closed: the game makes its own join.
        drop(joined);
        Ok(over)
    };
    joins_asking(visit, player)
}

/// Joins with `visit` until the player's answer settles the server's files: a join that must
/// ask gives its lease back, asks, and on a yes joins again with it.
fn joins_asking(
    mut visit: impl FnMut(Option<&Survey>, &mut Player) -> Result<Over, String>,
    player: &mut Player,
) -> Result<Prepared, String> {
    let mut approved_now = None;
    loop {
        let survey = match visit(approved_now.as_ref(), player)? {
            Over::Done(mut prepared) => {
                prepared.agreed.approved = approved_now;
                return Ok(prepared);
            }
            Over::Ask(survey) => survey,
            Over::Stopped => return Err(cancelled()),
        };
        match (player.ask)(&survey) {
            Answer::Download => approved_now = Some(survey),
            Answer::Without => {
                return Ok(Prepared::without(
                    "Streamed assets: you chose to join without this server's; the game starts without them.".into(),
                ))
            }
            Answer::Unasked => {
                return Ok(Prepared::without(
                    "Streamed assets: not downloaded, as there is no launcher window to ask you in; the game starts without them.".into(),
                ))
            }
            Answer::Cancel => return Err(cancelled()),
        }
    }
}

/// The player cancelled the join at the question about the server's files.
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
        Some(stun) => super::punch::join_punched(address, server_id, key, protocol, stun),
        None => super::join::join(address, server_id, key, protocol),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(address: &str) -> Target<'_> {
        Target {
            address,
            server_id: "0193b3f2-7c1a-7d2e-9f00-1234567890ab",
            key: None,
            punch: None,
            protocol: Some("25"),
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
    fn asking<'a>(ask: &'a mut dyn FnMut(&Survey) -> Answer) -> Player<'a> {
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
            |_| {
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

    /// Runs the joins against a server whose files need asking until a join brings a yes for
    /// them, the player answering `answer`: the result, the joins made, the questions asked and
    /// the yes each join carried.
    fn joins(
        answer: Answer,
    ) -> (
        Result<Prepared, String>,
        usize,
        Vec<Survey>,
        Vec<Option<Survey>>,
    ) {
        let carried = std::cell::RefCell::new(Vec::new());
        let visit = |approved_now: Option<&Survey>, _: &mut Player| {
            carried.borrow_mut().push(approved_now.copied());
            Ok(match approved_now {
                Some(yes) if *yes == SURVEY => Over::Done(Prepared::default()),
                _ => Over::Ask(SURVEY),
            })
        };
        let mut asked = Vec::new();
        let result = joins_asking(
            visit,
            &mut asking(&mut |survey| {
                asked.push(*survey);
                answer
            }),
        );
        let carried = carried.into_inner();
        (result, carried.len(), asked, carried)
    }

    #[test]
    fn download_and_join_asks_once_and_joins_again_with_the_yes() {
        let (result, joined, asked, carried) = joins(Answer::Download);
        // The yes goes with the game: what the launcher could not download, it may.
        assert_eq!(result.unwrap().agreed.approved, Some(SURVEY));
        assert_eq!((joined, asked), (2, vec![SURVEY]));
        assert_eq!(carried, [None, Some(SURVEY)]);
    }

    #[test]
    fn join_without_them_starts_the_game_taking_none() {
        for answer in [Answer::Without, Answer::Unasked] {
            let (result, joined, asked, _) = joins(answer);
            let prepared = result.unwrap();
            assert_eq!(prepared.env, [("ROMEVI_ASSETS", "never".to_owned())]);
            assert_eq!(prepared.log.len(), 1);
            assert!(prepared.agreed.without, "the game does not ask again");
            assert_eq!((joined, asked.len()), (1, 1), "no second join");
        }
    }

    #[test]
    fn cancel_ends_the_join_and_starts_nothing() {
        let (result, joined, _, _) = joins(Answer::Cancel);
        assert!(is_cancelled(&result.unwrap_err()));
        assert_eq!(joined, 1);
    }

    #[test]
    fn stop_during_the_download_ends_the_join() {
        let result = joins_asking(
            |_, _| Ok(Over::Stopped),
            &mut asking(&mut |_| panic!("nothing to ask")),
        );
        assert!(is_cancelled(&result.unwrap_err()));
    }

    #[test]
    fn a_join_that_needs_no_answer_asks_nothing() {
        let mut joined = 0;
        let result = joins_asking(
            |_, _| {
                joined += 1;
                Ok(Over::Done(Prepared::default()))
            },
            &mut asking(&mut |_| panic!("nothing to ask")),
        );
        assert_eq!((result, joined), (Ok(Prepared::default()), 1));
    }
}
