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
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Instant;
/// The project list as the background fetch leaves it: not yet, or the list or why not.
pub(crate) type ProjectsSlot = Arc<Mutex<Option<Result<Vec<Project>, String>>>>;

/// The drive search: not started, running, or its result.
pub(crate) type FindingSlot = Arc<Mutex<Option<Option<Result<String, String>>>>>;

/// The launcher's state, in its parts. One `Mutex<App>` holds it (the window's and the CLI's).
///
/// Lock order, wherever more than one lock is held: the `App`, then a job (`jobs.job` or one of
/// `jobs.builds`), and only then the small shared slots (`library.projects`, `library.repos`,
/// `library.installed_cache`, `gamefiles.finding`, `services.system`, `services.streamline`,
/// `services.reshade`). A job's own thread takes its job's lock and those slots, never the
/// `App`'s, so a job cannot wait on the window.
pub(crate) struct App {
    /// The player's settings, and what the window said about the system.
    pub(crate) settings: AppSettings,
    /// The project list, what is known about each project's install, and its caches.
    pub(crate) library: Library,
    /// The game folder: its file check and the drive search.
    pub(crate) gamefiles: GameFiles,
    /// The jobs: the shared one, one per install, the bulk queue, and the wishes the next Play takes.
    pub(crate) jobs: Jobs,
    /// The background services: the launcher's own update, NVIDIA's files, ReShade, the PC.
    pub(crate) services: Services,
    pub(crate) started: Instant,
    /// Says that something changed, so the window asks for a new snapshot.
    pub(crate) ctx: Ctx,
    /// Without a window, beside a game another launcher started (`window/companion.rs`): nothing of
    /// the builds is looked at or changed.
    pub(crate) beside_a_game: bool,
    /// Where a game another launcher started plays.
    pub(crate) beside: crate::app::attached::Beside,
}

/// The player's settings, and what the window said about the system.
pub(crate) struct AppSettings {
    pub(crate) saved: Saved,
    /// The system's languages in order of preference, as the window reported them.
    pub(crate) system_languages: Vec<String>,
    /// A new install folder waiting for "move the projects there?" (from, to).
    pub(crate) pending_move: Option<(PathBuf, PathBuf)>,
}

/// The project list, what is known about each project's install, and its caches.
#[derive(Default)]
pub(crate) struct Library {
    pub(crate) projects: ProjectsSlot,
    /// What is known about each project's install, by repo.
    pub(crate) repos: Arc<Mutex<std::collections::HashMap<String, RepoState>>>,
    /// Which projects are on disk, and when that was looked at.
    pub(crate) installed_cache: Arc<Mutex<std::collections::HashMap<String, (Instant, bool)>>>,
    /// The memory each project's text reports, with a hash of that text: read again only when it changes.
    pub(crate) reported_cache: Mutex<std::collections::HashMap<String, (u64, reported::Reported)>>,
    /// Projects whose download found the repository taken down this session (#282), by key.
    pub(crate) taken_down: std::collections::BTreeSet<String>,
    /// Whether the kept installs were checked against the list that is loaded now.
    pub(crate) kept_synced: bool,
    /// When every installed project was last checked for updates.
    pub(crate) last_auto_check: Option<Instant>,
    /// How often each installed project's newest version was asked for again since then, by repo.
    pub(crate) asked_again: std::collections::HashMap<String, u32>,
    /// When an update of each ROME VI build last began by itself, by repo.
    pub(crate) auto_updated: std::collections::HashMap<String, Instant>,
}

/// The game folder: its file check and the drive search.
#[derive(Default)]
pub(crate) struct GameFiles {
    pub(crate) files: Vec<(&'static str, bool)>,
    pub(crate) files_for: String,
    /// The folder the files were checked in was empty.
    pub(crate) empty: bool,
    /// The game's drive is not connected (an external SSD that is unplugged).
    pub(crate) unplugged: bool,
    /// When the game files were last looked at.
    pub(crate) files_checked: Option<Instant>,
    /// The drive search: `None` idle, `Some(None)` searching, `Some(Some(r))` done.
    pub(crate) finding: FindingSlot,
    /// Why the last drive search found no game.
    pub(crate) find_error: Option<String>,
}

/// The jobs: the shared one, one per install, the bulk queue, and the wishes the next Play takes.
#[derive(Default)]
pub(crate) struct Jobs {
    pub(crate) job: Arc<Mutex<Job>>,
    pub(crate) builds: ProjectBuilds,
    pub(crate) next_generation: u64,
    /// The next start is an update that begins by itself, taken by the job it starts.
    pub(crate) automatic: bool,
    /// The same job for several projects, one after another (bulk.rs).
    pub(crate) bulk: Option<bulk::Bulk>,
    /// The server Join asked for, taken by the Play it starts.
    pub(crate) join: Option<OnlineServer>,
    /// Developer mode's "Launch single-player" asked for the plain game, taken by the Play it
    /// starts.
    pub(crate) single_player: bool,
    /// Play on open, for this start (autoplay.rs).
    pub(crate) autoplay: autoplay::Autoplay,
}

/// The background services: the launcher's own update, NVIDIA's files, ReShade, the PC.
#[derive(Default)]
pub(crate) struct Services {
    #[cfg(feature = "updater")]
    pub(crate) updater: crate::selfupdate::Updater,
    /// "Get NVIDIA's files": the background download and its last status.
    pub(crate) streamline: crate::play::streamline::Shared,
    /// ReShade on a larp build's Graphics tab (reshade.rs): the download and check that run.
    pub(crate) reshade: crate::mods::reshade::Shared,
    /// The player's PC, once it was looked at (in the background at start).
    pub(crate) system: Arc<Mutex<Option<crate::integrations::system::SystemInfo>>>,
}
