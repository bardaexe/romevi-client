// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Play through Vice Mods VI: the modded saves kept apart and the launcher's profile restored.

use crate::app::job::Job;
use crate::core::dirs::project_state;
use crate::play::plan::project_exe;
use crate::projects::installed::vicemods_build_id;
use crate::projects::Project;
use crate::saves;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Instant;

/// The wait between two looks for the game's process, in milliseconds.
const POLL_MS: u64 = 500;
/// How long the app may take before the launcher asks whether it knows the build, in seconds.
const SETUP_CHECK_AFTER_SECS: u64 = 8;
/// How often it asks after that, in milliseconds.
const SETUP_CHECK_EVERY_MS: u128 = 4000;
/// The longest wait for the app to start the game, in seconds.
const START_WAIT_SECS: u64 = 300;

/// Play with a Vice Mods VI preset: the launcher profile beside the program (the save and cache
/// folders and the player's larp options from `command`, the command a clean Play would run), then
/// `vicemods://play` with the build and the preset. The app switches to the preset, puts its
/// mods in place and starts the build through its loader. The launcher then finds the game by
/// its program and follows it as its own: the in-game bar, the quit keys, Stop, the update lock.
pub(crate) fn play_through_vice_mods(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    exe: &Path,
    command: &Command,
    preset: &str,
    spawned: impl FnOnce(u32),
) -> Result<(), String> {
    use crate::mods::vicemods_bridge as bridge;
    let say = |line: String| job.lock().unwrap().state.log.push(line);
    if let Some(profile) = bridge::profile_from(command) {
        match bridge::write_profile(exe, &profile) {
            Ok(bridge::Written::At(path)) => {
                // Kept beside the build's state too, to put back after an update.
                let _ = std::fs::create_dir_all(project_state(&project.repo));
                let _ = std::fs::copy(
                    &path,
                    project_state(&project.repo).join(bridge::PROFILE_FILE),
                );
                say(format!("Wrote the launcher profile {}.", path.display()));
            }
            Ok(bridge::Written::Refused(why)) => {
                // vm6's loader refuses a profile whose folders go through a reparse point.
                let _ =
                    std::fs::remove_file(project_state(&project.repo).join(bridge::PROFILE_FILE));
                say(format!(
                    "No launcher profile: the launcher's save or cache folder is {}, which vm6's loader does not accept. Modded play keeps its own saves.",
                    match why {
                        bridge::OwnSaves::OneDrive => "in OneDrive",
                        bridge::OwnSaves::Link => "behind a junction or link",
                    }
                ));
            }
            Err(error) => say(format!("Could not write the launcher profile: {error}")),
        }
    }
    let link = bridge::play_link(&vicemods_build_id(&project.repo), Some(preset))?;
    say(format!(
        "Asking Vice Mods VI to start the build with preset {preset}: {link}"
    ));
    bridge::send(&link).map_err(|error| msg!("Could not reach Vice Mods VI: {error}"))?;
    // The app may ask the player first (the first time, or to sign in): up to five minutes.
    let started = Instant::now();
    let pid = loop {
        if job.lock().unwrap().process.stopped {
            return Err("stopped".into());
        }
        if let Some(pid) = crate::platform::pid_of_program(exe) {
            break pid;
        }
        // A build the app has not taken from the launcher's list (by its id) opens its Game
        // installs instead of the game: that is "not set up there yet", said at once.
        let waited = started.elapsed();
        if waited > std::time::Duration::from_secs(SETUP_CHECK_AFTER_SECS)
            && waited.as_millis() % SETUP_CHECK_EVERY_MS < u128::from(POLL_MS)
        {
            let id = vicemods_build_id(&project.repo);
            let known = crate::mods::vicemods_status::read()
                .is_none_or(|status| status.linked(&id).is_some());
            if !known {
                return Err(msg!(
                    "Vice Mods VI hasn't set up {build} yet. Set it up there, then press Play again.",
                    build = project.name.clone()
                ));
            }
        }
        if started.elapsed() > std::time::Duration::from_secs(START_WAIT_SECS) {
            return Err(msg!(
                "Vice Mods VI did not start the game. Open Vice Mods VI to see why, then press Play again."
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
    };
    say(format!("Vice Mods VI started the game (process {pid})."));
    spawned(pid);
    while crate::platform::process_alive(pid) && !job.lock().unwrap().process.stopped {
        std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
    }
    Ok(())
}

/// Copies the saves Vice Mods VI's larp loader keeps in the build's own folder
/// (`<program folder>\data`, until the loader takes the launcher profile) into the build's save
/// backups, where Restore offers them. Nothing for other builds or a folder with no save.
pub(crate) fn keep_modded_saves(job: &Arc<Mutex<Job>>, project: &Project) {
    let Ok(exe) = project_exe(project) else {
        return;
    };
    if project.local_exe.is_some()
        || !crate::runtime::mods::plays_with_mods(crate::mods::vicemods_bridge::runtime_of(
            &project.repo,
            &exe,
        ))
    {
        return;
    }
    let Some(data) = exe.parent().map(|dir| dir.join("data")) else {
        return;
    };
    let root = crate::saves::import::backup_root(&project.repo);
    let line = match saves::backup_from(&root, &data, "modded", None) {
        Ok(Some(id)) => format!(
            "Copied the modded saves in {} to the save backups ({id}).",
            data.display()
        ),
        Ok(None) => return,
        Err(error) => format!(
            "Could not copy the modded saves in {}: {error}",
            data.display()
        ),
    };
    job.lock().unwrap().state.log.push(line);
}

/// Puts the build's launcher profile back beside its program after an install or update
/// replaced the folder (the copy kept at the last modded Play). Nothing when there is none.
pub(crate) fn restore_launcher_profile(project: &Project) {
    let kept = project_state(&project.repo).join(crate::mods::vicemods_bridge::PROFILE_FILE);
    if let (true, Ok(exe)) = (kept.is_file(), project_exe(project)) {
        if let Some(dir) = crate::mods::vicemods_bridge::profile_root(&exe) {
            let _ = std::fs::copy(&kept, dir.join(crate::mods::vicemods_bridge::PROFILE_FILE));
        }
    }
}
