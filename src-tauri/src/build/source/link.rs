// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Installing from a download link: a program, or a ZIP of source that goes on to the build.

use crate::app::run::stage;
use crate::app::Job;
use crate::build::output::cargo_workspace;
use crate::build::source::from_release::install_file;
use crate::build::uninstall::remove_tree_forcibly;
use crate::core::dirs::repo_dir;
use crate::core::dirs::target_dir;
use crate::core::notify::Ctx;
use crate::play::plan::Launch;
use crate::projects::installed::archive_hash_file;
use crate::projects::installed::rust_install_file;
use crate::projects::Project;
use std::sync::Arc;
use std::sync::Mutex;
/// Whether `project` installs from a download link (download.rs) rather than a Git clone: added
/// from Add a build as one, installed from one before, or a list link to a file.
pub(crate) fn is_download(project: &Project) -> bool {
    project.download.is_some()
        || crate::build::release::read(&target_dir(&project.repo))
            .is_some_and(|r| r.source.is_some())
        || (project.repo.contains("://")
            && crate::net::download::looks_like_download(&project.repo))
}

/// Installs `project` from its download link: asks the link for its files, takes the one chosen in
/// Add a build (or the one for this PC's card), downloads and checks it, and installs it as a
/// release's file. A ZIP of source is moved to the project's folder and its version returned,
/// for the build that follows; a program or setup is installed, and None returned.
pub(crate) fn install_from_download(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    updating: bool,
    launch: &Launch,
) -> Result<Option<String>, String> {
    stage(job, ctx, msg_str!("Looking at the download link"));
    let saved = project.download.as_deref().filter(|file| !file.is_empty());
    let vendor = crate::net::download::Vendor::from_word(launch.gpu_vendor);
    let offer = match crate::net::download::probe(
        &project.repo,
        vendor,
        launch.hardware.os_build,
        saved.is_none(),
    )? {
        crate::net::download::Probed::Download(offer) => offer,
        crate::net::download::Probed::Git => {
            return Err(
                "This link is a Git repository, not a download. Remove it and add it again.".into(),
            )
        }
    };
    let file = match crate::net::download::pick(&offer, saved) {
        Some(file) if file.leans.is_some() && file.leans != vendor => {
            job.lock().unwrap().state.log.push(format!(
                "{} looks made for {:?} cards, not this PC's card.",
                file.name,
                file.leans.expect("checked")
            ));
            file.clone()
        }
        Some(file) => file.clone(),
        None if saved.is_some() => {
            return Err(msg_str!("That file is not offered at the link any more.").into())
        }
        None => {
            let names: Vec<&str> = offer.files.iter().map(|f| f.name.as_str()).collect();
            job.lock()
                .unwrap()
                .state
                .log
                .push(format!("The link offers: {}", names.join(", ")));
            return Err(msg_str!(
                "The link offers several files, and none clearly fits this PC's graphics card. Add it again from Add a build and choose one."
            )
            .into());
        }
    };
    job.lock().unwrap().state.log.push(format!(
        "Installing {} from {}: {}{}.",
        project.name,
        offer.host,
        file.name,
        file.version
            .as_deref()
            .map(|v| format!(" ({v})"))
            .unwrap_or_default()
    ));
    let target = target_dir(&project.repo);
    let downloads = target.join(crate::build::release::FOLDER).join("download");
    std::fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
    if let (Some(size), Some(free)) = (file.size, crate::platform::free_bytes(&downloads)) {
        // Room for the download and what is made of it: a ZIP also needs room for what it
        // unpacks to.
        const ZIP_ROOM: u64 = 3;
        const FILE_ROOM: u64 = 2;
        /// Bytes in a gigabyte (GB), as the message counts them.
        const BYTES_PER_GB: f64 = 1e9;
        let need = if file.format == crate::net::download::Format::Zip {
            size * ZIP_ROOM
        } else {
            size * FILE_ROOM
        };
        if free < need {
            let (need, free) = (
                format!("{:.1}", need as f64 / BYTES_PER_GB),
                format!("{:.1}", free as f64 / BYTES_PER_GB),
            );
            return Err(msg!(
                "There is not enough free disk space for the download: it needs {need} GB and {free} GB is free."
            ));
        }
    }
    let path = downloads.join(&file.name);
    stage(job, ctx, msg_str!("Downloading the file"));
    let hex = crate::net::download::fetch(&file, &path, &|line| {
        job.lock().unwrap().state.log.push(line);
        ctx.request_repaint();
    })?;
    job.lock().unwrap().state.log.push(format!(
        "Downloaded {} (SHA-256 {hex}{}).",
        file.name,
        if file.sha256.is_some() {
            ", as the link gives"
        } else {
            ""
        }
    ));
    // The file's hash is the build's identity, as for an imported ZIP.
    if let Err(error) = std::fs::write(archive_hash_file(&project.repo), &hex) {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not record the download's hash: {error}"));
    }
    let mut kind = file.format.kind();
    if kind == crate::build::release::Kind::Program
        && crate::build::release::setup_maker_of(&path).is_some()
    {
        kind = crate::build::release::Kind::Setup;
    }
    let tag = crate::net::download::tag_of(&file).unwrap_or_else(|| hex[..12].to_owned());
    let source = crate::net::download::Source {
        link: project.repo.clone(),
        host: offer.host.clone(),
        file: file.name.clone(),
        key: file.key.clone(),
        sha256: Some(hex),
    };
    if kind == crate::build::release::Kind::Zip {
        stage(job, ctx, msg_str!("Unpacking the download"));
    }
    let installed = install_file(
        job,
        ctx,
        project,
        updating,
        &path,
        (&file.name, &file.url),
        kind,
        &tag,
        Some(source.clone()),
    )?;
    if kind == crate::build::release::Kind::Zip {
        // Unpacked: the ZIP itself is not needed again.
        let _ = std::fs::remove_file(&path);
    }
    if installed {
        return Ok(None);
    }
    // Source: it moves to the project's folder and is built there, as a repo is.
    let app = target.join(crate::build::release::FOLDER).join("app");
    if cargo_workspace(&app).is_err() {
        let _ = std::fs::remove_dir_all(&app);
        return Err(msg_str!(
            "The download holds no program, and no source the launcher can build."
        )
        .into());
    }
    let dir = repo_dir(&project.repo);
    if dir.exists() {
        remove_tree_forcibly(&dir, &|line| job.lock().unwrap().state.log.push(line))?;
    }
    std::fs::rename(&app, &dir).map_err(|error| error.to_string())?;
    // A program recorded before (an earlier version's) is not the one the build makes.
    let _ = std::fs::remove_file(rust_install_file(&project.repo));
    crate::build::release::write(
        &target,
        &crate::build::release::Record {
            tag: tag.clone(),
            asset: file.name.clone(),
            kind: crate::build::release::Kind::Source,
            source: Some(source),
        },
    )?;
    job.lock()
        .unwrap()
        .state
        .log
        .push("The download is source: building it.".to_owned());
    Ok(Some(tag))
}
