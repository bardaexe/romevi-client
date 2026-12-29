// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the launcher tells a server as it closes a lease: why its game is gone, in the `close`
//! request of the lease's line (`why`, and the process's exit `code`). The server frees the
//! player's seat at once and says what happened.
//!
//! The game's private pipe breaks as its process dies, before anyone knows how it died. So the
//! leases of a game whose pipe broke wait a moment for the process's end ([`Ended`]).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// How long the leases of a game whose pipe broke wait for how its process ended. Shorter than the
/// 5 seconds after which the server takes the game's connection for lost.
pub(super) const ENDED_WITHIN: Duration = Duration::from_secs(3);

/// The exit code of a program that was asked to close through its console or by Windows' own end of
/// the session (`STATUS_CONTROL_C_EXIT`): no crash.
const CLOSED_FROM_OUTSIDE: u32 = 0xC000_013A;
/// The exit code of a game that closed because it is not on its server, which it said itself before
/// (romevi-client `platform/fatal.rs`, `OFFLINE_EXIT_CODE`).
const NOT_ON_THE_SERVER: i64 = 69;

/// Why a lease is closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// The lease of a start: the game runs, and joins with one of its own.
    Joins,
    /// The player quit the game, closed its window or stopped it in the launcher.
    Quit,
    /// The game goes on to another server.
    Switch,
    SinglePlayer,
    /// The game's process ended with this exit code by itself, or by something outside.
    Crash(i64),
}

impl Why {
    /// How a process that ended with `code` ended, for the player's server; none when that is not
    /// for the launcher to say. `stopped`: the player stopped it in the launcher.
    pub(super) fn of_exit(code: Option<i64>, stopped: bool) -> Option<Self> {
        match code {
            _ if stopped => Some(Self::Quit),
            Some(0) => Some(Self::Quit),
            Some(code) if code as u32 == CLOSED_FROM_OUTSIDE => Some(Self::Quit),
            Some(NOT_ON_THE_SERVER) | None => None,
            Some(code) => Some(Self::Crash(code)),
        }
    }
}

/// The `close` request of a lease that ends for `why`.
pub(super) fn closing(why: Option<Why>) -> Value {
    let word = match why {
        None => return json!({ "op": "close" }),
        Some(Why::Crash(code)) => {
            return json!({ "op": "close", "why": "crash", "code": code });
        }
        Some(Why::Joins) => "joins",
        Some(Why::Quit) => "quit",
        Some(Why::Switch) => "switch",
        Some(Why::SinglePlayer) => "single-player",
    };
    json!({ "op": "close", "why": word })
}

/// How the game's process ended, once it did.
#[derive(Default)]
pub(super) struct Ended {
    /// None while nobody said; then the reason, when there is one to tell.
    said: Mutex<Option<Option<Why>>>,
    heard: Condvar,
    /// Somebody waits for the process's end and will say how it was.
    expected: AtomicBool,
}

impl Ended {
    pub(super) fn say(&self, why: Option<Why>) {
        *self.said.lock().unwrap_or_else(PoisonError::into_inner) = Some(why);
        self.heard.notify_all();
    }

    /// A game joined: how another process ended before is not about it.
    pub(super) fn forget(&self) {
        *self.said.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// From now on somebody waits for the process's end, and says it here.
    pub(super) fn expect(&self) {
        self.expected.store(true, Ordering::Release);
    }

    /// Why the game is gone, for a link that is let go of. Windows tells that a process ended a moment
    /// before a wait for it returns, so one that is waited for has at most `limit` to be said.
    pub(super) fn at_the_end(&self, limit: Duration) -> Option<Why> {
        let expected = self.expected.load(Ordering::Acquire);
        self.wait(if expected { limit } else { Duration::ZERO })
    }

    /// Why the game is gone, waiting for it at most `limit`.
    pub(super) fn wait(&self, limit: Duration) -> Option<Why> {
        let until = Instant::now() + limit;
        let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        while said.is_none() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            let woken = self.heard.wait_timeout(said, left);
            said = woken.unwrap_or_else(PoisonError::into_inner).0;
        }
        said.flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_that_ended_is_a_quit_a_crash_or_not_ours_to_say() {
        let exit = |code| Why::of_exit(Some(code), false);
        assert_eq!(exit(0), Some(Why::Quit));
        assert_eq!(exit(-1_073_741_510), Some(Why::Quit), "closed by Windows");
        assert_eq!(exit(0xC000_013A), Some(Why::Quit), "the same, unsigned");
        assert_eq!(exit(-1_073_741_819), Some(Why::Crash(-1_073_741_819)));
        assert_eq!(exit(1), Some(Why::Crash(1)), "ended in the Task Manager");
        assert_eq!(exit(NOT_ON_THE_SERVER), None);
        assert_eq!(Why::of_exit(None, false), None);
        assert_eq!(Why::of_exit(Some(1), true), Some(Why::Quit), "Stop");
    }

    #[test]
    fn the_close_request_says_why_and_an_unknown_end_says_nothing() {
        assert_eq!(closing(None), json!({ "op": "close" }));
        assert_eq!(
            closing(Some(Why::Crash(3))),
            json!({ "op": "close", "why": "crash", "code": 3 })
        );
        let words = [
            (Why::Joins, "joins"),
            (Why::Quit, "quit"),
            (Why::Switch, "switch"),
            (Why::SinglePlayer, "single-player"),
        ];
        for (why, word) in words {
            assert_eq!(closing(Some(why)), json!({ "op": "close", "why": word }));
        }
    }

    #[test]
    fn a_link_let_go_of_waits_only_for_an_end_that_somebody_will_say() {
        let ended = std::sync::Arc::new(Ended::default());
        let began = Instant::now();
        assert_eq!(ended.at_the_end(Duration::from_secs(30)), None);
        assert!(began.elapsed() < Duration::from_secs(10), "nobody will say");
        ended.expect();
        let teller = {
            let ended = ended.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                ended.say(Some(Why::SinglePlayer));
            })
        };
        let why = ended.at_the_end(Duration::from_secs(30));
        assert_eq!(why, Some(Why::SinglePlayer), "said a moment later");
        teller.join().unwrap();
    }

    #[test]
    fn the_end_is_waited_for_and_forgotten_by_the_next_join() {
        let ended = std::sync::Arc::new(Ended::default());
        assert_eq!(ended.wait(Duration::ZERO), None, "nobody said");
        let teller = {
            let ended = ended.clone();
            std::thread::spawn(move || ended.say(Some(Why::Quit)))
        };
        /// Far longer than any test machine takes to say it.
        const LONG: Duration = Duration::from_secs(60);
        assert_eq!(ended.wait(LONG), Some(Why::Quit));
        teller.join().unwrap();
        assert_eq!(ended.wait(Duration::ZERO), Some(Why::Quit));
        ended.forget();
        assert_eq!(ended.wait(Duration::ZERO), None);
        // An end with nothing to tell is an answer too: nobody waits on.
        ended.say(None);
        assert_eq!(ended.wait(LONG), None);
    }
}
