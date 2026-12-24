// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! How the game is connected to its server, as Home, the server list and Discord show it: never
//! "playing" from what was true before.
//!
//! The game says so itself about once a second ([`super::switch::GameSays`]), from a thread of its
//! own. Two more things tell it here: the server's lease, which ends when the server does, and the
//! game's silence.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::switch::GameSays;

/// A game that says nothing for this long, ten of its words, is not known to be connected.
const SILENT_AFTER: Duration = Duration::from_secs(10);

/// How the game is connected, as it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum State {
    /// On its way to the server.
    Connecting,
    Connected,
    Lost,
}

/// How the game is connected to its server now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Connection {
    pub state: State,
    /// While it is lost: the seconds the game still tries to get back, when it says.
    pub seconds_left: Option<u64>,
}

impl Connection {
    fn only(state: State) -> Self {
        Self {
            state,
            seconds_left: None,
        }
    }
}

/// How the game is connected at `now`, by what it `said` last and when, whether it `joined` a server
/// through this launcher, and whether the server ended the lease. A game from before it said so
/// goes by the join and the lease alone.
pub(super) fn of(
    said: Option<(&GameSays, Instant)>,
    joined: bool,
    lease_lost: bool,
    now: Instant,
) -> Connection {
    let by_the_join = || {
        Connection::only(if joined {
            State::Connected
        } else {
            State::Connecting
        })
    };
    let connection = match said {
        None => by_the_join(),
        Some((_, at)) if now.saturating_duration_since(at) >= SILENT_AFTER => {
            return Connection::only(State::Lost);
        }
        Some((says, at)) => match says.connection {
            None => by_the_join(),
            Some(state) => {
                let since = now.saturating_duration_since(at).as_secs();
                Connection {
                    state,
                    seconds_left: says.seconds_left.map(|left| left.saturating_sub(since)),
                }
            }
        },
    };
    if lease_lost && connection.state == State::Connected {
        return Connection::only(State::Lost);
    }
    connection
}

/// What was told last; none without a server.
static TOLD: Mutex<Option<Connection>> = Mutex::new(None);

/// How the game is connected now: whoever shows it hears of a change.
pub(super) fn tell(now: Option<Connection>) {
    {
        let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
        if *told == now {
            return;
        }
        *told = now;
    }
    super::attached::changed();
}

/// Whether the game's connection to its server is lost, as last told.
pub(crate) fn is_lost() -> bool {
    let told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    told.is_some_and(|told| told.state == State::Lost)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(connection: Option<State>, seconds_left: Option<u64>) -> GameSays {
        GameSays {
            connection,
            seconds_left,
            ..GameSays::default()
        }
    }

    #[test]
    fn the_games_own_word_counts_and_its_seconds_go_on() {
        let start = Instant::now();
        let connected = says(Some(State::Connected), None);
        let now = |says: &GameSays, after| {
            let now = start + Duration::from_secs(after);
            of(Some((says, start)), true, false, now)
        };
        assert_eq!(now(&connected, 1), Connection::only(State::Connected));
        let lost = says(Some(State::Lost), Some(42));
        assert_eq!(
            now(&lost, 2),
            Connection {
                state: State::Lost,
                seconds_left: Some(40)
            }
        );
        let joining = says(Some(State::Connecting), None);
        assert_eq!(now(&joining, 0), Connection::only(State::Connecting));
    }

    #[test]
    fn an_old_word_a_silent_game_and_an_ended_lease_are_not_playing() {
        let start = Instant::now();
        let connected = says(Some(State::Connected), None);
        let lost = Connection::only(State::Lost);
        // The game hangs or is gone: its last word is old.
        let later = start + SILENT_AFTER;
        assert_eq!(of(Some((&connected, start)), true, false, later), lost);
        // The server ended the lease: it closed, or removed the player.
        assert_eq!(of(Some((&connected, start)), true, true, start), lost);
    }

    #[test]
    fn a_game_from_before_goes_by_its_join_and_its_lease() {
        let now = Instant::now();
        let older = says(None, None);
        for said in [None, Some((&older, now))] {
            let state = |joined, lease_lost| of(said, joined, lease_lost, now).state;
            assert_eq!(state(false, false), State::Connecting);
            assert_eq!(state(true, false), State::Connected);
            assert_eq!(state(true, true), State::Lost);
        }
    }
}
