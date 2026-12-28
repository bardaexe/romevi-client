// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A program the job runs, in four steps: [`spawn`] it with its output piped, [`read`] each
//! pipe into the log, [`wait`] for it (sampling a game's memory), and [`stop`] it when the
//! player presses Stop. What an area adds (a developer run's file, a test harness, a Play's
//! session) comes in through [`Reader`]; the app's `run_with_output` puts the steps together.

use super::JobParts;
use crate::core::notify::Ctx;
use crate::platform::{self, ProcessPeak};
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// Whether `command` runs git: such a run is noted while it works (git_locks.rs).
pub(crate) fn is_git(command: &Command) -> bool {
    Path::new(command.get_program())
        .file_stem()
        .is_some_and(|stem| stem.eq_ignore_ascii_case("git"))
}

/// Starts `command` with its output piped and no console window. A git run gets a process group of
/// its own, so a Stop or the launcher's exit can end it with the programs it starts.
pub(crate) fn spawn(command: &mut Command) -> std::io::Result<Child> {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    platform::hide_window(command);
    if is_git(command) {
        platform::own_process_group(command);
    }
    command.spawn()
}

/// How often [`wait`]'s sampler looks whether the program has ended.
const DONE_CHECK_GAP: Duration = Duration::from_millis(100);

/// How many [`DONE_CHECK_GAP`]s go between two memory samples (about 2 s).
const SAMPLE_GAP_CHECKS: u32 = 20;

/// What [`read`] does with a kept line under the job's lock.
pub(crate) type Seen<J> = Box<dyn Fn(&mut J, &str) + Send>;

/// What [`read`] does with a line besides logging it.
pub(crate) struct Reader<J> {
    /// Every line, before `keep`: a developer run's file, a test harness.
    pub(crate) raw: Box<dyn Fn(&str) + Send>,
    /// Which lines reach the log, and as what. None keeps every line.
    pub(crate) keep: Option<Arc<dyn Fn(String) -> Option<String> + Send + Sync>>,
    /// A kept line, under the job's lock, before it is logged: a Play's session.
    pub(crate) seen: Seen<J>,
}

/// Reads one of the program's pipes on a thread of its own, into the job's log and progress.
/// A line the program redraws in place (git's and Cargo's progress) counts for the progress
/// only.
pub(crate) fn read<J: JobParts>(
    job: &Arc<Mutex<J>>,
    ctx: &Ctx,
    pipe: Box<dyn Read + Send>,
    reader: Reader<J>,
) -> JoinHandle<()> {
    let (job, ctx) = (job.clone(), ctx.clone());
    std::thread::spawn(move || {
        for segment in super::progress::Segments::new(pipe) {
            if segment.redraw {
                if job.lock().unwrap().state().progress.observe(&segment.text) {
                    ctx.request_repaint();
                }
                continue;
            }
            let line = segment.text;
            (reader.raw)(&line);
            let Some(line) = (match &reader.keep {
                Some(keep) => keep(line),
                None => Some(line),
            }) else {
                continue;
            };
            let mut guard = job.lock().unwrap();
            let locked = &mut *guard;
            (reader.seen)(locked, &line);
            if !segment.again {
                locked.state().progress.observe(&line);
            }
            locked.state().push_output(line);
            drop(guard);
            ctx.request_repaint();
        }
    })
}

/// How a waited-for program ended: its status, its memory's peak, and its processes (the
/// program's own first, then those it started that a sample saw).
pub(crate) type Waited = (Result<ExitStatus, String>, ProcessPeak, Vec<u32>);

