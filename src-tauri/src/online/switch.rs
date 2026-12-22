// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Switching servers while the game runs, the launcher's side of the game's pipe.
//!
//! The game asks `switch` about once a second (online runs only), telling what it can do now:
//! switch in place (`in_place`, or `why` not), whether the player is in a server's world
//! (`in_world`), and its build's protocol. The launcher answers `{"switch": null}`, or once the
//! server the player chose to switch to and how (`way`: `in-place`, the game cleans up and joins
//! it itself; `restart`, the launcher closes the game and starts it into the new server, the game
//! only covers the screen until then). The game then tells how far the switch got with
//! `switch-state` (`covered`, `left`, `cleared`, `joining`, `done`, `failed` with a reason),
//! answered `{}`.
//!
//! Queuing a switch replaces the link's target at once: from then on a `join` for the old
//! address is refused (a late reconnect) and one for the new address is served.
//! Requests that name no server (telemetry tokens, the answers about sites) stay the old server's
//! until the game says it `left` ([`Switching::left_for`]) or has joined the new one.
//!
//! An older launcher refuses both requests and the game stops asking; an older game never asks,
//! so the launcher has no word of it and switches by restart.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// The most characters of a server's name sent with a switch (the pipe's answers are small).
const NAME_MAX_CHARS: usize = 64;

/// Where a game link joins: the server (`host:port`), its portal id (empty for one on this PC),
/// the key the portal lists for it (and after a join the key that join found), and the STUN
/// servers when the game punches through its router ([`super::punch`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Target {
    pub server: String,
    pub server_id: String,
    pub key: Option<String>,
    pub punch: Option<Vec<String>>,
}

/// A server to switch to: where the game joins, its world (32 hex) and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SwitchTo {
    pub target: Target,
    pub world: String,
    pub name: String,
}

/// How a switch is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Way {
    InPlace,
    Restart,
}

/// How far a switch got, as the game tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Stage {
    Covered,
    Left,
    Cleared,
    Joining,
    Done,
    Failed,
}

/// What the game said on its last `switch` poll.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct GameSays {
    /// The build's session protocol.
    #[serde(default)]
    pub protocol: Option<String>,
    /// Whether it can switch in place now, and why not.
    #[serde(default)]
    pub in_place: bool,
    #[serde(default)]
    pub why: Option<String>,
    /// Whether the player is in a server's world.
    #[serde(default)]
    pub in_world: bool,
}

/// A switch queued for the game, and how far it got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pending {
    pub id: u64,
    pub to: SwitchTo,
    pub way: Way,
    /// The game was told (its poll was answered with it).
    pub told: bool,
    pub stage: Option<Stage>,
    pub reason: Option<String>,
}

/// The switch state of one game link.
#[derive(Debug, Default)]
pub(crate) struct Switching {
    pub pending: Option<Pending>,
    /// What the game said last; none from a game that never asked (an older one).
    pub game: Option<GameSays>,
    next_id: u64,
}

impl Switching {
    /// Queues a switch to `to`, replacing one not yet told: its number.
    pub(crate) fn queue(&mut self, to: SwitchTo, way: Way) -> u64 {
        self.next_id += 1;
        self.pending = Some(Pending {
            id: self.next_id,
            to,
            way,
            told: false,
            stage: None,
            reason: None,
        });
        self.next_id
    }

    /// The answer to the game's `switch` poll, which says what it can do now: the queued
    /// switch the first time it is asked, else none. `telemetry` and `voice` are the player's
    /// choices now, for the new server.
    pub(crate) fn polled(&mut self, says: GameSays, telemetry: bool, voice: bool) -> Value {
        self.game = Some(says);
        let Some(pending) = self.pending.as_mut().filter(|pending| !pending.told) else {
            return json!({ "switch": null });
        };
        pending.told = true;
        let name: String = pending.to.name.chars().take(NAME_MAX_CHARS).collect();
        json!({ "switch": {
            "id": pending.id,
            "address": pending.to.target.server,
            "world": pending.to.world,
            "name": name,
            "telemetry": telemetry,
            "proximity_voice": voice,
            "way": pending.way,
        } })
    }

