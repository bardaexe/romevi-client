// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A game on a server asks before it downloads files that arrive while it plays (a resource with
//! files starts or changes): `assets-consent` on its pipe, with the sizes, answered
//! `{decision: "allow" | "refuse" | "ask", name}` from the player's choice (Settings › Storage)
//! and their kept answer for the server ([`super::asset_consent`]). While the decision is "ask",
//! the window shows the question too ([`super::asset_prompt`]) and the answer carries the words
//! for the game's own page, in the player's language (`text`). The game's answer comes back as
//! `assets-answer`, kept as the window's would be; an answer in the window reaches the game at
//! its next ask. The first answer, from either, settles both.

use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Mutex;

use super::asset_consent::{self, Decision, Remembered, Survey};
use super::asset_download::Agreed;
use super::asset_prompt::{self, Server};
use super::assets::Choice;

/// The player's choice for servers' files, from the saved settings at start and at each change.
static CHOICE: Mutex<Choice> = Mutex::new(Choice::Ask);

/// The player's choice for servers' files (Settings › Storage), for the games' asks.
pub(crate) fn set_choice(choice: Choice) {
    *CHOICE.lock().unwrap_or_else(|e| e.into_inner()) = choice;
}

fn choice() -> Choice {
    *CHOICE.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the game asks: the bytes of every file the server streams now, the bytes it lacks, in how
/// many files, and the bytes it loaded already since it came to the server.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Question {
    pub total: u64,
    pub missing: u64,
    #[serde(default)]
    pub files: usize,
    #[serde(default)]
    pub loaded: u64,
}

impl Question {
    fn survey(&self) -> Survey {
        Survey {
            files: self.files,
            missing: self.missing,
            total: self.total,
        }
    }
}

/// The game's answer, given on its own page.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct GameAnswer {
    pub allow: bool,
    /// "Allow for this server": kept.
    #[serde(default)]
    pub remember: bool,
    /// The bytes in all the answer was given for.
    pub total: u64,
}

/// A yes of this visit: up to how many bytes may come from the server since the join, while its files
/// in all weigh no more than `total`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Yes {
    until: u64,
    total: u64,
}

/// What the player said about one server's files on this visit, from the join on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Visit {
    /// The bytes the launcher downloaded before the game came.
    received: u64,
    yes: Option<Yes>,
    /// "Join without them" or "Not now": not asked again until the next join.
    no: bool,
    /// What the game asked last.
    asked: Option<Question>,
}

impl Visit {
    /// The bytes from the server on this visit once `question`'s are here too.
    fn sum(&self, question: &Question) -> u64 {
        self.received
            .saturating_add(question.loaded)
            .saturating_add(question.missing)
    }

    /// The player answered `question`.
    fn answered(&mut self, question: &Question, allow: bool) {
        self.no = !allow;
        self.yes = allow.then(|| Yes {
            until: self.sum(question),
            total: question.total,
        });
    }
}

/// The visits by server key. A game that switches has one on the server it leaves and one where it
/// goes.
static VISITS: Mutex<BTreeMap<String, Visit>> = Mutex::new(BTreeMap::new());
/// The most visits kept: any more are of games long gone.
const MAX_VISITS: usize = 16;

fn visit<T>(server: &str, work: impl FnOnce(&mut Visit) -> T) -> T {
    let mut visits = VISITS.lock().unwrap_or_else(|e| e.into_inner());
    if !visits.contains_key(server) && visits.len() >= MAX_VISITS {
        visits.clear();
    }
    work(visits.entry(server.to_owned()).or_default())
}

/// A game goes to server `key` now: what the player said on the way holds there.
pub(super) fn begins(key: &str, agreed: &Agreed) {
    visit(key, |visit| {
        *visit = Visit {
            received: agreed.received,
            yes: agreed.approved.map(|approved| Yes {
                until: approved.missing,
                total: approved.total,
            }),
            no: agreed.without,
            asked: None,
        }
    });
}

/// The word the game acts on.
fn word(decision: Decision) -> &'static str {
    match decision {
        Decision::Download => "allow",
        Decision::Without => "refuse",
        Decision::Ask => "ask",
    }
}

