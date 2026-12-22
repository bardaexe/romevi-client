// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A project's ReShade: where its files go, where its presets are kept, and following it during a
//! Play.

use crate::app::Job;
use crate::core::dirs::target_dir;
use crate::play::plan::project_exe;
use crate::projects::Project;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
/// The folder ReShade goes in for `project` (reshade.rs): its program's, for a build started through
/// a launch profile (larp, which loads `dxgi.dll` from beside it), on Windows only. None for
/// every other build: VIctory is not known to load a `dxgi.dll` from beside its program.
pub(crate) fn reshade_dir(project: &Project) -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let exe = project_exe(project).ok()?;
    crate::play::profile::for_program(&exe)?;
    exe.parent().map(Path::to_path_buf)
}

/// The launcher's own folder for a build's ReShade: its record and a copy of every file it put
/// beside the program. Inside the build's target folder, so Uninstall takes it too.
pub(crate) fn reshade_store(repo: &str) -> PathBuf {
    target_dir(repo).join("reshade")
}

/// Before a channel build starts: its ReShade without depth access beside the anti-cheat, and as the
/// player had it otherwise (reshade_depth.rs).
pub(crate) fn depth_for_start(project: &Project, beside_anti_cheat: bool, say: &dyn Fn(String)) {
    let Some(dir) = reshade_dir(project) else {
        return;
    };
    let store = reshade_store(&project.repo);
    if let Some(line) = crate::mods::reshade_depth::before_start(&dir, &store, beside_anti_cheat) {
        say(line);
    }
}

/// After a job that may have replaced the program folder (an update, a reinstall, a restore),
/// and before Play: ReShade's files go back from the launcher's copy (reshade.rs, `follow`).
pub(crate) fn follow_reshade(job: &Arc<Mutex<Job>>, project: &Project) {
    let Some(dir) = reshade_dir(project) else {
        return;
    };
    if let Some(line) = crate::mods::reshade::follow(&dir, &reshade_store(&project.repo)) {
        job.lock().unwrap().state.log.push(line);
    }
}
