// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Downloads of an install, tried again after a network error, and a repository that is gone.

use crate::app::job::Job;
use crate::app::run::run_logged;
use crate::core::notify::Ctx;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;
/// How long a download waits before each new try after a passing network error.
pub(crate) const DOWNLOAD_RETRY_WAITS: [u64; 2] = [3, 10];

/// Runs the git download `make` builds, again after a pause (3 s, then 10 s) when it failed
/// on a passing network error: a busy server's 502/504, a reset connection (#191, #224).
/// `before_retry` clears what the failed try left. Other failures stop at once.
pub(crate) fn run_download(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    make: impl Fn() -> Command,
    before_retry: impl Fn(),
) -> Result<(), String> {
    run_download_with(job, ctx, make, before_retry, &DOWNLOAD_RETRY_WAITS)
}

/// [`run_download`] with its pauses (seconds) given: one more try than pauses.
pub(crate) fn run_download_with(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    make: impl Fn() -> Command,
    before_retry: impl Fn(),
    waits: &[u64],
) -> Result<(), String> {
    let mut tries = 0;
    loop {
        tries += 1;
        let (result, lines) = run_logged(job, ctx, &mut make());
        let error = match result {
            Ok(()) => return Ok(()),
            Err(_) if crate::build::tools::repository_gone(&lines).is_some() => {
                return Err(repository_gone_error(job, &lines))
            }
            // #360: git's own certificate list lacks the root of an antivirus or proxy that
            // inspects secure connections. Tried once more with the system's own store (Windows).
            Err(_) if crate::build::tools::certificate_problem(&lines) => {
                if crate::build::tools::use_system_certificates() {
                    job.lock().unwrap().state.log.push(
                        "Git could not check the server's certificate with its own certificate list; trying again with the system's certificate store.".to_owned(),
                    );
                    ctx.request_repaint();
                    before_retry();
                    tries -= 1;
                    continue;
                }
                return Err(msg_str!("The download failed because the connection's security certificate could not be checked. This usually means an antivirus, a firewall or a proxy (at work or school) checks secure connections. Turn off its HTTPS or SSL scanning for a moment, or use another network, then try again.").to_owned());
            }
            Err(error) if crate::build::tools::transient_network_error(&lines) => error,
            Err(error) => return Err(error),
        };
        let Some(wait) = waits.get(tries - 1).copied() else {
            return Err(msg!(
                "The download failed {tries} times because the server or the network did not answer ({error}). Check the internet connection, or try again in a few minutes: the site may be busy."
            ));
        };
        job.lock().unwrap().state.log.push(format!(
            "The download failed on a network error; trying again in {wait} s (try {} of {}).",
            tries + 1,
            waits.len() + 1
        ));
        ctx.request_repaint();
        before_retry();
        std::thread::sleep(std::time::Duration::from_secs(wait));
    }
}

