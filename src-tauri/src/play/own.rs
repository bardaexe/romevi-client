// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A project's own launcher: its name, finding it, and starting it (as administrator when it
//! asks).

use crate::app::job::Job;
use crate::app::run::stage;
use crate::core::dirs::target_dir;
use crate::core::notify::Ctx;
use crate::play::plan::project_exe;
use crate::projects::Project;
use serde::Serialize;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;
/// A project's own launcher: its name, and whether it is on this PC or comes with its release.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct OwnLauncher {
    pub name: String,
    pub ready: bool,
}

/// The name a launcher goes by: its file's name without the extension, and without what a
/// release adds after it (`XSEmuLauncher-windows.zip` is XSEmuLauncher).
pub(crate) fn launcher_name(file: &str) -> String {
    let stem = Path::new(file)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let cut = stem
        .find(['-', '_', ' '])
        .filter(|at| stem[..*at].to_ascii_lowercase().contains("launcher"));
    cut.map_or(stem.clone(), |at| stem[..at].to_owned())
}

/// The installed project's own launcher: on this PC, else in its latest release (not looked
/// for online when the project was taken down).
pub(crate) fn own_launcher_of(project: &Project) -> Option<OwnLauncher> {
    let target = target_dir(&project.repo);
    let play = project_exe(project).ok();
    if let Some(program) = crate::play::own_launcher::installed(&target, play.as_deref()) {
        let name = program.file_name()?.to_string_lossy().into_owned();
        return Some(OwnLauncher {
            name: launcher_name(&name),
            ready: true,
        });
    }
    if project.off_github() || project.local_exe.is_some() {
        return None;
    }
    let repo = crate::build::release::github_repo(&project.repo)?;
    let latest = crate::build::release::latest(&repo).ok().flatten()?;
    let installed_from = crate::build::release::read(&target).map(|record| record.asset);
    let asset = crate::play::own_launcher::in_release(&latest.assets, installed_from.as_deref())?;
    Some(OwnLauncher {
        name: launcher_name(&asset.name),
        ready: false,
    })
}

/// Opens the project's own launcher, fetching it from the latest release when it is not on
/// this PC or a newer one is out. It runs beside ROME VI; the job ends once it starts.
pub(crate) fn open_own_launcher(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
) -> Result<(), String> {
    let target = target_dir(&project.repo);
    let play = project_exe(project).ok();
    let say = |line: String| job.lock().unwrap().state.log.push(line);
    let mut program = crate::play::own_launcher::installed(&target, play.as_deref());
    let online = (!project.off_github() && project.local_exe.is_none())
        .then(|| crate::build::release::github_repo(&project.repo))
        .flatten();
    if let Some(repo) = online {
        match crate::build::release::latest(&repo) {
            Ok(Some(latest)) => {
                let installed_from =
                    crate::build::release::read(&target).map(|record| record.asset);
                let asset = crate::play::own_launcher::in_release(
                    &latest.assets,
                    installed_from.as_deref(),
                );
                // A launcher the project installed itself is used as it is; one fetched from
                // an older release is fetched again.
                let stale = crate::play::own_launcher::fetched_tag(&target)
                    .is_some_and(|tag| tag != latest.tag);
                if let Some(asset) = asset.filter(|_| program.is_none() || stale) {
                    stage(job, ctx, msg_str!("Downloading the project's own launcher"));
                    say(format!(
                        "Getting {} from release {}.",
                        asset.name, latest.tag
                    ));
                    let beside = play
                        .as_deref()
                        .and_then(Path::parent)
                        .map_or_else(|| target.clone(), Path::to_path_buf);
                    program = Some(crate::play::own_launcher::fetch(
                        asset,
                        &latest.tag,
                        &target,
                        &beside,
                        &say,
                    )?);
                }
            }
            Ok(None) => {}
            // Offline, or GitHub busy: a launcher already here still opens.
            Err(error) if program.is_some() => {
                say(format!("Could not look at its release: {error}"))
            }
            Err(error) => return Err(error),
        }
    }
    let program = program
        .ok_or_else(|| String::from(msg_str!("This project has no launcher of its own.")))?;
    stage(job, ctx, msg_str!("Opening the project's own launcher"));
    let (exe, dir) = crate::platform::program_for(&program);
    let mut command = Command::new(&exe);
    command.current_dir(dir.unwrap_or_else(|| {
        program
            .parent()
            .map_or_else(|| target.clone(), Path::to_path_buf)
    }));
    crate::play::runner::adapt(&mut command);
    say(format!("Opening {}.", program.display()));
    match command.spawn() {
        Ok(_) => Ok(()),
        // A launcher that asks for administrator rights goes through Windows' prompt.
        // The job waits for the player's answer, so a No is said, not silently dropped.
        Err(error) if crate::platform::needs_elevation(&error) => {
            say(format!(
                "{} asks for administrator rights: opening it through Windows' administrator prompt.",
                program.display()
            ));
            start_elevated_detached(command, launcher_name(&program.to_string_lossy()))
        }
        Err(error) => Err(format!("Could not open {}: {error}", program.display())),
    }
}

/// Starts `command`'s program as administrator, after Windows asks the player, and returns
/// once it started (it runs on beside ROME VI). Err with a plain message when the player
/// answered No, or Windows could not start it.
pub(crate) fn start_elevated_detached(command: Command, name: String) -> Result<(), String> {
    let (sender, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let started = sender.clone();
        let result = crate::platform::run_elevated(&command, move |_| {
            let _ = started.send(Ok(()));
        });
        let failed = match result {
            Ok(Some(_)) => return,
            Ok(None) => msg!("{name} needs administrator rights, and Windows' prompt was answered No, so it was not started. Open it again and choose Yes to start it."),
            Err(error) => format!("could not start {name} as administrator: {error}"),
        };
        let _ = sender.send(Err(failed));
    });
    // The first answer: started, or why not. A thread that ended without one started it.
    answer.recv().unwrap_or(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launcher_goes_by_its_own_name_without_what_the_release_adds() {
        assert_eq!(launcher_name("VesperLauncher.exe"), "VesperLauncher");
        assert_eq!(launcher_name("XSEmuLauncher-windows.zip"), "XSEmuLauncher");
        assert_eq!(launcher_name("XSEmuLauncher.exe"), "XSEmuLauncher");
        // A name whose first part is not the launcher keeps every part.
        assert_eq!(
            launcher_name("Open-Scarlett_Launcher.exe"),
            "Open-Scarlett_Launcher"
        );
    }
}