/// Waits for `child`. With `sample` (a Play's game, not through a Mac runner, whose process is
/// not the game's) its memory is sampled about every 2 s, and once more after it exited.
pub(crate) fn wait(child: &mut Child, sample: bool) -> Waited {
    let sampler = sample.then(|| {
        let done = Arc::new(AtomicBool::new(false));
        let pid = child.id();
        let thread = {
            let done = done.clone();
            std::thread::spawn(move || {
                let mut probe = platform::ProcessProbe::new(pid);
                while !done.load(Ordering::Relaxed) {
                    probe.sample();
                    for _ in 0..SAMPLE_GAP_CHECKS {
                        if done.load(Ordering::Relaxed) {
                            break;
                        }
                        std::thread::sleep(DONE_CHECK_GAP);
                    }
                }
                probe.sample();
                (probe.peak(), probe.processes())
            })
        };
        (done, thread)
    });
    let status = child.wait().map_err(|e| e.to_string());
    let (peak, mut processes) = sampler
        .and_then(|(done, thread)| {
            done.store(true, Ordering::Relaxed);
            thread.join().ok()
        })
        .unwrap_or_default();
    if !processes.contains(&child.id()) {
        processes.insert(0, child.id());
    }
    (status, peak, processes)
}

/// Notes the job's program, so Stop can end it. A Stop pressed while it was starting found no
/// program to end: it is ended now.
pub(crate) fn started<J: JobParts>(job: &mut J, pid: u32) {
    let process = job.process();
    process.pid = Some(pid);
    if process.stopped {
        platform::stop_program(pid);
    }
}

/// Stop: marks the job stopped and gives its program and project, for the caller to end.
pub(crate) fn stop<J: JobParts>(job: &Mutex<J>) -> (Option<u32>, Option<String>) {
    let mut locked = job.lock().unwrap();
    locked.process().stopped = true;
    let pid = locked.process().pid;
    (pid, locked.state().repo.clone())
}

/// Runs a step the player may stop; `run` gets the function that notes its program. The outer
/// error is the player's Stop (Play ends there); the inner one is the step's own failure.
pub(crate) fn stoppable<J: JobParts>(
    job: &Arc<Mutex<J>>,
    run: impl FnOnce(&dyn Fn(u32)) -> Result<(), String>,
) -> Result<Result<(), String>, String> {
    job.lock().unwrap().process().stoppable = true;
    let result = run(&|pid| job.lock().unwrap().process().pid = Some(pid));
    let stopped = {
        let mut locked = job.lock().unwrap();
        let process = locked.process();
        process.stoppable = false;
        process.pid = None;
        process.stopped
    };
    if stopped {
        return Err("stopped".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::{JobProcess, JobState};

    #[derive(Default)]
    struct TestJob {
        state: JobState,
        process: JobProcess,
    }

    impl JobParts for TestJob {
        fn state(&mut self) -> &mut JobState {
            &mut self.state
        }
        fn process(&mut self) -> &mut JobProcess {
            &mut self.process
        }
    }

    #[test]
    fn a_stop_during_a_step_ends_it_as_stopped() {
        let job = Arc::new(Mutex::new(TestJob::default()));
        let result = stoppable(&job, |spawned| {
            spawned(7);
            assert_eq!(stop(&job), (Some(7), None));
            Ok(())
        });
        assert_eq!(result, Err("stopped".into()));
        let mut locked = job.lock().unwrap();
        assert!(!locked.process().stoppable);
        assert_eq!(locked.process().pid, None);
    }

    #[test]
    fn a_step_that_was_not_stopped_gives_its_own_result() {
        let job = Arc::new(Mutex::new(TestJob::default()));
        let result = stoppable(&job, |_| Err("failed".into()));
        assert_eq!(result, Ok(Err("failed".into())));
    }

    #[test]
    fn a_long_log_drops_its_oldest_lines() {
        let mut state = JobState::default();
        for i in 0..=super::super::LOG_KEEP {
            state.push_output(i.to_string());
        }
        let left = super::super::LOG_KEEP + 1 - super::super::LOG_DROP;
        assert_eq!(state.log.len(), left);
        assert_eq!(state.omitted_log_lines, super::super::LOG_DROP);
        assert_eq!(state.log[0], super::super::LOG_DROP.to_string());
    }
}
