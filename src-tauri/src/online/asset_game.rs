// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A server's files once the game is there. Before the first byte of a list whose files it lacks, the game
//! asks on its pipe whether it may take them (`assets-consent`, with the sizes), answered
//! `{decision: "allow" | "refuse", name}`. The player is never asked here, only before the join
//! ([`super::permissions`]):
//!
//! - what the launcher could not download of the files of the join, the game may;
//! - files that came later only when the player allows this server that (`late_files`), and at most
//!   [`LATE_FILES_PER_VISIT`] on one visit. The others wait for the next join, which asks with their size.
//!
//! The player's setting for every server (Settings › Storage: always, or never) goes before both.

use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Mutex;

use super::asset_consent::{self, Decision};
use super::asset_download::Agreed;
use super::assets::{Choice, MIB};
use super::permissions::{self, Permission, LATE_FILES};

/// The most bytes of files that may come while the player plays, on one visit.
pub(crate) const LATE_FILES_PER_VISIT: u64 = 512 * MIB;

/// The player's choice for servers' files, from the saved settings at start and at each change.
static CHOICE: Mutex<Choice> = Mutex::new(Choice::Ask);

/// The player's choice for servers' files (Settings › Storage), for the games' asks.
pub(crate) fn set_choice(choice: Choice) {
    *CHOICE.lock().unwrap_or_else(|e| e.into_inner()) = choice;
}

fn choice() -> Choice {
    *CHOICE.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the game asks: the bytes of every file the server streams now, the bytes it lacks, and the bytes
/// it loaded already since it came to the server.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub(crate) struct Question {
    pub total: u64,
    pub missing: u64,
    #[serde(default)]
    pub loaded: u64,
}

/// One visit to a server, from the join on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Visit {
    /// What the launcher left of the files of the join, and what they weigh in all.
    left: u64,
    total: u64,
    /// "Join without them": the game takes nothing it does not have.
    without: bool,
    /// What the game said last that it loaded.
    loaded: u64,
}

impl Visit {
    fn of(agreed: &Agreed) -> Self {
        let approved = agreed.approved.unwrap_or_default();
        Self {
            left: approved.missing.saturating_sub(agreed.received),
            total: approved.total,
            without: agreed.without,
            loaded: 0,
        }
    }

    /// The bytes of files that were not the join's, once `loaded` came.
    fn late(&self, loaded: u64) -> u64 {
        loaded.saturating_sub(self.left)
    }
}

/// The visits by server key. A game that switches has one on the server it leaves and one where it
/// goes.
static VISITS: Mutex<BTreeMap<String, Visit>> = Mutex::new(BTreeMap::new());
/// The most visits kept: any more are of games long gone.
const MAX_VISITS: usize = 16;

fn visits() -> std::sync::MutexGuard<'static, BTreeMap<String, Visit>> {
    VISITS.lock().unwrap_or_else(|e| e.into_inner())
}

/// A game goes to server `key` now: what the player said on the way holds there.
pub(super) fn begins(key: &str, agreed: &Agreed) {
    let mut visits = visits();
    if visits.len() >= MAX_VISITS {
        visits.clear();
    }
    visits.insert(key.to_owned(), Visit::of(agreed));
}

/// The game left server `key`.
pub(super) fn ends(key: &str) {
    visits().remove(key);
}

/// The bytes of late files that came on this visit; none without one.
pub(super) fn late_files_used(key: &str) -> Option<u64> {
    visits().get(key).map(|visit| visit.late(visit.loaded))
}

fn takes_late_files(key: &str) -> bool {
    match choice() {
        Choice::Never => false,
        Choice::Always => true,
        Choice::Ask => Permission::of(LATE_FILES, None)
            .is_some_and(|late_files| permissions::allowed(key, &late_files)),
    }
}

/// What the game may do with the files of `question` ([the module's rules](self)); `late`: the player
/// allows this server files while they play.
fn may_take(
    choice: Choice,
    refused_for_good: bool,
    late: bool,
    visit: &Visit,
    question: &Question,
) -> bool {
    let sum = question.loaded.saturating_add(question.missing);
    match choice {
        Choice::Never => false,
        Choice::Always => true,
        Choice::Ask if refused_for_good => false,
        Choice::Ask if question.missing == 0 => true,
        Choice::Ask if question.total <= visit.total && sum <= visit.left => true,
        Choice::Ask => !visit.without && late && visit.late(sum) <= LATE_FILES_PER_VISIT,
    }
}

