// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Running a job's programs: a stage, a plain run, a logged run, and run_with_output, which puts
//! job/process.rs's steps together with what the areas add.

use crate::app::Job;
use crate::build::failures::windows_only_hint;
use crate::core::notify::Ctx;
use crate::dev::harness_run::harness_of;
use crate::dev::job::begin_dev_run;
use crate::dev::job::watch_harness;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;

/// How many of the log's last lines are read for the hint of a Windows-only build.
const HINT_LOG_LINES: usize = 400;
pub(crate) fn stage(job: &Arc<Mutex<Job>>, ctx: &Ctx, text: &str) {
    let mut locked = job.lock().unwrap();
    locked.state.stage = text.to_string();
    locked.state.progress.reset();
    locked.state.log.push(format!("== {text}"));
    ctx.request_repaint();
}

/// How long a download nobody waits for goes on without a byte.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(45);

/// What the job's downloads ask of it: Stop ends them, and while the connection is away the stage
/// says so. An `install` the player asked for goes on by itself for as long as nobody stops it. What
/// a start of the game or an update that began by itself downloads gives up after a while
/// ([`PATIENCE`]): the game starts without a connection too.
pub(crate) fn download_hooks(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    install: bool,
) -> crate::net::transfer::Hooks {
    let asked_for = install && !job.lock().unwrap().state.automatic;
    let (stopped, waits, downloading) = (job.clone(), job.clone(), job.clone());
    let ctx = ctx.clone();
    // The stage before the wait, while it waits.
    let before = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
    let over = before.clone();
    crate::net::transfer::Hooks {
        stopped: Box::new(move || stopped.lock().unwrap().process.stopped),
        waits: Box::new(move |why| {
            let mut before = before.borrow_mut();
            match why {
                Some(why) if before.is_none() => {
                    let mut locked = waits.lock().unwrap();
                    locked.state.away = true;
                    let now =
                        msg_str!("Waiting for the connection: the download goes on by itself");
                    *before = Some(std::mem::replace(&mut locked.state.stage, now.into()));
                    locked.state.progress.reset();
                    locked.state.log.push(format!("The download waits: {why}"));
                }
                None if before.is_some() => {
                    let mut locked = waits.lock().unwrap();
                    locked.state.away = false;
                    locked.state.stage = before.take().unwrap_or_default();
                    locked.state.log.push("The download goes on.".into());
                }
                _ => return,
            }
            ctx.request_repaint();
        }),
        downloading: Box::new(move |on| {
            over.borrow_mut().take();
            downloading.lock().unwrap().process.stoppable = on;
        }),
        patience: (!asked_for).then_some(PATIENCE),
    }
}

/// Runs `command` as a step the player may stop. The outer error is the player's Stop (Play ends
/// there); the inner one is the step's own failure.
pub(crate) fn run_stoppable(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    command: &mut Command,
) -> Result<Result<(), String>, String> {
    crate::job::process::stoppable(job, |noted| run_with(job, ctx, command, noted))
}

/// Runs `command`, its output lines into the job's log.
pub(crate) fn run(job: &Arc<Mutex<Job>>, ctx: &Ctx, command: &mut Command) -> Result<(), String> {
    run_with(job, ctx, command, |_| {})
}

/// [`run`], and the lines it added to the job's log (for reading why it failed).
pub(crate) fn run_logged(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    command: &mut Command,
) -> (Result<(), String>, Vec<String>) {
    let total = |locked: &Job| locked.state.omitted_log_lines + locked.state.log.len();
    let before = total(&job.lock().unwrap());
    let result = run(job, ctx, command);
    let locked = job.lock().unwrap();
    let added = total(&locked)
        .saturating_sub(before)
        .min(locked.state.log.len());
    let lines = locked.state.log[locked.state.log.len() - added..].to_vec();
    (result, lines)
}

/// [`run`], telling `spawned` the process id once it started.
pub(crate) fn run_with(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    command: &mut Command,
    spawned: impl FnOnce(u32),
) -> Result<(), String> {
    run_with_output(job, ctx, command, spawned, Some)
}

