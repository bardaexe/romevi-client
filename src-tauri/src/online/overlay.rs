// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The overlay in the game as the game asks for it on its pipe (`social`, once a
//! second and at once when the player opens it): the key that opens it, how many messages wait,
//! and the names of the two links to the program that draws it. That program is the launcher's to
//! start and to answer (`window/social`): what the overlay shows never goes through the game.
//!
//! The game learns no more than this: a number and two random names, no friend, message or token.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{json, Value};

/// How often the portal is asked how many messages wait, while the overlay's program does not run
/// (it hears of them itself).
const LOOK_EVERY: Duration = Duration::from_secs(60);
/// Nothing waits, or nobody can say.
const UNREAD_NONE: u32 = 0;

/// What the game asks for: the overlay's program is to run now, and its frame's size.
#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct Ask {
    pub start: bool,
    pub width: u32,
    pub height: u32,
}

/// The overlay's program, as the launcher has it now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Host {
    /// The names its picture and its input pipe are opened by, while it runs.
    pub links: Option<(String, String)>,
    /// Why it does not run, for the player who opens it.
    pub problem: Option<String>,
}

/// The window's side of the program: starts it when asked to and says how it is, and ends it with
/// the game.
pub(crate) trait Program: Send + Sync {
    fn asked(&self, ask: Ask) -> Host;
    fn end(&self);
}

static PROGRAM: Mutex<Option<Box<dyn Program>>> = Mutex::new(None);
/// The key, its name and the pad's buttons ([`set_keys`]).
static KEYS: Mutex<Option<(u32, String, u32)>> = Mutex::new(None);
/// The running game's package, whose `romevi-nui.exe` draws the overlay.
static PACKAGE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The launcher's window brings the overlay's program. Without one (the command
/// line) a game is told there is no overlay.
pub(crate) fn set_program(program: impl Program + 'static) {
    *lock(&PROGRAM) = Some(Box::new(program));
}

/// What opens the overlay, from the saved settings at start and at each change.
pub(crate) fn set_keys(key: u32, name: &str, pad_buttons: u32) {
    *lock(&KEYS) = Some((key, name.to_owned(), pad_buttons));
}

/// A game that runs, for as long as this is held: its overlay's program is of its package, and
/// ends with it.
pub(crate) struct Playing;

impl Playing {
    pub(crate) fn from(package: PathBuf) -> Self {
        *lock(&PACKAGE) = Some(package);
        Self
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        *lock(&PACKAGE) = None;
        if let Some(program) = lock(&PROGRAM).as_ref() {
            program.end();
        }
    }
}

/// The running game's package.
pub(crate) fn package() -> Option<PathBuf> {
    lock(&PACKAGE).clone()
}

fn lock<Held>(held: &Mutex<Held>) -> std::sync::MutexGuard<'_, Held> {
    held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The game's request answered; refused where there is no overlay, which the game takes as having
/// none for its whole run.
pub(super) fn answer(ask: Ask) -> Result<Value, String> {
    let Some((key, key_name, pad_buttons)) = lock(&KEYS).clone() else {
        return Err(msg_str!("This launcher has no overlay.").into());
    };
    let host = match lock(&PROGRAM).as_ref() {
        Some(program) => program.asked(ask),
        None => return Err(msg_str!("This launcher has no overlay.").into()),
    };
    let unread = if host.links.is_some() {
        UNREAD_NONE
    } else {
        waiting()
    };
    let (picture, input) = host.links.unzip();
    Ok(json!({
        "key": key,
        "keyName": key_name,
        "padButtons": pad_buttons,
        "unread": unread,
        "picture": picture,
        "input": input,
        "problem": host.problem,
    }))
}

/// How many messages wait unread, as last heard; looked up again on a thread of its own when that
/// was a while ago, so the game's request is answered at once.
fn waiting() -> u32 {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    static LOOKING: AtomicBool = AtomicBool::new(false);
    static LOOKED: Mutex<Option<Instant>> = Mutex::new(None);
    let due = lock(&LOOKED).is_none_or(|at| at.elapsed() >= LOOK_EVERY);
    if due && !LOOKING.swap(true, Ordering::AcqRel) {
        std::thread::spawn(|| {
            COUNT.store(
                super::social::unread().unwrap_or(UNREAD_NONE),
                Ordering::Release,
            );
            *lock(&LOOKED) = Some(Instant::now());
            LOOKING.store(false, Ordering::Release);
        });
    }
    COUNT.load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_gets_the_key_and_two_names_and_nothing_else() {
        set_keys(0x24, "Home", 0x3000);
        struct Started;
        impl Program for Started {
            fn asked(&self, ask: Ask) -> Host {
                Host {
                    links: ask.start.then(|| ("picture".into(), "input".into())),
                    problem: None,
                }
            }
            fn end(&self) {}
        }
        set_program(Started);
        let answer = answer(Ask {
            start: true,
            width: 1920,
            height: 1080,
        })
        .unwrap();
        assert_eq!(
            answer,
            json!({ "key": 36, "keyName": "Home", "padButtons": 0x3000, "unread": 0,
                    "picture": "picture", "input": "input", "problem": null })
        );
    }
}
