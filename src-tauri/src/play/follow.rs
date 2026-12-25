// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Following the game while it runs: its log, the F1 menu's restart, the in-game bar, the quit
//! hotkey and the pad bridge.

use crate::api::actions;
use crate::app::job::Job;
use crate::app::run::run_with;
use crate::app::run::stage;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::play::env::f1_menu_text;
use crate::play::plan::Launch;
use crate::play::switches::set_streamline_switches;
use crate::projects::installed::built_file;
use crate::projects::Project;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;

/// How often the watcher looks at the F1 menu's file, in milliseconds.
const MENU_CHECK_MS: u64 = 500;
/// How long the game gets to finish writing the F1 menu's file before it is read again, in
/// milliseconds.
const MENU_SETTLE_MS: u64 = 1500;
/// The most game log lines the job keeps; past it, it is cut to [`LOG_KEEP_AFTER_TRIM`].
const LOG_KEEP_LINES: usize = 4000;
/// The game log lines left after a cut.
const LOG_KEEP_AFTER_TRIM: usize = 3000;

/// Runs the game. When the F1 menu saves a choice that applies at the next Play, the game is
/// closed (it saves first) and started again, so the player does not have to restart it.
/// At most a few restarts in one Play. Each start gets the menu's current Streamline switches.
pub(crate) fn run_until_f1_restart(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    command: &mut Command,
    launch: &Launch,
    spawned: impl Fn(u32),
) -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    /// The most restarts for the F1 menu in one Play.
    const RESTARTS_AT_MOST: u32 = 3;
    let mut restarts = 0;
    let mut set_here: Vec<String> = Vec::new();
    loop {
        let menu = f1_menu_text();
        let before = menu.clone();
        for name in set_here.drain(..) {
            command.env_remove(name);
        }
        set_here = set_streamline_switches(command, job, launch, menu.as_deref().unwrap_or(""));
        let finished = Arc::new(AtomicBool::new(false));
        let changed = Arc::new(AtomicBool::new(false));
        let watcher = {
            let (job, finished, changed) = (job.clone(), finished.clone(), changed.clone());
            std::thread::spawn(move || {
                while !finished.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(MENU_CHECK_MS));
                    let pid = job.lock().unwrap().process.pid;
                    if let Some(pid) = pid {
                        if f1_menu_text() != before {
                            // Give the game time to finish writing the file, and check it still differs.
                            std::thread::sleep(std::time::Duration::from_millis(MENU_SETTLE_MS));
                            if finished.load(Ordering::Relaxed) || f1_menu_text() == before {
                                continue;
                            }
                            changed.store(true, Ordering::Relaxed);
                            job.lock().unwrap().process.ended_by_launcher = true;
                            crate::platform::stop_program(pid);
                            break;
                        }
                    }
                }
            })
        };
        let result = run_with(job, ctx, command, &spawned);
        // The process has exited: no pid is left for the watcher to end.
        job.lock().unwrap().process.pid = None;
        finished.store(true, Ordering::Relaxed);
        let _ = watcher.join();
        // The exit was classified when the process ended (run_with_output). A mark the watcher
        // set after that (the game had already closed by itself) belongs to no start: it must not
        // make the next start's exit look like the launcher's.
        job.lock().unwrap().process.ended_by_launcher = false;
        let stopped = job.lock().unwrap().process.stopped;
        if !changed.load(Ordering::Relaxed) {
            return result;
        }
        // The launcher closed the game for the F1 menu: that is not a crash, so nothing is reported for it.
        if stopped || restarts >= RESTARTS_AT_MOST {
            return Ok(());
        }
        restarts += 1;
        // The session goes on: the next start adds to this Play's record (record_play_spawn).
        stage(
            job,
            ctx,
            msg_str!("Restarting the game to apply the F1 menu's choice"),
        );
    }
}

/// Follows a file a program writes its output to (a channel build's `logs\play.log`) while it
/// runs: each new line goes to the job's log (for Fix and the problem report) and, during a
/// Play, to its session (frame-rate readings, play_stats.rs) and telemetry, as a line of the
/// program's own output does (`run_with_output`).
pub(crate) struct PlayLogFollower {
    done: Arc<std::sync::atomic::AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

impl PlayLogFollower {
    /// How often the file is looked at.
    const EVERY: std::time::Duration = std::time::Duration::from_millis(500);

    pub(crate) fn start(job: &Arc<Mutex<Job>>, ctx: &Ctx, path: PathBuf) -> Self {
        use std::sync::atomic::{AtomicBool, Ordering};
        let done = Arc::new(AtomicBool::new(false));
        let thread = {
            let (job, ctx, done) = (job.clone(), ctx.clone(), done.clone());
            std::thread::spawn(move || {
                let mut tail = LogTail::default();
                loop {
                    // Once the program ended, one more read for its last lines.
                    let last = done.load(Ordering::Relaxed);
                    let lines = tail.read(&path, last);
                    if !lines.is_empty() {
                        let mut guard = job.lock().unwrap();
                        let locked_job = &mut *guard;
                        for line in lines {
                            if let Some(session) = &locked_job.play.session {
                                session.observe(&line);
                                if let Some(telemetry) = locked_job.play.telemetry.as_mut() {
                                    telemetry.observe(&line);
                                }
                            }
                            locked_job.state.log.push(line);
                        }
                        if locked_job.state.log.len() > LOG_KEEP_LINES {
                            let extra = locked_job.state.log.len() - LOG_KEEP_AFTER_TRIM;
                            locked_job.state.log.drain(..extra);
                            locked_job.state.omitted_log_lines += extra;
                        }
                        drop(guard);
                        ctx.request_repaint();
                    }
                    if last {
                        break;
                    }
                    std::thread::sleep(Self::EVERY);
                }
            })
        };
        Self { done, thread }
    }

