// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The project list: the sources of brand::PROJECT_SOURCES, the ROME VI channels and Developer
//! mode's own build.

use crate::projects::Listing;
use crate::projects::Project;
use std::path::Path;

/// The library: ROME VI's channels in order, each with what its feed offers now. Dev only in
/// Developer mode (`online::channels`).
pub(crate) fn fetch_projects(developer: bool) -> Result<Vec<Project>, String> {
    use crate::online::channels;
    let listed = channels::listed(developer);
    let lines: Vec<String> = std::thread::scope(|scope| {
        let asked: Vec<_> = listed
            .iter()
            .map(|&channel| scope.spawn(move || channels::status(channel)))
            .collect();
        asked
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|_| "the request stopped".to_owned())
            })
            .collect()
    });
    Ok(listed
        .into_iter()
        .zip(lines)
        .map(|(channel, line)| channel_project(channel, line))
        .collect())
}

/// Developer mode's own build, as the list shows it: the package in `dir`, played where it is
/// (its `local_exe`, so nothing installs, compiles or uninstalls it).
pub(crate) fn custom_build_project(dir: &Path) -> Project {
    let folder = dir.display();
    Project {
        listing: Listing::default(),
        name: msg_str!("Custom build").to_owned(),
        repo: crate::online::channels::CUSTOM.to_owned(),
        branch: None,
        gpu: Vec::new(),
        fps: None,
        render: None,
        verified: false,
        summary: msg!("Your own build, not an official one, played from {folder}."),
        custom: false,
        local_exe: Some(
            dir.join("bin")
                .join(format!("{}.exe", crate::online::client::PROGRAM))
                .display()
                .to_string(),
        ),
        archive_exe: None,
        download: None,
        highlights: Vec::new(),
        blockers: Vec::new(),
    }
}

pub(crate) fn channel_project(channel: crate::online::feed::Channel, line: String) -> Project {
    use crate::online::channels;
    Project {
        listing: Listing::default(),
        name: channels::name(channel).to_owned(),
        repo: channels::repo(channel),
        branch: None,
        gpu: Vec::new(),
        fps: None,
        render: None,
        verified: false,
        summary: format!("{} {line}", channels::purpose(channel)),
        custom: false,
        local_exe: None,
        archive_exe: None,
        download: None,
        highlights: Vec::new(),
        blockers: Vec::new(),
    }
}