/// What the game is told: by the player's choice, their kept answer and what they said on this
/// `visit`. A yes covers what was agreed to and no more: a server that keeps changing its files does
/// not get another download out of it.
fn decide(
    choice: Choice,
    kept: Option<Remembered>,
    visit: &Visit,
    question: &Question,
) -> Decision {
    let sum = visit.sum(question);
    let covers = |yes: Yes| question.total <= yes.total && sum <= yes.until;
    let standing = kept.filter(|kept| kept.allow).map(|kept| Yes {
        until: kept.approved_bytes,
        total: kept.approved_bytes,
    });
    match choice {
        Choice::Never => Decision::Without,
        Choice::Always => Decision::Download,
        Choice::Ask if kept.is_some_and(|kept| !kept.allow) => Decision::Without,
        Choice::Ask if question.missing == 0 => Decision::Download,
        Choice::Ask if visit.yes.is_some_and(covers) || standing.is_some_and(covers) => {
            Decision::Download
        }
        Choice::Ask if visit.no => Decision::Without,
        Choice::Ask => Decision::Ask,
    }
}

/// The answer to `assets-consent` from the game on server `server`.
pub(crate) fn consent(server: &Server, question: &Question) -> Value {
    let decided = asset_prompt::take_decided(server.key);
    let kept = asset_consent::remembered(server.key);
    let decision = visit(server.key, |visit| {
        // For the files the window showed: the server may have others by now.
        if let Some((asked, decided)) = visit.asked.zip(decided) {
            if asked.survey() == decided.survey {
                visit.answered(&asked, decided.allow);
            }
        }
        visit.asked = Some(*question);
        decide(choice(), kept, visit, question)
    });
    let mut answer = json!({ "decision": word(decision), "name": server.name });
    if decision == Decision::Ask {
        asset_prompt::show_for_game(server, &question.survey(), None);
        answer["text"] = game_text();
    } else {
        asset_prompt::close_for_game();
    }
    answer
}

/// The game's answer (`assets-answer`) for server `server`: kept when the player chose so, and
/// the window's question closes.
pub(crate) fn answer(server: &Server, answer: &GameAnswer) {
    visit(server.key, |visit| {
        if let Some(asked) = visit.asked.filter(|asked| asked.total == answer.total) {
            visit.answered(&asked, answer.allow);
        }
    });
    if answer.remember {
        asset_consent::remember(server.key, server.name, answer.allow, answer.total);
    }
    asset_prompt::close_for_game();
}

