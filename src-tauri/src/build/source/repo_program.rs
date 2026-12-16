// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Installing the ready-made program a project's own files ship for this PC.

use crate::app::run::stage;
use crate::app::Job;
use crate::build::source::from_release::repo_name;
use crate::core::dirs::target_dir;
use crate::core::notify::Ctx;
use crate::core::text::slug;
use crate::platform::hide_window;
use crate::play::victory::is_victory_fork;
use crate::projects::installed::built_file;
use crate::projects::installed::record_rust_install;
use crate::projects::installed::RustInstall;
use crate::projects::Project;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
/// The ready-made program `project`'s checkout ships for this PC (release.rs), relative to `dir`.
pub(crate) fn repo_program(project: &Project, dir: &Path) -> Option<PathBuf> {
    let repo_name = repo_name(project);
    let pc = crate::build::release::Pc::this(None);
    crate::build::release::prebuilt_program(
        dir,
        &[repo_name.as_str(), project.name.as_str()],
        pc.os,
    )
}

/// Records `program`, a ready-made program in `project`'s checkout, as the one Play starts. It runs
/// from the checkout; the commit is recorded, so updates come from the repo as for a build.
pub(crate) fn install_repo_program(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    updating: bool,
    dir: &Path,
    program: &Path,
) -> Result<(), String> {
    stage(
        job,
        ctx,
        msg_str!("Installing the program in the project's files"),
    );
    let full = dir.join(program);
    job.lock().unwrap().state.log.push(format!(
        "Installing {} from the program in its repository: {}.",
        project.name,
        program.display()
    ));
    crate::platform::make_executable(&full);
    let target = target_dir(&project.repo);
    std::fs::create_dir_all(&target).map_err(|error| error.to_string())?;
    // Kept relative to the install folder (workspace/target/<slug> to workspace/repos/<slug>),
    // so the record holds when the player moves the install folder.
    let executable = Path::new("..")
        .join("..")
        .join("repos")
        .join(slug(&project.repo))
        .join(program);
    // A VIctory fork under its own name (RAZDA4A_XEN.exe) is played the VIctory way.
    let victory = crate::build::zip::is_victory(program) || is_victory_fork(&full);
    record_rust_install(
        &project.repo,
        &RustInstall {
            executable: Some(executable),
            victory,
        },
    )?;
    let commit = {
        let mut command = crate::build::tools::git();
        command.args(["rev-parse", "HEAD"]).current_dir(dir);
        hide_window(&mut command);
        command
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
            .unwrap_or_default()
    };
    crate::build::release::write(
        &target,
        &crate::build::release::Record {
            tag: commit.clone(),
            asset: program
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            kind: crate::build::release::Kind::Repo,
            source: None,
        },
    )?;
    let record = std::fs::write(built_file(&project.repo), &commit).and_then(|_| {
        crate::projects::build_activity::BuildActivity::record_build(&target, updating)
    });
    if let Err(error) = record {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not record the install: {error}"));
    }
    Ok(())
}
