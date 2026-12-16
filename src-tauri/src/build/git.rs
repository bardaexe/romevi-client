// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Git steps of an install: stale locks, sparse checkout, submodules, the remote's head.

use crate::app::job::Job;
use crate::app::run::run;
use crate::app::run::stage;
use crate::build::download::run_download;
use crate::core::notify::Ctx;
use crate::platform::hide_window;
use crate::projects::Project;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
/// A commit's SHA-1 and SHA-256, written as hex, in characters.
const SHA1_HEX_LEN: usize = 40;
const SHA256_HEX_LEN: usize = 64;

/// The newest commit of `project`'s branch online (`git ls-remote`, no download).
pub(crate) fn remote_head(project: &Project) -> Option<String> {
    let url = project.clone_url();
    let mut command = crate::build::tools::git();
    command.args(["ls-remote", "--"]).arg(&url);
    match &project.branch {
        Some(branch) => command.arg(format!("refs/heads/{branch}")),
        None => command.arg("HEAD"),
    };
    hide_window(&mut command);
    let out = command.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_whitespace()
        .next()
        .filter(|hash| {
            matches!(hash.len(), SHA1_HEX_LEN | SHA256_HEX_LEN)
                && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .map(str::to_string)
}

/// Removes the lock files an ended git left in the project folder `dir` (#362, #372: an update
/// stopped part way left `shallow.lock`, and every later fetch refused with exit code 128).
pub(crate) fn clear_stale_git_locks(job: &Arc<Mutex<Job>>, dir: &Path) {
    let removed = crate::build::git_locks::clear_stale(dir);
    if !removed.is_empty() {
        job.lock().unwrap().state.log.push(format!(
            "Removed lock files a stopped git run left in the project folder: {}.",
            removed.join(", ")
        ));
    }
}

/// Checks out only `folder` (and the files at the repo's root) for a project that is one
/// folder of a bigger repo, so the build finds that folder's workspace one level down.
pub(crate) fn sparse_checkout(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    dir: &std::path::Path,
    folder: &str,
) -> Result<(), String> {
    run(
        job,
        ctx,
        crate::build::tools::git()
            .args(["sparse-checkout", "set", "--"])
            .arg(folder)
            .current_dir(dir),
    )
}

/// Fetches a project's git submodules (when it has a `.gitmodules`), shallowly, so the
/// build finds their sources. A plain clone or fetch leaves them empty.
pub(crate) fn init_submodules(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    dir: &std::path::Path,
) -> Result<(), String> {
    if !dir.join(".gitmodules").is_file() {
        return Ok(());
    }
    stage(job, ctx, "Downloading the project's submodules");
    run_download(
        job,
        ctx,
        || {
            let mut command = crate::build::tools::git();
            command
                .args([
                    "submodule",
                    "update",
                    "--init",
                    "--recursive",
                    "--progress",
                    "--depth",
                    "1",
                ])
                .current_dir(dir);
            command
        },
        || {},
    )
}
