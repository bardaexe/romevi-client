// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Installing a channel's build: the channel's own package, downloaded and checked.

use crate::app::run::stage;
use crate::app::Job;
use crate::build::source::from_release::record_install;
use crate::build::source::{package_swap, player_files};
use crate::core::dirs::target_dir;
use crate::core::notify::Ctx;
use crate::net::release_manifest::Checked;
use crate::projects::installed::archive_hash_file;
use crate::projects::installed::build_version_file;
use crate::projects::installed::release_manifest_file;
use crate::projects::Project;
use crate::runtime::own_build;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
/// Installs a channel's newest game client from the portal (online::client): downloads the
/// package, checks it against the portal's size and SHA-256, and installs it as a release's ZIP,
/// with the version as what is installed (so a newer one on the portal is an update).
pub(crate) fn install_channel(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    updating: bool,
    channel: crate::online::feed::Channel,
) -> Result<(), String> {
    use crate::online::client;
    stage(job, ctx, msg_str!("Looking for the newest build"));
    let build = client::latest(channel)?.ok_or_else(|| {
        String::from(msg_str!("No game client is published on this channel yet."))
    })?;
    job.lock().unwrap().state.log.push(format!(
        "{} {}: {} ({} bytes).",
        project.name,
        build.version,
        client::FILE,
        build.size
    ));
    let downloads = target_dir(&project.repo)
        .join(crate::build::release::FOLDER)
        .join("download");
    std::fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
    let file = downloads.join(client::FILE);
    stage(job, ctx, msg_str!("Downloading the game client"));
    client::download(&build, &file, &|line| {
        job.lock().unwrap().state.log.push(line);
        ctx.request_repaint();
    })?;
    // A download that is not what its manifest says is not unpacked: the installed build stays.
    let checked = client::confirm(&build, channel).inspect_err(|_| {
        let _ = std::fs::remove_file(&file);
    })?;
    job.lock().unwrap().state.log.push(match &checked {
        Checked::Official(_) => "The download is an official build: its signature checks out.".into(),
        Checked::Unconfirmed(why) => format!(
            "The download can't be confirmed as an official build: {}. It matches the portal's SHA-256.",
            why.reason()
        ),
    });
    stage(job, ctx, msg_str!("Installing the game client"));
    let installed = put_in_place(job, project, updating, &file, &build.version);
    // The package is unpacked: its ZIP is not kept.
    let _ = std::fs::remove_file(&file);
    installed?;
    keep_manifest(job, project, &checked);
    // The package's SHA-256, checked against the portal's, is the build's identity
    // (session_record.rs), as an imported ZIP's is: its sessions can be shared.
    if let Err(error) = std::fs::write(archive_hash_file(&project.repo), &build.sha256) {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not record the package's hash: {error}"));
    }
    if let Err(error) = std::fs::write(build_version_file(&project.repo), &build.version) {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not record the version: {error}"));
    }
    Ok(())
}

/// The folder a channel's package is installed in, with the player's saves and settings.
pub(crate) fn package_folder(repo: &str) -> PathBuf {
    target_dir(repo)
        .join(crate::build::release::FOLDER)
        .join("app")
}

/// Puts the build `repo` right after a launcher that closed in the middle: an update that was cut
/// off is finished or undone, and what an uninstall set aside is the build's again if it is still
/// installed. An error means the build must not be played, changed or deleted now.
pub(crate) fn finish_interrupted(repo: &str, log: &dyn Fn(String)) -> Result<(), String> {
    let package = package_folder(repo);
    package_swap::finish(&package)?;
    if own_build::missing_from(&package).is_none() {
        player_files::bring_back(&player_files::aside_of(repo), &package, log);
    }
    Ok(())
}

/// The same for every channel, when the launcher opens. What cannot be done now is tried again
/// before the build is played.
pub(crate) fn finish_all_interrupted() {
    for channel in crate::online::feed::Channel::ALL {
        let _ = finish_interrupted(&crate::online::channels::repo(channel), &|_| {});
    }
}

/// Puts the package in `file` in place of the installed one, which keeps the player's files.
fn put_in_place(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    updating: bool,
    file: &Path,
    version: &str,
) -> Result<(), String> {
    let log = |line: String| job.lock().unwrap().state.log.push(line);
    let package = package_folder(&project.repo);
    // What runs from the folder now is closed, so its files can be replaced.
    if package.exists() {
        crate::platform::stop_programs_under(&package);
    }
    let unpacked = package_swap::replace(&package, &package_swap::Disk::REAL, |new| {
        crate::build::zip::extract(file, new, &[own_build::PROGRAM])
    })?;
    finish_interrupted(&project.repo, &log)?;
    let crate::build::zip::Extracted::Program(program) = unpacked else {
        return Err(msg!(
            "The downloaded build is incomplete: {missing} is missing.",
            missing = own_build::PROGRAM
        ));
    };
    let release = crate::build::release::Record {
        tag: version.to_owned(),
        asset: crate::online::client::FILE.to_owned(),
        kind: crate::build::release::Kind::Zip,
        source: None,
    };
    record_install(job, project, updating, &program, &release)
}

/// Keeps the signed manifest beside the build, for the check at each start
/// ([`crate::play::release_check`]); an earlier build's goes when this one has none.
fn keep_manifest(job: &Arc<Mutex<Job>>, project: &Project, checked: &Checked) {
    let file = release_manifest_file(&project.repo);
    let kept = match checked {
        Checked::Official(manifest) => std::fs::write(&file, manifest),
        Checked::Unconfirmed(_) if file.exists() => std::fs::remove_file(&file),
        Checked::Unconfirmed(_) => Ok(()),
    };
    if let Err(error) = kept {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not record the build's manifest: {error}"));
    }
}