/// The game page's words. `{server}`, `{size}` and `{files}` stay for the page to fill.
fn game_text() -> Value {
    use crate::core::i18n::localize;
    json!({
        "title": localize(msg_str!("Download this server's files?")),
        "asks": localize(&msg!("{server} streams its own files to your game.", server = "{server}")),
        "download": localize(msg_str!("To download")),
        "files": localize(&msg!("{size} (files: {files})", size = "{size}", files = "{files}")),
        "total": localize(msg_str!("This server's files in all")),
        "what": localize(msg_str!(
            "They are textures, models and map files. Every file is checked before the game uses it, and no server can send programs."
        )),
        "once": localize(msg_str!("Allow once")),
        "remember": localize(msg_str!("Allow for this server")),
        "not_now": localize(msg_str!("Not now")),
        "later": localize(msg_str!(
            "Not now: you see the game's own things where the server uses its own, until you join again. You can forget an answer in the launcher's Settings, General, Privacy."
        )),
        "rtl": crate::core::i18n::current().is_some_and(|pack| pack.rtl),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUESTION: Question = Question {
        total: 2000,
        missing: 500,
        files: 3,
        loaded: 0,
    };

    /// The decision with "Ask", `kept` and `visit`.
    fn asked(kept: Option<Remembered>, visit: &Visit, question: &Question) -> Decision {
        decide(Choice::Ask, kept, visit, question)
    }

    fn kept(allow: bool, approved_bytes: u64) -> Option<Remembered> {
        Some(Remembered {
            allow,
            approved_bytes,
        })
    }

    #[test]
    fn the_game_is_told_the_players_standing_choices() {
        let new = Visit::default();
        let standing = |choice| decide(choice, None, &new, &QUESTION);
        assert_eq!(standing(Choice::Always), Decision::Download);
        assert_eq!(standing(Choice::Never), Decision::Without);
        assert_eq!(standing(Choice::Ask), Decision::Ask);
        let nothing_missing = Question {
            missing: 0,
            ..QUESTION
        };
        assert_eq!(asked(None, &new, &nothing_missing), Decision::Download);
        assert_eq!(asked(kept(true, 2000), &new, &QUESTION), Decision::Download);
        assert_eq!(asked(kept(false, 0), &new, &QUESTION), Decision::Without);
        assert_eq!(
            asked(kept(false, 0), &new, &nothing_missing),
            Decision::Without,
            "none of the server's, those already here included"
        );
    }

    #[test]
    fn an_answer_covers_what_was_asked_and_no_more() {
        let mut visit = Visit::default();
        visit.answered(&QUESTION, true);
        assert_eq!(asked(None, &visit, &QUESTION), Decision::Download);
        // The connection broke halfway: the rest needs no other answer.
        let rest = Question {
            missing: 300,
            loaded: 200,
            ..QUESTION
        };
        assert_eq!(asked(None, &visit, &rest), Decision::Download);
        // All of it came, and the server has other files of the same weight.
        let others = Question {
            loaded: 500,
            ..QUESTION
        };
        assert_eq!(asked(None, &visit, &others), Decision::Ask);
        // More files in all, though less to download.
        let more = Question {
            total: 2001,
            missing: 1,
            ..QUESTION
        };
        assert_eq!(asked(None, &visit, &more), Decision::Ask);
    }

    #[test]
    fn a_kept_yes_is_no_endless_download_either() {
        let visit = Visit {
            received: 1500,
            ..Visit::default()
        };
        let yes = kept(true, 2000);
        assert_eq!(asked(yes, &visit, &QUESTION), Decision::Download);
        let again = Question {
            loaded: 500,
            ..QUESTION
        };
        assert_eq!(asked(yes, &visit, &again), Decision::Ask);
    }

    #[test]
    fn not_now_holds_until_the_next_join() {
        let mut visit = Visit::default();
        visit.answered(&QUESTION, false);
        let more = Question {
            total: 9000,
            missing: 7000,
            ..QUESTION
        };
        assert_eq!(asked(None, &visit, &QUESTION), Decision::Without);
        assert_eq!(asked(None, &visit, &more), Decision::Without);
        assert_eq!(
            decide(Choice::Always, None, &visit, &QUESTION),
            Decision::Download,
            "the player's setting is newer"
        );
    }

    #[test]
    fn what_was_said_on_the_way_holds_on_the_server() {
        let approved = QUESTION.survey();
        let of = |agreed: Agreed| {
            begins("on-the-way", &agreed);
            visit("on-the-way", |visit| *visit)
        };
        // The launcher got 200 of 500 bytes, then the line broke: the game may load the rest.
        let once = of(Agreed {
            approved: Some(approved),
            received: 200,
            without: false,
        });
        let rest = Question {
            missing: 300,
            ..QUESTION
        };
        assert_eq!(asked(None, &once, &rest), Decision::Download);
        assert_eq!(asked(None, &once, &QUESTION), Decision::Ask);
        let without = of(Agreed {
            without: true,
            ..Agreed::default()
        });
        assert_eq!(asked(None, &without, &QUESTION), Decision::Without);
        assert_eq!(of(Agreed::default()), Visit::default(), "a new join");
    }

    #[test]
    fn the_words_the_game_acts_on() {
        assert_eq!(word(Decision::Download), "allow");
        assert_eq!(word(Decision::Without), "refuse");
        assert_eq!(word(Decision::Ask), "ask");
    }

    #[test]
    fn the_games_page_gets_every_word_it_shows() {
        let text = game_text();
        for key in [
            "title", "asks", "download", "files", "total", "what", "once", "remember", "not_now",
            "later",
        ] {
            assert!(
                text[key].as_str().is_some_and(|words| !words.is_empty()),
                "{key}"
            );
        }
        assert!(text["asks"].as_str().unwrap().contains("{server}"));
    }
}