    /// The game told how far switch `id` got; another number than the queued one is refused.
    pub(crate) fn told(
        &mut self,
        id: u64,
        stage: &str,
        reason: Option<String>,
    ) -> Result<Value, String> {
        let stage: Stage = serde_json::from_value(Value::String(stage.to_owned()))
            .map_err(|_| msg_str!("The launcher did not understand the game.").to_string())?;
        let Some(pending) = self.pending.as_mut().filter(|pending| pending.id == id) else {
            return Err(msg_str!("The launcher has no such switch.").into());
        };
        pending.stage = Some(stage);
        pending.reason = reason;
        Ok(json!({}))
    }

    /// The new server, once the game told it left the old one for it. The game tells `left` when
    /// the old server is behind it, and asks nothing of the new one before `cleared`.
    pub(crate) fn left_for(&self) -> Option<&Target> {
        let pending = self.pending.as_ref()?;
        let left = matches!(
            pending.stage?,
            Stage::Left | Stage::Cleared | Stage::Joining | Stage::Done
        );
        left.then_some(&pending.to.target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(name: &str) -> SwitchTo {
        SwitchTo {
            target: Target {
                server: "203.0.113.4:46060".into(),
                server_id: "0193b3f2-7c1a-7d2e-9f00-1234567890ab".into(),
                key: None,
                punch: None,
            },
            world: "ab".repeat(16),
            name: name.into(),
        }
    }

    fn says(in_place: bool) -> GameSays {
        GameSays {
            protocol: Some("25".into()),
            in_place,
            why: (!in_place).then(|| "streamed".into()),
            in_world: true,
        }
    }

    #[test]
    fn the_game_hears_a_switch_once_and_tells_how_far_it_got() {
        let mut switching = Switching::default();
        assert_eq!(
            switching.polled(says(true), true, true),
            json!({ "switch": null })
        );
        assert_eq!(switching.game, Some(says(true)));
        let id = switching.queue(to("B"), Way::InPlace);
        let answer = switching.polled(says(true), false, true);
        assert_eq!(
            answer,
            json!({ "switch": { "id": id, "address": "203.0.113.4:46060", "world": "ab".repeat(16),
                "name": "B", "telemetry": false, "proximity_voice": true, "way": "in-place" } })
        );
        // Told once only.
        assert_eq!(
            switching.polled(says(true), true, true),
            json!({ "switch": null })
        );
        assert_eq!(switching.told(id, "covered", None), Ok(json!({})));
        assert_eq!(
            switching.pending.as_ref().unwrap().stage,
            Some(Stage::Covered)
        );
        switching.told(id, "failed", Some("full".into())).unwrap();
        let pending = switching.pending.as_ref().unwrap();
        assert_eq!(
            (pending.stage, pending.reason.as_deref()),
            (Some(Stage::Failed), Some("full"))
        );
        assert!(
            switching.told(id + 1, "done", None).is_err(),
            "another switch"
        );
        assert!(
            switching.told(id, "somewhere", None).is_err(),
            "no such stage"
        );
    }

    #[test]
    fn a_restart_is_told_with_its_way_and_a_long_name_is_cut() {
        let mut switching = Switching::default();
        let id = switching.queue(to(&"N".repeat(NAME_MAX_CHARS * 2)), Way::Restart);
        let answer = switching.polled(GameSays::default(), true, false);
        assert_eq!(answer["switch"]["id"], id);
        assert_eq!(answer["switch"]["way"], "restart");
        assert_eq!(
            answer["switch"]["name"].as_str().unwrap().len(),
            NAME_MAX_CHARS
        );
        // A newer switch replaces it and is told again.
        let next = switching.queue(to("C"), Way::InPlace);
        assert_ne!(next, id);
        assert_eq!(
            switching.polled(GameSays::default(), true, true)["switch"]["id"],
            next
        );
    }
}