/// Runs `command` as the job's program (job/process.rs: spawn, read, wait), with what the areas add:
/// a Mac runner, a developer run's files, git's lock note, a test harness, the Play's session,
/// and the Windows-only hint of a failed build.
pub(crate) fn run_with_output(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    command: &mut Command,
    spawned: impl FnOnce(u32),
    filter: impl Fn(String) -> Option<String> + Send + Sync + 'static,
) -> Result<(), String> {
    use crate::job::process::{self, Reader};
    if let Some(runner) = crate::play::runner::adapt(command) {
        let mut locked = job.lock().unwrap();
        locked.process.through_runner = true;
        locked.state.log.push(format!(
            "Starting the Windows program through {}.",
            runner.describe()
        ));
    }
    begin_dev_run(job, command);
    let mut child = match process::spawn(command) {
        Ok(child) => child,
        // A program that asks for administrator rights (FurrVI's launcher, issue #267).
        Err(error) if crate::platform::needs_elevation(&error) => {
            return run_elevated(job, command, spawned);
        }
        Err(error) => {
            return Err(format!(
                "could not start {:?}: {error}",
                command.get_program()
            ))
        }
    };
    // A git run is noted while it works, so a Stop or the launcher's exit can end it with the
    // programs it starts, and its folder's locks are not taken for left behind (git_locks.rs).
    let _git_run = process::is_git(command).then(|| {
        let repo = job.lock().unwrap().state.repo.clone();
        crate::build::git_locks::started(command.get_current_dir(), repo.as_deref(), child.id())
    });
    spawned(child.id());
    let harness = harness_of(&job.lock().unwrap());
    let harness_watch = harness
        .clone()
        .map(|live| watch_harness(job, live, child.id()));
    // What this start of a Play was given, for its session record.
    job.lock().unwrap().play.spawned(command);
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let filter: Arc<dyn Fn(String) -> Option<String> + Send + Sync> = Arc::new(filter);
    let live = job.lock().unwrap().dev.dev_live.clone();
    let reader = |keep| {
        let (live, harness) = (live.clone(), harness.clone());
        Reader {
            // The developer run's file gets every line, before the filter.
            raw: Box::new(move |line: &str| {
                if let Some(live) = &live {
                    crate::dev::run::append(live, line);
                }
                if let Some(harness) = &harness {
                    harness.line(line);
                }
            }),
            keep,
            seen: Box::new(|locked: &mut Job, line: &str| locked.play.observe(line)),
        }
    };
    let out_reader =
        out.map(|stdout| process::read(job, ctx, Box::new(stdout), reader(Some(filter.clone()))));
    let err_reader = err.map(|stderr| process::read(job, ctx, Box::new(stderr), reader(None)));
    // A Play's game: its memory is sampled. Not through a Mac runner, whose process is not the
    // game's.
    let sample = {
        let locked = job.lock().unwrap();
        (locked.play.session.is_some() || harness.is_some()) && !locked.process.through_runner
    };
    let (status, peak, processes) = process::wait(&mut child, sample);
    {
        let mut locked = job.lock().unwrap();
        let by_launcher = std::mem::take(&mut locked.process.ended_by_launcher);
        let ended = status.as_ref().ok().copied();
        tell_server(&locked, ended, by_launcher);
        locked.play.ended(ended, by_launcher, peak);
    }
    if let Some((done, thread)) = harness_watch {
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = thread.join();
    }
    if let (Some(harness), Ok(status)) = (&harness, &status) {
        harness.ended(crate::dev::harness::Exit::of(status), peak);
    }
    for reader_thread in [out_reader, err_reader].into_iter().flatten() {
        let _ = reader_thread.join();
    }
    // The session stays with the job until the Play ends (a restart adds to it): see finish_session.
    let mut locked = job.lock().unwrap();
    if let Some(summary) = locked.play.summary() {
        locked.state.log.push(summary);
    }
    drop(locked);
    let status = status?;
    if status.success() {
        return Ok(());
    }
    // A build that fails because the project uses Windows-only libraries says so in the
    // log, where the player reads why it failed.
    let mut locked = job.lock().unwrap();
    let recent: Vec<String> = locked
        .state
        .log
        .iter()
        .rev()
        .take(HINT_LOG_LINES)
        .cloned()
        .collect();
    if let Some(hint) = windows_only_hint(&recent, cfg!(windows)) {
        locked.state.log.push(hint.to_string());
    }
    drop(locked);
    Err(failed(job, command.get_program(), &status, &processes))
}