    /// The program ended: the file's last lines are read, then the following stops.
    pub(crate) fn finish(self) {
        self.done.store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = self.thread.join();
    }
}

/// The lines added to a file since it was last read. A file written anew (shorter than what was
/// read of it) is read from its start.
#[derive(Default)]
pub(crate) struct LogTail {
    at: u64,
    /// The start of a line not ended yet.
    partial: Vec<u8>,
}

impl LogTail {
    /// The most read at once, in bytes (8 MiB), so a huge file does not hold the job's lock long.
    const MOST: u64 = 8 << 20;

    /// The whole lines added to `path` since the last read, without their line endings; with
    /// `last`, also a final line without one.
    fn read(&mut self, path: &Path, last: bool) -> Vec<String> {
        use std::io::{Read, Seek, SeekFrom};
        let mut lines = Vec::new();
        if let Ok(mut file) = std::fs::File::open(path) {
            let len = file.metadata().map_or(0, |metadata| metadata.len());
            if len < self.at {
                self.at = 0;
                self.partial.clear();
            }
            if len > self.at && file.seek(SeekFrom::Start(self.at)).is_ok() {
                let mut buf = Vec::new();
                let read = (&mut file)
                    .take((len - self.at).min(Self::MOST))
                    .read_to_end(&mut buf)
                    .unwrap_or(0);
                self.at += read as u64;
                self.partial.extend_from_slice(&buf[..read]);
            }
            while let Some(end) = self.partial.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = self.partial.drain(..=end).collect();
                let text = String::from_utf8_lossy(&line);
                lines.push(text.trim_end_matches(['\r', '\n']).to_owned());
            }
        }
        if last && !self.partial.is_empty() {
            let text = String::from_utf8_lossy(&self.partial).into_owned();
            self.partial.clear();
            lines.push(text.trim_end_matches('\r').to_owned());
        }
        lines
    }
}

/// The in-game bar over the game just started (ingame_bar.rs), when the player turned it on.
/// `started`: when Play started it, kept across the F1 menu's restarts.
pub(crate) fn follow_with_bar(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    on: bool,
    pid: u32,
    started: u64,
) {
    if !on {
        return;
    }
    let built = std::fs::read_to_string(built_file(&project.repo)).ok();
    let build = crate::window::ingame_bar::build_label(built.as_deref());
    let job = job.clone();
    crate::window::ingame_bar::follow(pid, project.name.clone(), build, started, move || {
        job.lock().unwrap().process.pid == Some(pid)
    });
}

/// The quit hotkey (quit_hotkey.rs) for the game just started: pressed in its window, it
/// closes the game as Stop does. Watched until the game ends or an F1 restart starts another.
pub(crate) fn follow_quit_hotkey(
    job: &Arc<Mutex<Job>>,
    keys: crate::play::quit_hotkey::Setting,
    pid: u32,
) {
    crate::play::quit_hotkey::set_current(keys);
    let (running, log, stop) = (job.clone(), job.clone(), job.clone());
    crate::play::quit_hotkey::follow(
        pid,
        move || {
            let locked_job = running.lock().unwrap();
            locked_job.process.pid == Some(pid) && !locked_job.process.stopped
        },
        move |line| log.lock().unwrap().state.log.push(line),
        move |combo| {
            stop.lock()
                .unwrap()
                .state
                .log
                .push(format!("Closed with the quit hotkey ({combo})."));
            crate::window::ingame_bar::mark_stopping();
            actions::stop_play(&stop);
        },
    );
}

/// Puts the PS4/PS5 controller bridge beside the program about to start when the player
/// turned it on (pad_bridge.rs), every Play, so a project's update cannot lose it.
pub(crate) fn prepare_pad_bridge(job: &Arc<Mutex<Job>>, exe: &Path) {
    if let Some(line) = crate::play::pad_bridge::prepare(exe, &workspace()) {
        job.lock().unwrap().state.log.push(line);
    }
}

/// The player left their server and the game has closed: the launcher is what they look at next.
pub(crate) fn show_the_launcher() {
    crate::window::ingame_bar::show_after_the_game();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_followed_log_gives_each_line_once_and_starts_over_when_written_anew() {
        let dir = std::env::temp_dir().join(format!("vil-log-tail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("play.log");
        let mut tail = LogTail::default();
        // No file yet: launch.ps1 has not made it.
        assert!(tail.read(&path, false).is_empty());
        std::fs::write(&path, "game: x\r\n25.0 fps, 40.1 ms/frame\npart").unwrap();
        assert_eq!(
            tail.read(&path, false),
            ["game: x", "25.0 fps, 40.1 ms/frame"]
        );
        // The line is finished later; nothing is read twice.
        let mut more = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        std::io::Write::write_all(&mut more, b"ial line\n").unwrap();
        drop(more);
        assert_eq!(tail.read(&path, false), ["partial line"]);
        assert!(tail.read(&path, false).is_empty());
        // A new start writes the file anew; the last read takes a line without its ending.
        std::fs::write(&path, "new\nlast").unwrap();
        assert_eq!(tail.read(&path, false), ["new"]);
        assert_eq!(tail.read(&path, true), ["last"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
