// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Switching servers while the game runs, the launcher's side of the game's pipe.
//!
//! The game asks `switch` about once a second, telling what it can do now:
//! switch in place (`in_place`, or `why` not), whether the player is in a server's world
//! (`in_world`), how it is connected to its server ([`super::connection`]), and its build's
//! protocol. The launcher answers `{"switch": null}`, or once the
//! server the player chose to switch to and how (`way`: `in-place`, the game cleans up and joins
//! it itself; `restart`, the launcher closes the game and starts it into the new server, the game
//! only covers the screen until then). The game then tells how far the switch got with
//! `switch-state` (`covered`, `left`, `cleared`, `joining`, `done`, `failed` or `refused` with a reason),
//! answered `{}`.
//!
//! Queuing a switch replaces the link's target at once: from then on a `join` for the old
//! address is refused (a late reconnect) and one for the new address is served.
//! Requests that name no server (telemetry tokens, the answers about sites) stay the old server's
//! until the game says it `left` ([`Switching::left_for`]) or has joined the new one.
//!
//! **Leaving** to single player goes the same way: `{"switch": null, "leave": {"id", "way"}}`, told once.
//! `in-place`, when the game said it can (`leave_in_place`): the camera rises, the game covers the
//! screen, puts back everything of the server's and loads the player's last save, and says so with
//! the same stages, `loading` for the save and `done` once the player plays. `restart`: it only
//! covers the screen, and the launcher starts it into single player anew, with the player's own mods.
//! A game another launcher started that lost its server for good, or was removed, asks for the same
//! itself, with the reason for the player (`server-lost`, [`super::attached::lost_server`]).
//! From `left` on the link is of no server: a `join` is refused until the player chooses one.
//!
//! **Joining from single player** in the running game goes as a switch in place, and tells the same stages.
//! `refused` ends it with a reason for the player: the story was not touched and goes on, and a restart
//! would not help (the server's own no, a scene that played).
//!
//! An older launcher refuses both requests and the game stops asking; an older game never asks,
//! so the launcher has no word of it and switches by restart.

use std::time::Instant;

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
    /// Leaving to single player: the player's last save loads.
    Loading,
    Done,
    Failed,
    /// Joining from single player: the player is back in their story, which was not touched.
    Refused,
}

impl Stage {
    /// The old server is behind the game.
    pub(crate) fn is_past_the_server(self) -> bool {
        match self {
            Stage::Covered | Stage::Failed | Stage::Refused => false,
            Stage::Left | Stage::Cleared | Stage::Joining | Stage::Loading | Stage::Done => true,
        }
    }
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
    /// Whether it was started into single player: what a server has for a starting game alone needs a
    /// restart then.
    #[serde(default)]
    pub started_alone: bool,
    /// Whether it can go back to single player in place now, and why not: `mods` when the player's
    /// own were held back for this run.
    #[serde(default)]
    pub leave_in_place: bool,
    #[serde(default)]
    pub leave_why: Option<String>,
    /// How it is connected to its server now; none from an older game, and in single player.
    #[serde(default)]
    pub connection: Option<super::connection::State>,
    /// While the connection is lost: the seconds it still tries to get back.
    #[serde(default)]
    pub seconds_left: Option<u64>,
}

/// A switch queued for the game, or its leaving, and how far it got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pending {
    pub id: u64,
    /// Where it goes; none: back to single player.
    pub to: Option<SwitchTo>,
    pub way: Way,
    /// The game was told (its poll was answered with it).
    pub told: bool,
    pub stage: Option<Stage>,
    pub reason: Option<String>,
    /// The game told [`Stage::Joining`]: what it was in before, the player's story too, is over.
    pub let_in: bool,
}

/// The switch state of one game link.
#[derive(Debug, Default)]
pub(crate) struct Switching {
    pub pending: Option<Pending>,
    /// What the game said last; none from a game that never asked (an older one).
    pub game: Option<GameSays>,
    /// When it said so.
    pub heard: Option<Instant>,
    next_id: u64,
}

impl Switching {
    /// Queues a switch to `to`, replacing one not yet told: its number.
    pub(crate) fn queue(&mut self, to: SwitchTo, way: Way) -> u64 {
        self.put(Some(to), way)
    }

