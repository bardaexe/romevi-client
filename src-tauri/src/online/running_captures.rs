// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The recordings of the player that run now, for Settings › General › Privacy, in the window and in Home:
//! nothing in the game shows one, so this list is where the player sees and ends it, however they
//! allowed it ("Only this time" too).
//!
//! The game tells every one that runs, at once and twice a second (`capture-running`), and records only
//! what is listed here; the answer says which are ([`told`]) and which the player ended ([`end`]). What
//! the game does not tell of any more goes: at once when it says so, after [`GONE_AFTER`] when the game
//! is gone. Nothing is kept on disk.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A game that told nothing for this long is gone, and its recordings with it.
const GONE_AFTER: Duration = Duration::from_secs(4);
/// How often the list is looked over while it holds one.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// The most recordings one game has at once; more than the game ever makes.
const MOST: usize = 8;

/// One recording, as the game tells of it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct Told {
    pub(crate) id: u64,
    pub(crate) kind: String,
    /// How long it has run.
    pub(crate) seconds: u64,
}

/// One recording that runs, for the window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct RunningCapture {
    /// With `id`, what [`end`] takes.
    pub(crate) server: String,
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) kind: String,
    /// When it started, in Unix seconds.
    pub(crate) since: u64,
}

struct Entry {
    view: RunningCapture,
    ended: bool,
    told: Instant,
}

#[derive(Default)]
struct List {
    entries: Vec<Entry>,
    /// A thread looks the list over.
    watched: bool,
}

static LIST: Mutex<List> = Mutex::new(List {
    entries: Vec::new(),
    watched: false,
});

fn list() -> std::sync::MutexGuard<'static, List> {
    LIST.lock().unwrap_or_else(|e| e.into_inner())
}

impl List {
    /// The game on server `key`, named `name`, records `running` at `now` (`unix` seconds), and nothing
    /// else: the answer for it, and whether the list changed.
    fn told(
        &mut self,
        (key, name): (&str, &str),
        running: &[Told],
        (now, unix): (Instant, u64),
    ) -> (Value, bool) {
        let running = &running[..running.len().min(MOST)];
        let before = self.entries.len();
        self.entries.retain(|entry| {
            entry.view.server != key || running.iter().any(|told| told.id == entry.view.id)
        });
        let mut changed = self.entries.len() != before;
        for told in running {
            let known = self
                .entries
                .iter_mut()
                .find(|entry| entry.view.server == key && entry.view.id == told.id);
            if let Some(entry) = known {
                entry.told = now;
                continue;
            }
            let Some(kind) = super::captures::kind_of(&told.kind) else {
                continue;
            };
            changed = true;
            self.entries.push(Entry {
                view: RunningCapture {
                    server: key.to_owned(),
                    id: told.id,
                    name: name.to_owned(),
                    kind: kind.to_owned(),
                    since: unix.saturating_sub(told.seconds),
                },
                ended: false,
                told: now,
            });
        }
        let ids = |ended: bool| -> Vec<u64> {
            self.entries
                .iter()
                .filter(|entry| entry.view.server == key && (!ended || entry.ended))
                .map(|entry| entry.view.id)
                .collect()
        };
        (json!({ "listed": ids(false), "end": ids(true) }), changed)
    }

    /// What a gone game left goes at `now`: whether anything did.
    fn look(&mut self, now: Instant) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|entry| now.saturating_duration_since(entry.told) < GONE_AFTER);
        self.entries.len() != before
    }
}

/// The game on server `key` says which recordings of the player run; the answer says which are listed
/// and which the player ended.
pub(crate) fn told(key: &str, running: &[Told]) -> Value {
    let name = super::sites::name_of(key).unwrap_or_else(|| key.to_owned());
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let mut list = list();
    let (answer, changed) = list.told((key, &name), running, (Instant::now(), unix));
    if !list.entries.is_empty() && !list.watched {
        list.watched = std::thread::Builder::new()
            .name("running-captures".into())
            .spawn(watch)
            .is_ok();
    }
    drop(list);
    if changed {
        super::to_front::tell_window();
    }
    answer
}

/// Looks the list over until it is empty.
fn watch() {
    loop {
        std::thread::sleep(LOOK_EVERY);
        let mut list = list();
        let gone = list.look(Instant::now());
        let empty = list.entries.is_empty();
        list.watched = !empty;
        drop(list);
        if gone {
            super::to_front::tell_window();
        }
        if empty {
            return;
        }
    }
}

/// The player ends recording `id` of server `key`: the game hears it the next time it tells, within
/// half a second.
pub(crate) fn end(key: &str, id: u64) {
    for entry in &mut list().entries {
        entry.ended |= entry.view.server == key && entry.view.id == id;
    }
}

/// Every recording that runs, the oldest first.
pub(crate) fn running() -> Vec<RunningCapture> {
    list()
        .entries
        .iter()
        .map(|entry| entry.view.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAF: (&str, &str) = ("srv", "Leaf City");

    fn microphone(id: u64, seconds: u64) -> Told {
        Told {
            id,
            kind: "microphone".into(),
            seconds,
        }
    }

    #[test]
    fn a_recording_is_listed_while_it_is_told_and_goes_at_once_when_it_ends() {
        let mut list = List::default();
        let now = Instant::now();
        let (answer, changed) = list.told(LEAF, &[microphone(4, 2)], (now, 1000));
        assert_eq!(answer, json!({ "listed": [4], "end": [] }));
        assert!(changed);
        let view = &list.entries[0].view;
        assert_eq!((view.name.as_str(), view.since), ("Leaf City", 998));
        let (_, changed) = list.told(LEAF, &[microphone(4, 9)], (now, 1007));
        assert!(!changed, "the same one");
        assert_eq!(list.entries[0].view.since, 998);
        // Another server's game says nothing about this one.
        list.told(("other", "Other"), &[], (now, 1007));
        assert_eq!(list.entries.len(), 1);
        let (answer, changed) = list.told(LEAF, &[], (now, 1008));
        assert_eq!(answer, json!({ "listed": [], "end": [] }));
        assert!(changed && list.entries.is_empty());
    }

    #[test]
    fn a_gone_game_leaves_nothing_and_an_unknown_kind_is_not_listed() {
        let mut list = List::default();
        let now = Instant::now();
        let camera = Told {
            kind: "camera".into(),
            ..microphone(1, 0)
        };
        let (answer, _) = list.told(LEAF, &[camera], (now, 0));
        assert_eq!(
            answer["listed"],
            json!([]),
            "so the game does not record it"
        );
        list.told(LEAF, &[microphone(2, 0)], (now, 0));
        assert!(!list.look(now + GONE_AFTER / 2));
        assert!(list.look(now + GONE_AFTER));
        assert!(list.entries.is_empty());
    }

    #[test]
    fn an_end_pressed_here_reaches_the_game_and_the_line_stays_until_it_ended() {
        told("ends-here", &[microphone(7, 0)]);
        end("ends-here", 7);
        end("elsewhere", 7);
        let answer = told("ends-here", &[microphone(7, 1)]);
        assert_eq!(answer, json!({ "listed": [7], "end": [7] }));
        assert!(running().iter().any(|one| one.server == "ends-here"));
        told("ends-here", &[]);
        assert!(running().iter().all(|one| one.server != "ends-here"));
    }
}
