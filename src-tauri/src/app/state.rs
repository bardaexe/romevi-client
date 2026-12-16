// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's state: App.

use crate::app::autoplay;
use crate::app::bulk;
use crate::app::jobs::ProjectBuilds;
use crate::app::Job;
use crate::core::notify::Ctx;
use crate::play::OnlineServer;
use crate::projects::installed::RepoState;
use crate::projects::reported;
use crate::projects::Project;
use crate::settings::Saved;
use crate::updater;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Instant;
/// The project list as the background fetch leaves it: not yet, or the list or why not.
pub(crate) type ProjectsSlot = Arc<Mutex<Option<Result<Vec<Project>, String>>>>;

/// The drive search: not started, running, or its result.
pub(crate) type FindingSlot = Arc<Mutex<Option<Option<Result<String, String>>>>>;

pub(crate) struct App {
    pub(crate) saved: Saved,
    pub(crate) updater: updater::Updater,
    /// "Get NVIDIA's files": the background download and its last status.
    pub(crate) streamline: crate::streamline::Shared,
    /// ReShade on a larp build's Graphics tab (reshade.rs): the download and check that run.
    pub(crate) reshade: crate::reshade::Shared,
    pub(crate) projects: ProjectsSlot,
    pub(crate) job: Arc<Mutex<Job>>,
    pub(crate) builds: ProjectBuilds,
    pub(crate) next_generation: u64,
    /// The same job for several projects, one after another (bulk.rs).
    pub(crate) bulk: Option<bulk::Bulk>,
    pub(crate) files: Vec<(&'static str, bool)>,
    pub(crate) files_for: String,
    /// A new install folder waiting for "move the projects there?" (from, to).
    pub(crate) pending_move: Option<(PathBuf, PathBuf)>,
    /// The folder the files were checked in was empty.
    pub(crate) empty: bool,
    /// The game's drive is not connected (an external SSD that is unplugged).
    pub(crate) unplugged: bool,
    /// When the game files were last looked at.
    pub(crate) files_checked: Option<Instant>,
    /// Whether the kept installs were checked against the list that is loaded now.
    pub(crate) kept_synced: bool,
    /// The drive search: `None` idle, `Some(None)` searching, `Some(Some(r))` done.
    pub(crate) finding: FindingSlot,
    /// What is known about each project's install, by repo.
    pub(crate) repos: Arc<Mutex<std::collections::HashMap<String, RepoState>>>,
    /// When every installed project was last checked for updates.
    pub(crate) last_auto_check: Option<Instant>,
    pub(crate) started: Instant,
    /// Why the last drive search found no game.
    pub(crate) find_error: Option<String>,
    /// Says that something changed, so the window asks for a new snapshot.
    pub(crate) ctx: Ctx,
    /// Which projects are on disk, and when that was looked at.
    pub(crate) installed_cache: Arc<Mutex<std::collections::HashMap<String, (Instant, bool)>>>,
    /// The memory each project's text reports, with a hash of that text: read again only when it changes.
    pub(crate) reported_cache: Mutex<std::collections::HashMap<String, (u64, reported::Reported)>>,
    /// The player's PC, once it was looked at (in the background at start).
    pub(crate) system: Arc<Mutex<Option<crate::system::SystemInfo>>>,
    /// The system's languages in order of preference, as the window reported them.
    pub(crate) system_languages: Vec<String>,
    /// Projects whose download found the repository taken down this session (#282), by key.
    pub(crate) taken_down: std::collections::BTreeSet<String>,
    /// Play on open, for this start (autoplay.rs).
    pub(crate) autoplay: autoplay::Autoplay,
    /// The server Join asked for, taken by the Play it starts.
    pub(crate) join: Option<OnlineServer>,
    /// Developer mode's "Launch single-player" asked for the plain game, taken by the Play it
    /// starts.
    pub(crate) single_player: bool,
}
