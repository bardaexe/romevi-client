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
use std::sync::Mutex;

use super::asset_consent::{self, Decision, Remembered, Survey};
use super::asset_prompt::{self, Decided, Server};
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

/// What the game asks: the bytes of every file the server streams now, the bytes it lacks, and
/// in how many files.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Question {
    pub total: u64,
    pub missing: u64,
    #[serde(default)]
    pub files: usize,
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

/// The word the game acts on.
fn word(decision: Decision) -> &'static str {
    match decision {
        Decision::Download => "allow",
        Decision::Without => "refuse",
        Decision::Ask => "ask",
    }
}

/// What the game is told: by the choice, the kept answer and the window's answer to this very
/// question (a no settles it; a yes holds for the files it was given for).
fn decide(
    choice: Choice,
    remembered: Option<Remembered>,
    decided: Option<&Decided>,
    question: &Question,
) -> Decision {
    if decided.is_some_and(|decided| !decided.allow) {
        return Decision::Without;
    }
    let survey = Survey {
        files: question.files,
        missing: question.missing,
        total: question.total,
    };
    let approved_now = decided.map(|decided| decided.total);
    asset_consent::decide(choice, remembered, approved_now, &survey)
}

/// The answer to `assets-consent` from the game on server `server`.
pub(crate) fn consent(server: &Server, question: &Question) -> Value {
    let decided = asset_prompt::take_decided(server.key);
    let remembered = asset_consent::remembered(server.key);
    let decision = decide(choice(), remembered, decided.as_ref(), question);
    let mut answer = json!({ "decision": word(decision), "name": server.name });
    if decision == Decision::Ask {
        let survey = Survey {
            files: question.files,
            missing: question.missing,
            total: question.total,
        };
        asset_prompt::show_for_game(server, &survey, None);
        answer["text"] = game_text();
    } else {
        asset_prompt::close_for_game();
    }
    answer
}

/// The game's answer (`assets-answer`) for server `server`: kept when the player chose so, and
/// the window's question closes.
pub(crate) fn answer(server: &Server, answer: &GameAnswer) {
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
        "files": localize(&msg!("{size} ({files} files)", size = "{size}", files = "{files}")),
        "total": localize(msg_str!("This server's files in all")),
        "what": localize(msg_str!(
            "They are textures, models and map files. Every file is checked before the game uses it, and no server can send programs."
        )),
        "once": localize(msg_str!("Allow once")),
        "remember": localize(msg_str!("Allow for this server")),
        "not_now": localize(msg_str!("Not now")),
        "later": localize(msg_str!(
            "Not now: you see the game's own things where the server uses its own. You can forget an answer in the launcher's Settings, General, Privacy."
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
    };

    fn decided(allow: bool, total: u64) -> Decided {
        Decided {
            server: "srv".into(),
            allow,
            total,
        }
    }

    #[test]
    fn the_game_is_told_the_players_standing_choices() {
        assert_eq!(
            decide(Choice::Always, None, None, &QUESTION),
            Decision::Download
        );
        assert_eq!(
            decide(Choice::Never, None, None, &QUESTION),
            Decision::Without
        );
        assert_eq!(decide(Choice::Ask, None, None, &QUESTION), Decision::Ask);
        let nothing_missing = Question {
            missing: 0,
            ..QUESTION
        };
        assert_eq!(
            decide(Choice::Ask, None, None, &nothing_missing),
            Decision::Download
        );
    }

    #[test]
    fn a_kept_answer_or_the_windows_answer_settles_the_question() {
        let yes = Some(Remembered {
            allow: true,
            approved_bytes: 2000,
        });
        assert_eq!(
            decide(Choice::Ask, yes, None, &QUESTION),
            Decision::Download
        );
        let no = Some(Remembered {
            allow: false,
            approved_bytes: 0,
        });
        assert_eq!(decide(Choice::Ask, no, None, &QUESTION), Decision::Without);
        let once = decided(true, 2000);
        assert_eq!(
            decide(Choice::Ask, None, Some(&once), &QUESTION),
            Decision::Download
        );
        let not_now = decided(false, 2000);
        assert_eq!(
            decide(Choice::Ask, None, Some(&not_now), &QUESTION),
            Decision::Without
        );
        // A yes for fewer files than the game now lacks asks again.
        let smaller = decided(true, 1000);
        assert_eq!(
            decide(Choice::Ask, None, Some(&smaller), &QUESTION),
            Decision::Ask
        );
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
