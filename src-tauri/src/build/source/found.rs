// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Updating a build found on this PC where it is, from its release.

use crate::app::run::stage;
use crate::app::Job;
use crate::build::source::from_release::release_for;
use crate::core::dirs::target_dir;
use crate::core::notify::Ctx;
use crate::play::plan::Launch;
use crate::projects::Project;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
/// Updates a build found on this PC (found_programs) where it is, from its repo's latest
/// release: downloads the release's ZIP into the launcher's own folder, checks it, and unpacks
/// it over the build's folder (found_update.rs), deleting nothing there.
pub(crate) fn update_found(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    exe: &Path,
    launch: &Launch,
) -> Result<(), String> {
    let say = |line: String| job.lock().unwrap().state.log.push(line);
    let folder = exe
        .parent()
        .ok_or_else(|| format!("{} is not in a folder", exe.display()))?
        .to_path_buf();
    if crate::platform::programs_running_under(&folder) {
        return Err(msg_str!("Close the game first: the build found on this PC is running, and its files cannot be replaced while it runs.").into());
    }
    stage(job, ctx, msg_str!("Updating the build found on this PC"));
    let installed = crate::projects::found_update::version_of(exe);
    let (found, asset, kind) = release_for(job, project, launch)?.ok_or_else(|| {
        String::from(msg_str!("Its latest release has no download for this PC, so the build found on this PC was not updated."))
    })?;
    if kind != crate::build::release::Kind::Zip {
        return Err(msg_str!("Its latest release is not a ZIP, so it cannot be unpacked over the build found on this PC. Download it from the release page instead.").into());
    }
    say(format!(
        "Updating the build in its own folder from {} to release {}: {}.",
        installed.as_deref().unwrap_or("an unknown version"),
        found.tag,
        asset.name
    ));
    let downloads = target_dir(&project.repo)
        .join(crate::build::release::FOLDER)
        .join("download");
    std::fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
    let file = downloads.join(&asset.name);
    stage(job, ctx, msg_str!("Downloading the project's release"));
    crate::build::release::download(&asset, &file, &|line| {
        job.lock().unwrap().state.log.push(line);
        ctx.request_repaint();
    })?;
    // The release's own checksums, when it lists them, as well as GitHub's.
    let sums = found.assets.iter().find(|asset| {
        let name = asset.name.to_ascii_lowercase();
        name.starts_with("sha256sums") || name == "checksums.txt"
    });
    if let Some(sums) = sums {
        let list = downloads.join(&sums.name);
        crate::build::release::download(sums, &list, &|_| {})?;
        let text = std::fs::read_to_string(&list).unwrap_or_default();
        let hex = crate::projects::found_update::sha256_of(&file)?;
        match crate::projects::found_update::sums_agree(&text, &asset.name, &hex) {
            Some(true) => say(format!(
                "{} matches the release's {}.",
                asset.name, sums.name
            )),
            Some(false) => {
                let _ = std::fs::remove_file(&file);
                return Err(format!(
                    "The download does not match the release's {}: nothing was changed.",
                    sums.name
                ));
            }
            None => say(format!("{} does not list {}.", sums.name, asset.name)),
        }
        let _ = std::fs::remove_file(&list);
    }
    // Checked again just before the files change.
    if crate::platform::programs_running_under(&folder) {
        return Err(msg_str!("Close the game first: the build found on this PC is running, and its files cannot be replaced while it runs.").into());
    }
    stage(job, ctx, msg_str!("Updating the build found on this PC"));
    let program = exe
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let backup = crate::projects::found_update::backup_dir(
        &folder,
        &crate::projects::found_update::stamp_now(),
    );
    let placed = crate::projects::found_update::extract_over(&file, &folder, &program, &backup);
    let _ = std::fs::remove_file(&file);
    let placed = placed?;
    say(format!(
        "Wrote {} files of release {}; kept {} of the player's files as they were.",
        placed.written,
        found.tag,
        placed.kept.len()
    ));
    if !placed.backed_up.is_empty() {
        say(format!(
            "Copied {} before replacing them to {}.",
            placed.backed_up.join(", "),
            backup.display()
        ));
    }
    if let Some(now) = crate::projects::found_update::version_of(exe) {
        say(format!("The build now says it is version {now}."));
    }
    Ok(())
}
