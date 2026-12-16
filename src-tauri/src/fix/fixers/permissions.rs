// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixes of a build's files: macOS quarantine, the exec bit, and folder permissions.

use crate::build::uninstall::clear_read_only;
use crate::core::dirs::project_data;
use crate::fix::diagnose;
use crate::fix::fixers::cache::run_cache;
use crate::projects::Project;
use std::path::Path;
/// Ends every process whose program lives under `dir` (the game and the runner).
pub(crate) fn stop_programs_under(dir: &Path) {
    crate::platform::stop_programs_under(dir);
}

/// Clears macOS's quarantine flag from the build and checks it is gone.
pub(crate) fn fix_quarantine(exe: &Path) -> Result<String, String> {
    if !crate::platform::is_quarantined(exe) {
        return Ok(format!("{} is no longer in quarantine.", exe.display()));
    }
    crate::platform::clear_quarantine(exe);
    if crate::platform::is_quarantined(exe) {
        return Err(format!(
            "{} is still in quarantine. Allow it in System Settings > Privacy & Security, or run: xattr -dr com.apple.quarantine \"{}\"",
            exe.display(),
            exe.display()
        ));
    }
    Ok(format!(
        "Cleared the quarantine flag from {} and checked it.",
        exe.display()
    ))
}

/// Sets the execute bit on the build and checks the system sees it.
pub(crate) fn fix_exec_bit(exe: &Path) -> Result<String, String> {
    #[cfg(unix)]
    {
        crate::platform::make_executable(exe);
        use std::os::unix::fs::PermissionsExt;
        let mode = exe
            .metadata()
            .map_err(|error| error.to_string())?
            .permissions()
            .mode();
        if mode & 0o111 == 0 {
            return Err(format!(
                "{} still is not executable (mode {mode:o}).",
                exe.display()
            ));
        }
        Ok(format!(
            "Set the execute bit on {} and checked it.",
            exe.display()
        ))
    }
    #[cfg(not(unix))]
    {
        let _ = exe;
        Ok("The system has no execute bit.".into())
    }
}

/// Clears read-only flags and proves both folders can be written.
pub(crate) fn fix_permissions(project: &Project, game_dir: &Path) -> Result<String, String> {
    let data = project_data(&project.repo);
    let cache = run_cache(&project.repo, game_dir);
    clear_read_only(&data);
    clear_read_only(&cache);
    if !diagnose::writable(&data) {
        return Err(format!("{} is still not writable.", data.display()));
    }
    if !diagnose::writable(&cache) {
        return Err(format!("{} is still not writable.", cache.display()));
    }
    Ok(format!(
        "Cleared read-only flags and wrote a probe in {} and {}.",
        data.display(),
        cache.display()
    ))
}
