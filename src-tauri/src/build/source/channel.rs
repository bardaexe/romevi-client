// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Installing a channel's build: the channel's own package, downloaded and checked.

use crate::app::run::stage;
use crate::app::Job;
use crate::build::source::from_release::install_file;
use crate::core::dirs::target_dir;
use crate::core::notify::Ctx;
use crate::net::release_manifest::Checked;
use crate::projects::installed::archive_hash_file;
use crate::projects::installed::build_version_file;
use crate::projects::installed::release_manifest_file;
use crate::projects::Project;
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
    let installed = install_file(
        job,
        ctx,
        project,
        updating,
        &file,
        (client::FILE, "the portal's Downloads"),
        crate::build::release::Kind::Zip,
        &build.version,
        None,
    );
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
