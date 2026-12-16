// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A project the player can pick (Project) and what the lists say about it (Listing).

use crate::core::dirs::repo_dir;
use crate::projects::links::repo_link_parts;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// What the lists say about a project beyond the play data: its VIPortLive id (its page is
/// viportlive.com/projects/<id>), whether it was taken down (and why), its tier and activity,
/// and its page on actiVIty.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Listing {
    pub id: Option<String>,
    /// The build's page on actiVIty, when actiVIty lists it.
    #[serde(default)]
    pub url: Option<String>,
    /// What actiVIty says about the build beyond the play data, when it lists it.
    #[serde(default)]
    pub activity: Option<crate::projects::activity_api::BuildInfo>,
    pub nuked: Option<String>,
    /// A copy of the repository on another git host (the list's `mirror`), as a clone link.
    /// While the GitHub repo is gone, installs and updates come from it and the project is not
    /// marked down.
    #[serde(default)]
    pub mirror: Option<String>,
    pub tier: Option<String>,
    pub stars: Option<u64>,
    pub commits7d: Option<u64>,
}

/// A project the player can pick.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Project {
    #[serde(default)]
    pub listing: Listing,
    pub(crate) name: String,
    /// `owner/name` on GitHub.
    pub(crate) repo: String,
    pub(crate) branch: Option<String>,
    pub(crate) gpu: Vec<String>,
    pub(crate) fps: Option<f64>,
    pub(crate) render: Option<f64>,
    pub(crate) verified: bool,
    pub(crate) summary: String,
    pub(crate) custom: bool,
    /// A build already on this PC (not downloaded or built by the launcher).
    #[serde(default)]
    pub(crate) local_exe: Option<String>,
    #[serde(default)]
    pub(crate) archive_exe: Option<PathBuf>,
    /// Added from a download link (download.rs): the file chosen in Add a build (its manifest
    /// key or name), empty when the link's choice for this PC is taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) download: Option<String>,
    /// What works, from the tracker.
    #[serde(default)]
    pub(crate) highlights: Vec<String>,
    /// What still stops it, from the tracker.
    #[serde(default)]
    pub(crate) blockers: Vec<String>,
}

impl Project {
    pub(crate) fn is_git(&self) -> bool {
        self.local_exe.is_none() && self.archive_exe.is_none()
    }

    /// One of ROME VI's channels (`romevi://<channel>`): installed from its signed feed,
    /// never cloned or asked about with Git. Developer mode's custom build counts too: it is a
    /// channel's package, played the same way, from a folder the developer chose.
    pub(crate) fn is_channel(&self) -> bool {
        crate::online::channels::of(&self.repo).is_some()
            || crate::online::channels::is_custom(&self.repo)
    }

    /// A source tree imported from a ZIP: built in its folder, with no git remote.
    pub(crate) fn is_source_archive(&self) -> bool {
        self.repo.starts_with("archive://") && self.is_git()
    }

    pub(crate) fn archive_program(&self) -> Option<PathBuf> {
        self.archive_exe
            .as_ref()
            .map(|exe| repo_dir(&self.repo).join(exe))
    }

    /// Whether GitHub no longer has the repo: taken down, or only on a mirror now. Its releases
    /// are not looked for there.
    pub(crate) fn off_github(&self) -> bool {
        self.listing.nuked.is_some() || self.listing.mirror.is_some()
    }

    pub(crate) fn web_url(&self) -> String {
        if let Some(mirror) = &self.listing.mirror {
            return mirror.clone();
        }
        if self.repo.contains("://") {
            repo_link_parts(&self.repo).0.to_owned()
        } else {
            format!("https://github.com/{}", self.repo)
        }
    }

    pub(crate) fn clone_url(&self) -> String {
        if let Some(mirror) = &self.listing.mirror {
            return mirror.clone();
        }
        if self.repo.contains("://") {
            repo_link_parts(&self.repo).0.to_owned()
        } else {
            format!("https://github.com/{}.git", self.repo)
        }
    }

    /// The folder inside the repo the project lives in, for a link to one folder of a bigger repo.
    pub(crate) fn subdir(&self) -> Option<&str> {
        repo_link_parts(&self.repo).1
    }
}

#[cfg(test)]
pub(crate) fn test_project() -> Project {
    Project {
        listing: Listing::default(),
        name: "Test".into(),
        repo: "owner/test".into(),
        branch: None,
        gpu: Vec::new(),
        fps: None,
        render: None,
        verified: false,
        summary: String::new(),
        local_exe: None,
        archive_exe: None,
        download: None,
        custom: true,
        highlights: Vec::new(),
        blockers: Vec::new(),
    }
}
