// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a developer run and a test harness run keep with the job, and how a run starts: the
//! command saved as a script, a live log, the harness's watch.

use crate::app::Job;
use crate::core::dirs::workspace;
use crate::core::text::slug;
use crate::dev::harness_run::harness_of;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;

/// How often the harness's watch looks whether the run should stop.
const HARNESS_POLL: std::time::Duration = std::time::Duration::from_millis(250);
/// What a developer run and a test harness run keep with the job.
#[derive(Default)]
pub(crate) struct DevJob {
    /// A developer run (Kind::DevRun): run_with_output records its command and output.
    pub(crate) dev_run: bool,
    /// The developer run's live log file, while its program runs.
    pub(crate) dev_live: Option<crate::dev::run::LiveLog>,
    /// A test harness run (Kind::Harness): the scenario's watch over the game's own start.
    pub(crate) harness: Option<Arc<crate::dev::harness::Live>>,
    /// The last harness run's verdict, and its file once written.
    pub(crate) harness_verdict: Option<(crate::dev::harness::Verdict, Option<PathBuf>)>,
}

/// A developer run: the exact command (after the runner's wrap) as a script, and a live log.
pub(crate) fn begin_dev_run(job: &Arc<Mutex<Job>>, command: &Command) {
    let dev_run = {
        let locked = job.lock().unwrap();
        locked
            .dev
            .dev_run
            .then(|| (locked.state.repo.clone(), locked.process.through_runner))
    };
    let Some((Some(repo), through_runner)) = dev_run else {
        return;
    };
    let private = crate::fix::report::private_text(&workspace(), Vec::new());
    let files = crate::dev::run::begin(
        &workspace(),
        &slug(&repo),
        command,
        through_runner,
        &private,
    );
    let mut locked = job.lock().unwrap();
    match files {
        Ok(files) => {
            locked.state.log.push(format!(
                "Developer run: the output goes to {} as it comes; the command is saved as {} (and {}).",
                files.log.display(),
                files.script.display(),
                files.record.display()
            ));
            if let Some(harness) = harness_of(&locked) {
                harness.files(&files.log, &files.script);
            }
            locked.dev.dev_live = Some(files.live);
        }
        Err(error) => locked.state.log.push(format!(
            "Developer run: its files could not be written: {error}"
        )),
    }
}

/// A test harness run: the game's start is watched, and stopped when its scenario says. The
/// flag ends the watch.
pub(crate) fn watch_harness(
    job: &Arc<Mutex<Job>>,
    live: Arc<crate::dev::harness::Live>,
    pid: u32,
) -> (
    Arc<std::sync::atomic::AtomicBool>,
    std::thread::JoinHandle<()>,
) {
    use std::sync::atomic::{AtomicBool, Ordering};
    live.spawned();
    let done = Arc::new(AtomicBool::new(false));
    let job = job.clone();
    let thread = {
        let done = done.clone();
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                if let Some(stop) = live.should_stop() {
                    job.lock().unwrap().state.log.push(format!(
                        "Test harness: stopping the program ({}).",
                        match stop {
                            crate::dev::harness::Stop::Timeout => "its time is up",
                            crate::dev::harness::Stop::PassMarker => "a pass marker was seen",
                            crate::dev::harness::Stop::FailMarker => "a fail marker was seen",
                        }
                    ));
                    crate::platform::stop_program(pid);
                    break;
                }
                std::thread::sleep(HARNESS_POLL);
            }
        })
    };
    (done, thread)
}
