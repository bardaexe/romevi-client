// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The question before a join downloads a server's files: their size, and the player's answer.
//!
//! A join that would download files the player has not agreed to ([`super::asset_consent`])
//! stops and waits here. The prompt goes in the snapshot (the window's dialog) and the window
//! comes to the front, as for a profile prompt ([`super::profiles`]). There is no time limit: the
//! join waits until the player answers, closes the dialog (Cancel) or presses Stop. The server is
//! named as the launcher knows it (the portal's listing, or its address on the home network),
//! never by anything the server sent.
//!
//! A launcher with no window (`romevi cli play`) cannot ask: the join starts the game without
//! the files, and its log says why.
//!
//! A game already on the server asks too, when files arrive while it plays
//! ([`super::asset_game`]): the window then shows the same question (`in_game`), the game its own
//! page, and the first answer, from either, settles both. A join's question goes before a
//! game's.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;

use super::asset_consent::{self, Survey};

/// How often a waiting join looks whether the player pressed Stop.
const STOP_LOOK: Duration = Duration::from_millis(250);

/// What the player answered, as the join reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    Download,
    /// Join without them.
    Without,
    /// No join: nothing is downloaded and no game starts.
    Cancel,
    /// No window to ask in: the game starts without them.
    Unasked,
}

/// The server a prompt is about: the key its answers are kept under, and its name.
pub(crate) struct Server<'a> {
    pub key: &'a str,
    pub name: &'a str,
}

/// The prompt as the window shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct PromptView {
    pub id: String,
    /// The key the answer is kept under.
    pub server: String,
    pub name: String,
    /// The bytes this PC lacks, in `files` files.
    pub download_bytes: u64,
    pub files: usize,
    /// The server's files in all.
    pub total_bytes: u64,
    /// Free bytes on the drive the files go to; none when it cannot be read.
    pub free_bytes: Option<u64>,
    /// The game asks, while it plays on the server: no join to cancel.
    pub in_game: bool,
}

/// The player's answer from the window.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Choice {
    Download,
    Without,
    Cancel,
}

/// The player's answer from the window, as the `assets_answer` action carries it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Reply {
    pub id: String,
    pub answer: Choice,
    /// "Allow for this server": kept for the server.
    #[serde(default)]
    pub remember: bool,
}

/// Where a prompt's answer goes: the join waiting on it, or the game's next ask.
enum Waiting {
    Join(Sender<Choice>),
    Game,
}

/// The prompt shown now and where its answer goes.
struct Open {
    view: PromptView,
    reply: Waiting,
}

/// The window's answer to the game's question, for its next ask: the server's key, whether
/// the files are allowed, and the bytes in all it was given for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Decided {
    pub server: String,
    pub allow: bool,
    pub total: u64,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);
static DECIDED: Mutex<Option<Decided>> = Mutex::new(None);
/// The number of the last prompt, for its id.
static LAST_ID: AtomicU64 = AtomicU64::new(0);

fn open() -> std::sync::MutexGuard<'static, Option<Open>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The prompt the window shows; none when no join waits.
pub(crate) fn current() -> Option<PromptView> {
    open().as_ref().map(|open| open.view.clone())
}

/// Asks the player about `survey` for `server`, waiting until they answer or `stopped` says
/// the job was stopped. With "Don't ask again" ticked the answer is kept
/// ([`asset_consent::remember`]).
pub(crate) fn ask(
    server: &Server,
    survey: &Survey,
    free_bytes: Option<u64>,
    stopped: &dyn Fn() -> bool,
) -> Answer {
    if !super::profiles::has_window() {
        return Answer::Unasked;
    }
    let (reply, answers) = mpsc::channel();
    let view = view_of(server, survey, free_bytes, false);
    let id = view.id.clone();
    *open() = Some(Open {
        view,
        reply: Waiting::Join(reply),
    });
    super::profiles::changed();
    let choice = wait(|| answers.recv_timeout(STOP_LOOK), stopped);
    open().take_if(|open| open.view.id == id);
    super::profiles::changed();
    match choice {
        Choice::Download => Answer::Download,
        Choice::Without => Answer::Without,
        Choice::Cancel => Answer::Cancel,
    }
}

/// A new prompt about `survey` for `server`, with a fresh id.
fn view_of(server: &Server, survey: &Survey, free_bytes: Option<u64>, in_game: bool) -> PromptView {
    let id = LAST_ID.fetch_add(1, Ordering::Relaxed) + 1;
    PromptView {
        id: format!("assets-{id}"),
        server: server.key.to_owned(),
        name: server.name.to_owned(),
        download_bytes: survey.missing,
        files: survey.files,
        total_bytes: survey.total,
        free_bytes,
        in_game,
    }
}