/// The answer to `assets-consent` from the game on the server `key`, named `name`.
pub(crate) fn consent(key: &str, name: &str, question: &Question) -> Value {
    // The yes to a server's mods is one to its files too, as both are in one list.
    let with_mods = super::server_mods::are_ready(key);
    let refused_for_good = asset_consent::remembered(key).is_some_and(|kept| !kept.allow);
    let late = takes_late_files(key);
    let visit = {
        let mut visits = visits();
        let visit = visits.entry(key.to_owned()).or_default();
        visit.loaded = question.loaded;
        *visit
    };
    let may = may_take(choice(), refused_for_good, late, &visit, question);
    let decision = if may || with_mods {
        Decision::Download
    } else {
        Decision::Without
    };
    json!({ "decision": word(decision), "name": name })
}

/// The word the game acts on. It is never told to ask.
fn word(decision: Decision) -> &'static str {
    match decision {
        Decision::Download => "allow",
        Decision::Without | Decision::Ask => "refuse",
    }
}

#[cfg(test)]
mod tests {
    use super::super::asset_consent::Survey;
    use super::*;

    const JOIN: Survey = Survey {
        files: 3,
        missing: 500,
        total: 2000,
    };

    fn visit(approved: Option<Survey>, received: u64, without: bool) -> Visit {
        Visit::of(&Agreed {
            approved,
            received,
            without,
        })
    }

    fn question(total: u64, missing: u64, loaded: u64) -> Question {
        Question {
            total,
            missing,
            loaded,
        }
    }

    fn asked(late: bool, visit: &Visit, question: &Question) -> bool {
        may_take(Choice::Ask, false, late, visit, question)
    }

    #[test]
    fn the_players_setting_for_every_server_goes_first() {
        let (none, files) = (Visit::default(), question(2000, 500, 0));
        assert!(may_take(Choice::Always, true, false, &none, &files));
        assert!(!may_take(Choice::Never, false, true, &none, &files));
        assert!(!may_take(Choice::Ask, true, true, &none, &files));
        assert!(
            !may_take(Choice::Ask, true, true, &none, &question(2000, 0, 0)),
            "none of the server's, those already here included"
        );
        assert!(asked(false, &none, &question(2000, 0, 0)), "all is here");
    }

    #[test]
    fn what_the_launcher_left_of_the_join_the_game_may_load_and_no_more() {
        // The launcher got 200 of 500 bytes, then the line broke.
        let half = visit(Some(JOIN), 200, false);
        assert!(asked(false, &half, &question(2000, 300, 0)));
        assert!(
            asked(false, &half, &question(2000, 100, 200)),
            "a second break"
        );
        assert!(!asked(false, &half, &question(2000, 500, 0)), "other files");
        assert!(!asked(false, &half, &question(2000, 300, 300)), "again");
        assert!(!asked(false, &half, &question(2001, 1, 0)), "more in all");
    }

    #[test]
    fn late_files_come_only_with_a_yes_and_up_to_the_limit() {
        let whole = visit(Some(JOIN), 500, false);
        let late = |missing, loaded| question(u64::MAX, missing, loaded);
        assert!(!asked(false, &whole, &late(1, 0)));
        assert!(asked(true, &whole, &late(LATE_FILES_PER_VISIT, 0)));
        assert!(!asked(true, &whole, &late(LATE_FILES_PER_VISIT + 1, 0)));
        assert!(!asked(true, &whole, &late(1, LATE_FILES_PER_VISIT)));
        // What was left of the join does not count against it.
        let half = visit(Some(JOIN), 200, false);
        assert!(asked(true, &half, &late(LATE_FILES_PER_VISIT, 300)));
    }

    #[test]
    fn a_join_without_the_files_stays_without_them() {
        let without = visit(None, 0, true);
        assert!(!asked(true, &without, &question(2000, 500, 0)));
    }

    #[test]
    fn a_visit_tells_what_came_late_and_is_gone_when_it_ends() {
        let key = "late-files-counted";
        assert_eq!(late_files_used(key), None);
        begins(
            key,
            &Agreed {
                approved: Some(JOIN),
                received: 200,
                without: false,
            },
        );
        visits().get_mut(key).unwrap().loaded = 1300;
        assert_eq!(late_files_used(key), Some(1000));
        ends(key);
        assert_eq!(late_files_used(key), None);
    }
}