    /// Queues going back to single player: its number.
    pub(crate) fn queue_leave(&mut self, way: Way) -> u64 {
        self.put(None, way)
    }

    fn put(&mut self, to: Option<SwitchTo>, way: Way) -> u64 {
        self.next_id += 1;
        self.pending = Some(Pending {
            id: self.next_id,
            to,
            way,
            told: false,
            stage: None,
            reason: None,
            let_in: false,
        });
        self.next_id
    }

    /// What the game said last of joining as it runs: whether it can, and why not.
    pub(crate) fn can_join(&self) -> Option<(bool, Option<String>)> {
        let says = self.game.as_ref()?;
        Some((says.in_place, says.why.clone()))
    }

    /// The answer to the game's `switch` poll, which says what it can do now: the queued
    /// switch the first time it is asked, else none. `telemetry` and `voice` are the player's
    /// choices now, for the new server.
    pub(crate) fn polled(&mut self, says: GameSays, telemetry: bool, voice: bool) -> Value {
        self.game = Some(says);
        self.heard = Some(Instant::now());
        let Some(pending) = self.pending.as_mut().filter(|pending| !pending.told) else {
            return json!({ "switch": null });
        };
        pending.told = true;
        let Some(to) = &pending.to else {
            return json!({ "switch": null, "leave": { "id": pending.id, "way": pending.way } });
        };
        let name: String = to.name.chars().take(NAME_MAX_CHARS).collect();
        json!({ "switch": {
            "id": pending.id,
            "address": to.target.server,
            "world": to.world,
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
        pending.let_in |= stage == Stage::Joining;
        pending.reason = reason;
        Ok(json!({}))
    }

    /// The new server, once the game told it left the old one for it; the empty one of single
    /// player. The game tells `left` when the old server is behind it, and asks nothing of the new
    /// one before `cleared`.
    pub(crate) fn left_for(&self) -> Option<Target> {
        let pending = self.pending.as_ref()?;
        let to = pending.to.as_ref();
        (pending.stage?.is_past_the_server())
            .then(|| to.map_or_else(Target::default, |to| to.target.clone()))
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
            ..GameSays::default()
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
        assert!(!pending.let_in, "the story was not touched");
        switching.told(id, "joining", None).unwrap();
        switching.told(id, "failed", None).unwrap();
        assert!(switching.pending.as_ref().unwrap().let_in);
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
    fn leaving_is_told_once_and_puts_the_link_on_no_server() {
        let mut switching = Switching::default();
        let id = switching.queue_leave(Way::InPlace);
        assert_eq!(
            switching.polled(says(true), true, true),
            json!({ "switch": null, "leave": { "id": id, "way": "in-place" } })
        );
        assert_eq!(
            switching.polled(says(true), true, true),
            json!({ "switch": null })
        );
        switching.told(id, "covered", None).unwrap();
        assert_eq!(switching.left_for(), None, "still the server's");
        for stage in ["left", "cleared", "loading", "done"] {
            switching.told(id, stage, None).unwrap();
            assert_eq!(switching.left_for(), Some(Target::default()), "{stage}");
        }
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

    #[test]
    fn a_game_in_its_story_says_what_it_can_and_a_refused_join_leaves_it_there() {
        let says: GameSays = serde_json::from_value(json!({ "op": "switch", "protocol": "42",
            "in_place": false, "why": "mission", "in_world": false, "started_alone": true }))
        .unwrap();
        assert!(says.started_alone && !says.in_place);
        assert_eq!(says.why.as_deref(), Some("mission"));
        let silent: GameSays = serde_json::from_value(json!({ "op": "switch" })).unwrap();
        assert!(!silent.started_alone && !silent.in_place);

        let mut switching = Switching::default();
        let id = switching.queue(to("B"), Way::InPlace);
        let full = Some("The server is full.".to_owned());
        switching.told(id, "refused", full.clone()).unwrap();
        let pending = switching.pending.as_ref().unwrap();
        assert_eq!(
            (pending.stage, &pending.reason),
            (Some(Stage::Refused), &full)
        );
        assert_eq!(switching.left_for(), None, "never on that server");
    }
}