/// The game asks about `survey` for `server`: the window shows it too, unless a join's question
/// or the same question is open already.
pub(crate) fn show_for_game(server: &Server, survey: &Survey, free_bytes: Option<u64>) {
    {
        let mut open = open();
        let same = open.as_ref().is_some_and(|open| match open.reply {
            Waiting::Join(_) => true,
            Waiting::Game => {
                open.view.server == server.key && open.view.total_bytes == survey.total
            }
        });
        if same {
            return;
        }
        *open = Some(Open {
            view: view_of(server, survey, free_bytes, true),
            reply: Waiting::Game,
        });
    }
    super::profiles::changed();
}

/// The game's question was answered (in the game, or it no longer asks): the window's goes.
pub(crate) fn close_for_game() {
    let closed = open()
        .take_if(|open| matches!(open.reply, Waiting::Game))
        .is_some();
    if closed {
        super::profiles::changed();
    }
}

/// The window's answer to the game's question about server `key`, taken once.
pub(crate) fn take_decided(key: &str) -> Option<Decided> {
    let mut decided = DECIDED.lock().unwrap_or_else(|e| e.into_inner());
    decided.take_if(|decided| decided.server == key)
}

/// Waits for an answer from `next`; Stop, or an answer that can no longer come, is a Cancel.
fn wait(
    mut next: impl FnMut() -> Result<Choice, RecvTimeoutError>,
    stopped: &dyn Fn() -> bool,
) -> Choice {
    loop {
        if stopped() {
            return Choice::Cancel;
        }
        match next() {
            Ok(choice) => return choice,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Choice::Cancel,
        }
    }
}

/// The player's answer to prompt `id`; with `remember`, kept for the server ("Don't ask again
/// for this server", never for Cancel). A prompt already answered takes no answer, quietly.
pub(crate) fn answer(id: &str, choice: Choice, remember: bool) {
    let Some(open) = open().take_if(|open| open.view.id == id) else {
        return;
    };
    let view = &open.view;
    let allow = choice == Choice::Download;
    if remember && choice != Choice::Cancel {
        asset_consent::remember(&view.server, &view.name, allow, view.total_bytes);
    }
    match open.reply {
        Waiting::Join(reply) => {
            let _ = reply.send(choice);
        }
        // The game cannot cancel a join it is in: a Cancel there is a "not now".
        Waiting::Game => {
            *DECIDED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Decided {
                server: view.server.clone(),
                allow,
                total: view.total_bytes,
            });
        }
    }
    super::profiles::changed();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn the_wait_ends_with_the_answer() {
        let looks = Cell::new(0);
        let next = || {
            looks.set(looks.get() + 1);
            if looks.get() < 3 {
                Err(RecvTimeoutError::Timeout)
            } else {
                Ok(Choice::Without)
            }
        };
        assert_eq!(wait(next, &|| false), Choice::Without);
        assert_eq!(looks.get(), 3);
    }

    #[test]
    fn stop_and_a_lost_answer_cancel_the_join() {
        let never = || -> Result<Choice, RecvTimeoutError> { panic!("not asked after Stop") };
        assert_eq!(wait(never, &|| true), Choice::Cancel);
        let gone = || Err(RecvTimeoutError::Disconnected);
        assert_eq!(wait(gone, &|| false), Choice::Cancel);
    }

    /// Held by each test that opens a prompt: there is one for the launcher.
    static ALONE: Mutex<()> = Mutex::new(());

    #[test]
    fn the_windows_answer_to_the_games_question_reaches_its_next_ask_once() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        *open() = None;
        let server = Server {
            key: "203.0.113.9:46060",
            name: "203.0.113.9:46060",
        };
        let survey = Survey {
            files: 2,
            missing: 10,
            total: 30,
        };
        show_for_game(&server, &survey, None);
        let shown = current().unwrap();
        assert!(shown.in_game);
        // The game asks again: the same question stays, with its id.
        show_for_game(&server, &survey, None);
        assert_eq!(current().unwrap().id, shown.id);
        // A Cancel in the window is a "not now" for the game.
        answer(&shown.id, Choice::Cancel, false);
        assert!(current().is_none());
        let decided = Decided {
            server: server.key.to_owned(),
            allow: false,
            total: 30,
        };
        assert_eq!(take_decided("another server"), None);
        assert_eq!(take_decided(server.key), Some(decided));
        assert_eq!(take_decided(server.key), None, "taken once");
        // Answered in the game: the window's question goes.
        show_for_game(&server, &survey, None);
        close_for_game();
        assert!(current().is_none());
    }

    #[test]
    fn an_answer_to_another_prompt_is_ignored() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let (reply, answers) = mpsc::channel();
        let view = PromptView {
            id: "assets-test".into(),
            server: String::new(),
            name: String::new(),
            download_bytes: 1,
            files: 1,
            total_bytes: 1,
            free_bytes: None,
            in_game: false,
        };
        *open() = Some(Open {
            view,
            reply: Waiting::Join(reply),
        });
        answer("assets-other", Choice::Download, false);
        assert!(current().is_some());
        answer("assets-test", Choice::Download, false);
        assert!(current().is_none());
        assert_eq!(answers.try_recv(), Ok(Choice::Download));
    }
}
