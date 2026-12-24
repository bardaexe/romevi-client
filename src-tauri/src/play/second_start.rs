// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! No second game: before Play starts the game, a game already running (one the launcher no
//! longer follows, one still closing, or one without a window yet) is looked for by its
//! program's name. While one runs, Play waits for it to close and says so; Stop ends the wait.
//! The running game is never ended.

use crate::core::notify::Ctx;
use crate::job::JobParts;
use crate::play::plan::project_exe;
use crate::projects::Project;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;

/// How often Play looks again whether the running game has closed.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// What a program's file name ends with on Windows.
const PROGRAM_SUFFIX: &str = ".exe";

/// The program names a game of `project` runs as: the ROME VI game client's, and the build's
/// own program when it has one.
pub(crate) fn game_names(project: &Project) -> Vec<String> {
    let mut names = vec![format!(
        "{}{PROGRAM_SUFFIX}",
        crate::runtime::own_build::PROGRAM
    )];
    let own = project_exe(project).ok().and_then(|exe| {
        exe.file_name()
            .map(|name| name.to_string_lossy().into_owned())
    });
    if let Some(own) = own {
        if !names.iter().any(|name| name.eq_ignore_ascii_case(&own)) {
            names.push(own);
        }
    }
    names
}

/// The id of a running game: the first process in `processes` (id, program file name) whose
/// program is one of `names`, case aside. None: no game runs.
pub(crate) fn running_game(processes: &[(u32, String)], names: &[String]) -> Option<u32> {
    processes
        .iter()
        .find(|(_, program)| names.iter().any(|name| name.eq_ignore_ascii_case(program)))
        .map(|(pid, _)| *pid)
}

/// What the wait tells the player.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Said {
    /// A game runs (its process id): Play waits for it.
    Waiting(u32),
    /// It closed: Play goes on.
    Closed,
}

/// Waits while a game runs: `look` gives the running game's id, `stopped` whether the player
/// pressed Stop, `pause` waits before the next look, `say` tells the player. Ok once none runs;
/// Err when the player stopped the wait.
pub(crate) fn wait_while_running(
    mut look: impl FnMut() -> Option<u32>,
    stopped: impl Fn() -> bool,
    mut pause: impl FnMut(),
    mut say: impl FnMut(Said),
) -> Result<(), String> {
    let Some(pid) = look() else {
        return Ok(());
    };
    say(Said::Waiting(pid));
    loop {
        if stopped() {
            return Err("stopped".into());
        }
        pause();
        if look().is_none() {
            say(Said::Closed);
            return Ok(());
        }
    }
}

/// Before Play starts a game of `project`: waits while one already runs, telling the player
/// and letting them stop the wait. Never ends the running game: the job notes no process, so
/// Stop ends only the wait.
pub(crate) fn wait_for_running_game<J: JobParts>(
    job: &Arc<Mutex<J>>,
    ctx: &Ctx,
    project: &Project,
) -> Result<(), String> {
    let names = game_names(project);
    let look = || running_game(&crate::platform::process_names(), &names);
    let stopped = || job.lock().unwrap().process().stopped;
    let say = |said: Said| {
        let mut locked = job.lock().unwrap();
        match said {
            Said::Waiting(pid) => {
                let stage = msg_str!("The game is already running: waiting for it to close");
                let state = locked.state();
                state.stage = stage.into();
                state.progress.reset();
                state.log.push(format!("== {stage}"));
                state.log.push(msg!(
                    "The game is already running (process {pid}), so a second one is not started. Play starts once it has closed; press Stop to cancel. If it does not close, end it in Task Manager."
                ));
                locked.process().stoppable = true;
            }
            Said::Closed => {
                locked.process().stoppable = false;
                let closed = msg_str!("The running game has closed: starting.");
                locked.state().log.push(closed.into());
            }
        }
        drop(locked);
        ctx.request_repaint();
    };
    let result = wait_while_running(look, stopped, || std::thread::sleep(LOOK_EVERY), say);
    job.lock().unwrap().process().stoppable = false;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    fn names() -> Vec<String> {
        vec!["larp-multiplayer.exe".into(), "vodka.exe".into()]
    }

    fn processes(list: &[(u32, &str)]) -> Vec<(u32, String)> {
        list.iter()
            .map(|(pid, name)| (*pid, (*name).to_owned()))
            .collect()
    }

    #[test]
    fn a_running_game_is_found_by_its_program_name_case_aside() {
        let list = processes(&[
            (4, "System"),
            (812, "explorer.exe"),
            (9120, "LARP-Multiplayer.EXE"),
        ]);
        assert_eq!(running_game(&list, &names()), Some(9120));
    }

    #[test]
    fn other_programs_are_not_a_game() {
        let list = processes(&[
            (812, "explorer.exe"),
            (77, "larp-multiplayer.exe.bak"),
            (78, "romevi.exe"),
        ]);
        assert_eq!(running_game(&list, &names()), None);
        assert_eq!(running_game(&[], &names()), None);
    }

    #[test]
    fn the_build_s_own_program_counts_too() {
        let list = processes(&[(31, "vodka.exe")]);
        assert_eq!(running_game(&list, &names()), Some(31));
    }

    /// Runs the wait over `looks` (one answer per look; the last repeats) with Stop pressed
    /// after `stop_after` pauses; what was said, how many pauses, and the result.
    fn wait(
        looks: &[Option<u32>],
        stop_after: Option<usize>,
    ) -> (Vec<Said>, usize, Result<(), String>) {
        let next = Cell::new(0);
        let pauses = Cell::new(0);
        let said = RefCell::new(Vec::new());
        let result = wait_while_running(
            || {
                let at = next.get().min(looks.len() - 1);
                next.set(next.get() + 1);
                looks[at]
            },
            || stop_after.is_some_and(|after| pauses.get() >= after),
            || pauses.set(pauses.get() + 1),
            |line| said.borrow_mut().push(line),
        );
        (said.into_inner(), pauses.get(), result)
    }

    #[test]
    fn no_game_running_starts_at_once() {
        let (said, pauses, result) = wait(&[None], None);
        assert_eq!((said, pauses, result), (vec![], 0, Ok(())));
    }

    #[test]
    fn a_running_game_is_waited_for_until_it_closes() {
        let (said, pauses, result) = wait(&[Some(9120), Some(9120), Some(9120), None], None);
        assert_eq!(said, [Said::Waiting(9120), Said::Closed]);
        assert_eq!(pauses, 3);
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn stop_ends_the_wait_and_starts_nothing() {
        let (said, pauses, result) = wait(&[Some(9120)], Some(2));
        assert_eq!(said, [Said::Waiting(9120)]);
        assert_eq!(pauses, 2);
        assert!(result.is_err());
    }
}
