// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The download of the launcher's own update.

use std::fs;
use std::io::Read;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use serde::Deserialize;

use super::{
    agent, confirm, size_accepted, DownloadedUpdate, Progress, Release, State, ASSET, MAX_ANSWER,
    UPDATE_FILE_HTTP,
};
use crate::core::notify::Ctx;
use crate::net::transfer::{self, Miss, Source};

/// The window hears of a download's progress this many times (about every 1%).
const PROGRESS_STEPS: u64 = 100;

#[derive(Deserialize)]
struct Link {
    url: String,
}

/// The launcher's file on the portal. A link to it (to storage, or on a development portal a path
/// on it) works for minutes, so each connection asks for its own.
struct File {
    id: String,
}

impl Source for File {
    fn open(&self, from: u64) -> Result<ureq::Response, Miss> {
        let portal = crate::core::brand::portal_url();
        let explain = |error: ureq::Error| match error {
            ureq::Error::Status(status, _) => {
                msg!("The portal answered the update check with an error (HTTP {status}).")
            }
            error => error.to_string(),
        };
        let ask = |agent: ureq::Agent, url: &str, from: u64| {
            transfer::get(&agent, url, from).map_err(|error| transfer::miss_of(error, explain))
        };
        let answer = ask(
            agent(),
            &format!("{portal}/api/v1/downloads/{}", self.id),
            0,
        )?;
        let link = serde_json::from_reader::<_, Link>(answer.into_reader().take(MAX_ANSWER))
            .map_err(|_| {
                Miss::Away(msg_str!("The portal’s download link could not be read.").into())
            })?
            .url;
        let url = if link.starts_with('/') {
            format!("{portal}{link}")
        } else {
            link
        };
        ask(UPDATE_FILE_HTTP.agent(), &url, from)
    }
}

/// Downloads the release's file for this system. It goes on where it stopped, for as long as the
/// launcher runs and at its next start.
pub(super) fn release(
    release: &Release,
    progress: &Arc<Progress>,
    ctx: &Ctx,
) -> Result<State, String> {
    if !size_accepted(release.size) {
        return Err(msg_str!("The download size is outside the supported limit.").into());
    }
    progress.total.store(release.size, Ordering::Relaxed);
    let executable = crate::core::dirs::default_workspace()
        .join("updates")
        .join(&release.tag_name)
        .join(ASSET);
    let wanted = transfer::Wanted {
        name: ASSET,
        size: Some(release.size),
        max: release.size,
        sha256: Some(&release.sha256),
    };
    let source = Arc::new(File {
        id: release.id.clone(),
    });
    let step = (release.size / PROGRESS_STEPS).max(1);
    let told = std::cell::Cell::new(0);
    transfer::hooked(waiting(progress, ctx), || {
        transfer::fetch(&wanted, &executable, source, &|got, _| {
            progress.got.store(got, Ordering::Relaxed);
            // The window hears of it about every 1%, not for every chunk.
            if got / step != told.replace(got / step) {
                ctx.request_repaint();
            }
        })
    })?;
    confirm::confirm(release).inspect_err(|_| {
        let _ = fs::remove_file(&executable);
    })?;
    Ok(State::Downloaded(DownloadedUpdate {
        path: executable,
        size: release.size,
        digest: release.sha256.clone(),
    }))
}

/// The window hears when the download waits for the connection, which it does without an end.
fn waiting(progress: &Arc<Progress>, ctx: &Ctx) -> transfer::Hooks {
    let (progress, ctx) = (progress.clone(), ctx.clone());
    transfer::Hooks {
        waits: Box::new(move |why| {
            let mut waits = progress.waits.lock().unwrap_or_else(|e| e.into_inner());
            if waits.as_deref() != why {
                *waits = why.map(str::to_owned);
                drop(waits);
                ctx.request_repaint();
            }
        }),
        patience: None,
        ..transfer::Hooks::default()
    }
}