/// The player's answer to a download whose repository is gone (#282), in place of git's
/// exit code. A takedown also marks the job's project taken down for this session, so the
/// list shows it as such and Install is not offered again.
pub(crate) fn repository_gone_error(job: &Arc<Mutex<Job>>, lines: &[String]) -> String {
    match crate::build::tools::repository_gone(lines) {
        Some(crate::build::tools::RepoGone::TakenDown) => {
            let mut j = job.lock().unwrap();
            let repo = j.state.repo.clone();
        j.set_taken_down(repo);
            crate::build::release::TAKEN_DOWN.into()
        }
        _ => msg!(
            "This project's repository is no longer available: the host says it was removed, made private or blocked, so it cannot be downloaded."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    #[test]
    fn a_download_after_a_network_error_is_tried_again_then_explained() {
        let job = Arc::new(Mutex::new(Job::default()));
        let ctx = Ctx::new(|| {});
        let tries = std::sync::atomic::AtomicUsize::new(0);
        // A command that prints a 504 and fails, as git does on a busy server (#191).
        let failing = || {
            tries.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut command = if cfg!(windows) {
                let mut command = Command::new("cmd");
                command.args([
                    "/C",
                    "echo fatal: The requested URL returned error: 504 1>&2 && exit 128",
                ]);
                command
            } else {
                let mut command = Command::new("sh");
                command.args([
                    "-c",
                    "echo 'fatal: The requested URL returned error: 504' >&2; exit 128",
                ]);
                command
            };
            command.stdin(Stdio::null());
            command
        };
        let started = Instant::now();
        let error = run_download_with(&job, &ctx, failing, || {}, &[0, 0]).unwrap_err();
        assert_eq!(tries.load(std::sync::atomic::Ordering::SeqCst), 3);
        assert!(error.contains("3 times"), "{error}");
        // With no pauses the three tries end well within this.
        const TRIES_TIMEOUT: Duration = Duration::from_secs(30);
        assert!(started.elapsed() < TRIES_TIMEOUT);
        // A lasting error is not tried again.
        let lasting = || {
            let mut command = if cfg!(windows) {
                let mut command = Command::new("cmd");
                command.args(["/C", "echo fatal: repository not found 1>&2 && exit 128"]);
                command
            } else {
                let mut command = Command::new("sh");
                command.args(["-c", "echo 'fatal: repository not found' >&2; exit 128"]);
                command
            };
            command.stdin(Stdio::null());
            command
        };
        let error = run_download_with(&job, &ctx, lasting, || {}, &[0, 0]).unwrap_err();
        assert!(!error.contains("times"), "{error}");
        assert!(error.contains("no longer available"), "{error}");
        assert!(job.lock().unwrap().taken_down().is_none());
        // A DMCA takedown (#282): told plainly, tried once, and the project marked taken down.
        job.lock().unwrap().state.repo = Some("owner/gone".into());
        let tries = std::sync::atomic::AtomicUsize::new(0);
        let dmca = || {
            tries.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut command = if cfg!(windows) {
                let mut command = Command::new("cmd");
                command.args([
                    "/C",
                    "echo remote: Repository unavailable due to DMCA takedown. 1>&2 && echo fatal: The requested URL returned error: 403 1>&2 && exit 128",
                ]);
                command
            } else {
                let mut command = Command::new("sh");
                command.args([
                    "-c",
                    "echo 'remote: Repository unavailable due to DMCA takedown.' >&2; echo 'fatal: The requested URL returned error: 403' >&2; exit 128",
                ]);
                command
            };
            command.stdin(Stdio::null());
            command
        };
        let error = run_download_with(&job, &ctx, dmca, || {}, &[0, 0]).unwrap_err();
        assert_eq!(tries.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(error, crate::build::release::TAKEN_DOWN);
        assert!(!error.contains("exit code"), "{error}");
        assert_eq!(
            job.lock().unwrap().taken_down().map(String::as_str),
            Some("owner/gone")
        );
    }

    #[test]
    fn a_certificate_git_cannot_check_is_tried_with_the_systems_store_then_explained() {
        // #360: "SSL certificate problem: unable to get local issuer certificate".
        let job = Arc::new(Mutex::new(Job::default()));
        let ctx = Ctx::new(|| {});
        let tries = std::sync::atomic::AtomicUsize::new(0);
        let failing = || {
            tries.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut command = if cfg!(windows) {
                let mut command = Command::new("cmd");
                command.args([
                    "/C",
                    "echo fatal: unable to access 'https://github.com/a/b.git/': SSL certificate problem: unable to get local issuer certificate 1>&2 && exit 128",
                ]);
                command
            } else {
                let mut command = Command::new("sh");
                command.args([
                    "-c",
                    "echo \"fatal: unable to access 'https://github.com/a/b.git/': SSL certificate problem: unable to get local issuer certificate\" >&2; exit 128",
                ]);
                command
            };
            command.stdin(Stdio::null());
            command
        };
        let error = run_download_with(&job, &ctx, failing, || {}, &[0, 0]).unwrap_err();
        // Once more with Windows' own store; not a network error, so not tried three times.
        let expected = if cfg!(windows) { 2 } else { 1 };
        assert_eq!(tries.load(std::sync::atomic::Ordering::SeqCst), expected);
        assert!(error.contains("security certificate"), "{error}");
        assert!(!error.contains("exit code"), "{error}");
        if cfg!(windows) {
            let args: Vec<_> = crate::build::tools::git()
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
            assert!(args
                .windows(2)
                .any(|w| w == ["-c", "http.sslBackend=schannel"]));
        }
    }
}