/// [`ended_with`] for a program that failed, after Windows' own note of the fault when the exit
/// code is a stop the program did not choose and Windows noted one of its `processes`.
fn failed(
    job: &Mutex<Job>,
    program: &std::ffi::OsStr,
    status: &std::process::ExitStatus,
    processes: &[u32],
) -> String {
    let unchosen = status
        .code()
        .is_some_and(|code| crate::fix::diagnose::exit_code::is_unchosen_stop(code as u32));
    if let Some(note) = unchosen
        .then(|| crate::platform::fault_event(processes))
        .flatten()
    {
        job.lock().unwrap().state.log.push(note.line());
    }
    ended_with(job, program, status)
}

/// What a job's failed `program`, which ended with `status`, is told as. A Play's page shows it, so there it
/// names the game and not the program that starts it. The exit code's finding reads this line as well
/// (fix/diagnose/exit_code.rs).
fn ended_with(
    job: &Mutex<Job>,
    program: &std::ffi::OsStr,
    status: &impl std::fmt::Display,
) -> String {
    if job.lock().unwrap().play.session.is_some() {
        msg!("The game ended with {status}")
    } else {
        format!("{program:?} ended with {status}")
    }
}

/// The server the game was on hears at once how it ended.
fn tell_server(job: &Job, status: Option<std::process::ExitStatus>, by_launcher: bool) {
    if let Some(online) = &job.play.online {
        let code = status.and_then(|status| status.code()).map(i64::from);
        let stopped = job.process.stopped || by_launcher;
        online.control.game_ended(code, stopped);
    }
}

/// Starts `command`'s program as administrator, after Windows asks the player (it refused a plain
/// start with "requires elevation"), and waits for it. Its output does not reach the log.
pub(crate) fn run_elevated(
    job: &Arc<Mutex<Job>>,
    command: &Command,
    spawned: impl FnOnce(u32),
) -> Result<(), String> {
    let name = Path::new(command.get_program())
        .file_name()
        .unwrap_or(command.get_program())
        .to_string_lossy()
        .into_owned();
    job.lock().unwrap().state.log.push(format!(
        "{name} asks for administrator rights: starting it through Windows' administrator prompt. Its output is not shown here."
    ));
    let mut started = None;
    let status = crate::platform::run_elevated(command, |pid| {
        started = Some(pid);
        spawned(pid);
    })
        .map_err(|error| format!("could not start {name} as administrator: {error}"))?
        .ok_or_else(|| {
            msg!("{name} needs administrator rights, and Windows' prompt was answered No, so it was not started. Press Play again and choose Yes to start it.")
        })?;
    {
        let mut locked = job.lock().unwrap();
        let by_launcher = std::mem::take(&mut locked.process.ended_by_launcher);
        locked
            .play
            .ended(Some(status), by_launcher, Default::default());
        if let Some(summary) = locked.play.summary() {
            locked.state.log.push(summary);
        }
    }
    if status.success() {
        Ok(())
    } else {
        Err(failed(job, name.as_ref(), &status, started.as_slice()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_that_ended_is_named_as_the_game_and_its_code_is_still_found() {
        const FAULT: &str = "exit code: 0xc0000005";
        let job = Mutex::new(Job::default());
        assert_eq!(
            ended_with(&job, "git".as_ref(), &FAULT),
            format!("\"git\" ended with {FAULT}")
        );
        let history = crate::bench::play_stats::History::default();
        job.lock().unwrap().play.session = Some(history.start("test".into()));
        let page = ended_with(&job, "powershell.exe".as_ref(), &FAULT);
        assert_eq!(page, format!("The game ended with {FAULT}"));
        let code = crate::fix::diagnose::exit_code::exit_code(&page);
        assert_eq!(code, Some(0xc000_0005));
    }
}
