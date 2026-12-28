// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The one question before a join: the files to download, with their size, and everything the server asks
//! the player's permission for ([`super::permissions`]). While they play nothing is asked.
//!
//! A join that finds something new to ask stops and waits here. The prompt goes in the snapshot (the
//! window's dialog, and Home's) and the window comes to the front
//! ([`super::to_front`]). There is no time limit: the join waits until the player answers, closes the
//! dialog (Cancel) or presses Stop. The server is named as the launcher knows it (the portal's listing, or
//! its address on the home network), never by anything the server sent.
//!
//! A launcher with no window (`romevi cli play`) cannot ask: what has no answer is refused for this
//! visit, and not kept.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;

use super::asset_consent::Survey;
use super::permissions::{Choice, Permission};
use super::server_mods::{Asked, ModView, TokenAsked};
use super::wishes::Wish;

/// How often a waiting join looks whether the player pressed Stop.
const STOP_LOOK: Duration = Duration::from_millis(250);

/// What a join asks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Question {
    /// The files to download, when that needs a yes.
    pub files: Option<Survey>,
    /// What the server asks for and has no answer to.
    pub wishes: Vec<Wish>,
    /// The player confirmed their email address: without that no server can get it.
    pub email_verified: bool,
    /// The game runs and has to restart for this server.
    pub restart: bool,
    /// The server's mods, when the player's yes does not cover them: joining allows them all.
    pub mods: Option<Asked>,
    /// The programs a game ended right after loading: joining tries them again.
    pub try_again: Option<String>,
    /// A mod comes only with the player's token for Vice Mods. Joining goes on with the one they saved.
    pub vice_mods: Option<TokenAsked>,
}

impl Question {
    /// Whether there is no join without an answer, as the server's mods hang on it.
    pub(super) fn is_about_mods(&self) -> bool {
        self.mods.is_some() || self.try_again.is_some() || self.vice_mods.is_some()
    }
}

/// What the player said about the files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FilesChoice {
    /// Join without them.
    Without,
    Once,
    /// Downloaded without asking from now on, while they do not grow past what was allowed.
    Always,
}

/// What the player said about one wish.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct Said {
    #[serde(flatten)]
    pub permission: Permission,
    pub choice: Choice,
}

/// What the player answered, as the join reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    Join {
        files: Option<FilesChoice>,
        wishes: Vec<Said>,
    },
    /// No join: nothing is downloaded or kept, and no game starts.
    Cancel,
    /// No window to ask in.
    Unasked,
}

/// The window's answer, as the `join_answer` action carries it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Reply {
    pub id: String,
    pub cancel: bool,
    #[serde(default)]
    pub files: Option<FilesChoice>,
    #[serde(default)]
    pub wishes: Vec<Said>,
}

/// The files as the window shows them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct FilesView {
    /// The bytes this PC lacks, in `files` files.
    pub download_bytes: u64,
    pub files: usize,
    /// The server's files in all.
    pub total_bytes: u64,
    /// Free bytes on the drive the files go to; none when it cannot be read.
    pub free_bytes: Option<u64>,
}

/// The server's mods as the window shows them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ModsView {
    pub list: Vec<ModView>,
    /// The bytes to download, about.
    pub download_bytes: u64,
    pub free_bytes: Option<u64>,
}

/// The prompt as the window shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct PromptView {
    pub id: String,
    /// The server's name as the launcher knows it.
    pub name: String,
    pub files: Option<FilesView>,
    pub wishes: Vec<Wish>,
    pub email_verified: bool,
    /// The game restarts to join.
    pub restart: bool,
    pub mods: Option<ModsView>,
    pub try_again: Option<String>,
    pub vice_mods: Option<TokenAsked>,
    /// The most a server may send while the player plays, on one visit.
    pub late_files_limit: u64,
}

/// The prompt shown now and the join waiting on it.
struct Open {
    view: PromptView,
    reply: Sender<Answer>,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);
/// The number of the last prompt, for its id.
static LAST_ID: AtomicU64 = AtomicU64::new(0);

fn open() -> std::sync::MutexGuard<'static, Option<Open>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The prompt the window shows; none when no join waits.
pub(crate) fn current() -> Option<PromptView> {
    open().as_ref().map(|open| open.view.clone())
}

