// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's launcher counts its game as over once this launcher closed it to start it again for a
//! server ([`crate::app::attached`]). A runtime's launcher that locks its installation while a game
//! runs ([`crate::runtime::install_lock`]) lets go then, and could update the installation under the
//! game, or start a second one. So the lock is held here while the game this launcher started runs,
//! and the player's launcher says itself what stands in the way.
//!
//! **It never outlasts the game.** The lock is Windows' own, on a file that is only opened, never
//! written: Windows takes it back when the game's process ended ([`hold_while_it_runs`] waits for
//! nothing else), and when this program ends, crashes or is closed first. It is not handed on to the
//! game. **It never comes first:** while someone else has the lock, an update or a start of the
//! player's, it is only asked for now and then, for a short while.

use std::fs::File;
use std::path::Path;
use std::process::Child;
use std::time::{Duration, Instant};

/// How often a lock somebody else has is asked for again.
const ASK_AGAIN: Duration = Duration::from_millis(250);
/// How long it is asked for: the player's launcher needs about a second to see that its game ended.
const ASK_FOR: Duration = Duration::from_secs(20);

/// Holds the installation of `program`, where its runtime's launcher locks it, until `game`, a run of
/// it, has ended. On a thread of its own.
pub(crate) fn hold_while_it_runs(game: Child, program: &Path) {
    if let Some(lock) = crate::runtime::install_lock(program) {
        // Without the thread the game runs as it did before, unlocked.
        let _ = std::thread::Builder::new()
            .name("romevi-install-lock".into())
            .spawn(move || hold(game, &lock, ASK_FOR));
    }
}

fn hold(mut game: Child, lock: &Path, ask_for: Duration) {
    let runs = || matches!(game.try_wait(), Ok(None));
    let Some(held) = taken(lock, ask_for, runs) else {
        return;
    };
    // An error says that the game cannot be followed: then nothing is held either.
    let _ = game.wait();
    drop(held);
}

/// The lock on `lock`, once nobody else has it; none when it is not there, when the game has ended
/// (`runs`), or when somebody else keeps it for `ask_for`.
fn taken(lock: &Path, ask_for: Duration, mut runs: impl FnMut() -> bool) -> Option<File> {
    let asked = Instant::now();
    while runs() {
        match crate::platform::lock_whole(lock) {
            Ok(Some(held)) => return Some(held),
            Ok(None) if asked.elapsed() < ask_for => std::thread::sleep(ASK_AGAIN),
            _ => return None,
        }
    }
    None
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process::{ChildStdin, Command, Stdio};

    /// The most a test waits for what must come; it goes on as soon as it did.
    const PATIENT: Duration = Duration::from_secs(60);

    fn lock_file(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("romevi-lock-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let lock = folder.join("install.lock");
        std::fs::write(&lock, "").unwrap();
        lock
    }

    /// A program that runs until its input is closed.
    fn game() -> (Child, ChildStdin) {
        let mut command = Command::new("cmd");
        command
            .args(["/d", "/c", "more >nul"])
            .stdin(Stdio::piped());
        crate::platform::hide_window(&mut command);
        let mut game = command.spawn().unwrap();
        let input = game.stdin.take().unwrap();
        (game, input)
    }

    /// The lock as the player's launcher asks for it.
    fn is_free(lock: &Path) -> bool {
        crate::platform::lock_whole(lock).unwrap().is_some()
    }

    fn wait_until(what: &str, is_so: impl Fn() -> bool) {
        let from = Instant::now();
        while !is_so() {
            assert!(from.elapsed() < PATIENT, "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn it_is_held_while_the_game_runs_and_let_go_when_it_ends() {
        let lock = lock_file("runs");
        let (game, input) = game();
        let path = lock.clone();
        let holding = std::thread::spawn(move || hold(game, &path, PATIENT));
        wait_until("held while the game runs", || !is_free(&lock));
        // The game ends, whoever ends it.
        drop(input);
        holding.join().unwrap();
        assert!(is_free(&lock));
        assert_eq!(std::fs::read(&lock).unwrap(), b"", "never written");
    }

    #[test]
    fn whoever_has_it_keeps_it_and_the_game_gets_it_after_them() {
        let lock = lock_file("other");
        let theirs = crate::platform::lock_whole(&lock).unwrap().unwrap();
        // Not waited for without end: an update goes on, and the game runs without the lock.
        assert!(taken(&lock, Duration::ZERO, || true).is_none());
        // The player's launcher lets go a moment after the start.
        let mut theirs = Some(theirs);
        let mut looks = 0;
        let held = taken(&lock, PATIENT, || {
            looks += 1;
            if looks > 1 {
                theirs.take();
            }
            true
        });
        assert!(held.is_some() && !is_free(&lock));
        drop(held);
        assert!(is_free(&lock));
    }

    #[test]
    fn nothing_is_held_for_a_game_that_ended_or_without_the_file() {
        let lock = lock_file("ended");
        assert!(taken(&lock, PATIENT, || false).is_none());
        assert!(is_free(&lock));
        let missing = lock.with_file_name("none.lock");
        assert!(taken(&missing, PATIENT, || true).is_none());
        assert!(!missing.exists(), "none is made");
    }

    #[test]
    fn a_program_started_meanwhile_does_not_keep_it() {
        let lock = lock_file("inherited");
        let held = crate::platform::lock_whole(&lock).unwrap().unwrap();
        let (mut game, input) = game();
        drop(held);
        assert!(is_free(&lock), "the game has no part in it");
        drop(input);
        game.wait().unwrap();
    }
}