/// Asks the player `question` about the server named `name`, waiting until they answer or `stopped`
/// says the join was stopped.
pub(crate) fn ask(
    name: &str,
    question: &Question,
    free_bytes: Option<u64>,
    stopped: &dyn Fn() -> bool,
) -> Answer {
    if !super::to_front::can_ask() {
        return Answer::Unasked;
    }
    let (reply, answers) = mpsc::channel();
    let view = view_of(name, question, free_bytes);
    let id = view.id.clone();
    *open() = Some(Open { view, reply });
    super::to_front::question_changed();
    let answer = wait(|| answers.recv_timeout(STOP_LOOK), stopped);
    open().take_if(|open| open.view.id == id);
    super::to_front::question_changed();
    answer
}

/// A new prompt with a fresh id.
fn view_of(name: &str, question: &Question, free_bytes: Option<u64>) -> PromptView {
    let id = LAST_ID.fetch_add(1, Ordering::Relaxed) + 1;
    PromptView {
        id: format!("join-{id}"),
        name: name.to_owned(),
        files: question.files.map(|survey| FilesView {
            download_bytes: survey.missing,
            files: survey.files,
            total_bytes: survey.total,
            free_bytes,
        }),
        wishes: question.wishes.clone(),
        email_verified: question.email_verified,
        restart: question.restart,
        mods: question.mods.as_ref().map(|asked| ModsView {
            list: asked.views(name),
            download_bytes: asked.download,
            free_bytes,
        }),
        try_again: question.try_again.clone(),
        vice_mods: question.vice_mods,
        late_files_limit: super::asset_game::LATE_FILES_PER_VISIT,
    }
}

/// Waits for an answer from `next`; Stop, or an answer that can no longer come, is a Cancel.
fn wait(
    mut next: impl FnMut() -> Result<Answer, RecvTimeoutError>,
    stopped: &dyn Fn() -> bool,
) -> Answer {
    loop {
        if stopped() {
            return Answer::Cancel;
        }
        match next() {
            Ok(answer) => return answer,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Answer::Cancel,
        }
    }
}

/// The player's answer from a window. One to a prompt already answered goes nowhere, quietly.
pub(crate) fn answer(reply: Reply) {
    let Some(open) = open().take_if(|open| open.view.id == reply.id) else {
        return;
    };
    let answer = if reply.cancel {
        Answer::Cancel
    } else {
        Answer::Join {
            files: reply.files,
            wishes: reply.wishes,
        }
    };
    let _ = open.reply.send(answer);
    super::to_front::question_changed();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::Cell;

    #[test]
    fn the_wait_ends_with_the_answer() {
        let looks = Cell::new(0);
        let next = || {
            looks.set(looks.get() + 1);
            if looks.get() < 3 {
                Err(RecvTimeoutError::Timeout)
            } else {
                Ok(Answer::Unasked)
            }
        };
        assert_eq!(wait(next, &|| false), Answer::Unasked);
        assert_eq!(looks.get(), 3);
    }

    #[test]
    fn stop_and_a_lost_answer_cancel_the_join() {
        let never = || -> Result<Answer, RecvTimeoutError> { panic!("not asked after Stop") };
        assert_eq!(wait(never, &|| true), Answer::Cancel);
        let gone = || Err(RecvTimeoutError::Disconnected);
        assert_eq!(wait(gone, &|| false), Answer::Cancel);
    }

    #[test]
    fn an_answer_reaches_its_own_prompt_only() {
        let (reply, answers) = mpsc::channel();
        let mut view = view_of("Leaf City", &Question::default(), None);
        view.id = "join-test".into();
        *open() = Some(Open { view, reply });
        let said = |id: &str| -> Reply {
            serde_json::from_value(json!({ "id": id, "cancel": false, "files": "once",
                "wishes": [{ "kind": "microphone", "choice": "visit" },
                    { "kind": "profile", "what": "email", "choice": "refuse" }] }))
            .unwrap()
        };
        answer(said("join-other"));
        assert!(current().is_some());
        answer(said("join-test"));
        assert!(current().is_none());
        let Ok(Answer::Join { files, wishes }) = answers.try_recv() else {
            panic!("no answer")
        };
        assert_eq!(files, Some(FilesChoice::Once));
        assert_eq!(wishes[0].choice, Choice::Visit);
        assert_eq!(wishes[1].permission.what.as_deref(), Some("email"));
        assert_eq!(wishes[1].choice, Choice::Refuse);
    }

    #[test]
    fn the_window_hears_that_the_game_restarts_for_the_server() {
        let restarts = |restart| {
            let question = Question {
                restart,
                ..Question::default()
            };
            view_of("Leaf City", &question, None).restart
        };
        assert!(restarts(true));
        assert!(!restarts(false));
    }
}
