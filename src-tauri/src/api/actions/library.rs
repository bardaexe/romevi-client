// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The list of builds: choosing, adding, favourites, notes, links and reports.

use crate::api::Outcome;
use crate::app::jobs::ProjectBuilds;
use crate::app::App;
use crate::app::Job;
use crate::app::Kind;
use crate::core::notify::Ctx;
use crate::core::text::project_key;
use crate::projects::installed::mark;
use crate::projects::links::parse_git_link;
use crate::projects::Project;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;

/// The highest of the library's GPU filters (0 is none).
pub(crate) const GPU_FILTER_MAX: usize = 2;
/// The highest of the library's sort orders: catalog, name, reported FPS, stars, recent
/// commits, personal FPS.
pub(crate) const LIST_SORT_MAX: usize = 5;
/// The highest of the library's tier filters: 0 all, 1 tracked, 2 watchlist.
pub(crate) const LIST_TIER_MAX: usize = 2;
/// The most memory, in GB, a player can say the PC has (RAM or video memory).
const SPEC_MAX_GB: f64 = 1024.0;
/// The most characters of a download's name kept for the player's own project.
const DOWNLOAD_NAME_MAX_CHARS: usize = 80;
/// How long Stop waits after the forced stop before it ends what runs in the runner.
const RUNNER_END_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// The list of builds: choosing, adding, favourites, notes, links and reports.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum LibraryAction {
    Select {
        repo: Option<String>,
    },
    RefreshProjects,
    ResetPersonalFps {
        repo: String,
    },
    SetIncludeExact60Fps {
        include: bool,
    },
    SetGpuFilter {
        value: usize,
    },
    SetListOptions {
        show_nuked: bool,
        sort: usize,
        tier: usize,
    },
    SetSpec {
        ram_gb: Option<f64>,
        vram_gb: Option<f64>,
    },
    CheckRepo {
        repo: String,
    },
    Later {
        repo: String,
        remote: String,
    },
    /// Developer mode's own build: the game client package folder to play (online::channels::CUSTOM),
    /// or none to take it off the list. The folder itself is left as it is.
    SetCustomBuild {
        path: Option<String>,
    },
    /// Adds a project to the favourites, or takes it off.
    SetFavorite {
        repo: String,
        on: bool,
    },
    /// The player trusts this project's author: asked once per project, before its first install.
    TrustProject {
        repo: String,
    },
    /// Add a build › Find builds on this PC: the builds of listed projects in `folder`
    /// (find_builds.rs), nothing changed.
    FindBuilds {
        folder: String,
    },
    /// Takes the matches the player confirmed in, where they are (find_actions.rs).
    AdoptBuilds {
        builds: Vec<crate::app::find_actions::Pick>,
    },
    Stop,
    RemoveCustom {
        repo: String,
    },
    AddRepoLink {
        link: String,
    },
    /// Adds a download link (download.rs) and installs it: `file` is the file chosen in the
    /// dialog (its manifest key or name), `name` the name the link gives.
    AddDownload {
        link: String,
        #[serde(default)]
        file: Option<String>,
        #[serde(default)]
        name: Option<String>,
    },
    ImportBuildZip {
        path: String,
    },
    DismissImportError,
    SetProjectNotes {
        repo: String,
        notes: String,
    },
}

impl App {
    pub(super) fn act_library(
        &mut self,
        action: LibraryAction,
        ctx: Ctx,
    ) -> Result<Outcome, String> {
        let value = match action {
            LibraryAction::Select { repo } => {
                self.settings.saved.selected = repo;
                Value::Null
            }
            LibraryAction::RefreshProjects => {
                self.refresh_projects(&ctx);
                Value::Null
            }
            LibraryAction::ResetPersonalFps { repo } => {
                self.project(&repo)?;
                self.settings
                    .saved
                    .play_stats
                    .reset_fps(&project_key(&repo));
                Value::Null
            }
            LibraryAction::SetIncludeExact60Fps { include } => {
                self.settings.saved.include_exact_60_fps = include;
                Value::Null
            }
            LibraryAction::SetGpuFilter { value } => {
                self.settings.saved.gpu_filter = value.min(GPU_FILTER_MAX);
                Value::Null
            }
            LibraryAction::SetListOptions {
                show_nuked,
                sort,
                tier,
            } => {
                self.settings.saved.show_nuked = show_nuked;
                self.settings.saved.list_sort = sort.min(LIST_SORT_MAX);
                self.settings.saved.list_tier = tier.min(LIST_TIER_MAX);
                Value::Null
            }
            LibraryAction::SetSpec { ram_gb, vram_gb } => {
                // Only plausible amounts are kept; anything else goes back to what the launcher found.
                let keep = |amount: Option<f64>| {
                    amount.filter(|size_gb| {
                        size_gb.is_finite() && *size_gb > 0.0 && *size_gb <= SPEC_MAX_GB
                    })
                };
                self.settings.saved.spec_ram_gb = keep(ram_gb);
                self.settings.saved.spec_vram_gb = keep(vram_gb);
                Value::Null
            }
            LibraryAction::CheckRepo { repo } => {
                let project = self.project(&repo)?;
                self.check_repo(&ctx, &project);
                Value::Null
            }
            LibraryAction::Later { repo, remote } => {
                self.settings.saved.later.retain(|(r, _)| r != &repo);
                self.settings.saved.later.push((repo, remote));
                Value::Null
            }
            LibraryAction::SetCustomBuild { path } => {
                let custom = crate::online::channels::CUSTOM;
                match path {
                    Some(path) => {
                        if !self.settings.saved.developer() {
                            return Err(msg_str!("Turn on Developer mode first.").into());
                        }
                        let dir = crate::online::channels::custom_package_at(Path::new(&path))?;
                        self.settings.saved.custom_build = Some(dir.display().to_string());
                        self.settings.saved.selected = Some(custom.to_owned());
                    }
                    None => {
                        self.settings.saved.custom_build = None;
                        if self.settings.saved.selected.as_deref() == Some(custom) {
                            self.settings.saved.selected = None;
                        }
                    }
                }
                // The window's short-lived answer from disk is stale now.
                self.library.installed_cache.lock().unwrap().remove(custom);
                let _ = self.custom_build();
                Value::Null
            }
            LibraryAction::SetFavorite { repo, on } => {
                self.project(&repo)?;
                mark(&mut self.settings.saved.favorites, &repo, on);
                Value::Null
            }
            LibraryAction::TrustProject { repo } => {
                let project = self.project(&repo)?;
                if !self.settings.saved.trusted.contains(&project.repo) {
                    self.settings.saved.trusted.push(project.repo);
                }
                Value::Null
            }
            LibraryAction::FindBuilds { folder } => {
                serde_json::to_value(self.find_builds(&folder)?)
                    .map_err(|error| error.to_string())?
            }
            LibraryAction::AdoptBuilds { builds } => {
                let adopted = self.adopt_builds(builds);
                serde_json::to_value(adopted).map_err(|error| error.to_string())?
            }
            LibraryAction::Stop => {
                self.stop_job_or_game();
                Value::Null
            }
            LibraryAction::RemoveCustom { repo } => {
                if self
                    .jobs
                    .builds
                    .get(&repo)
                    .is_some_and(|job| job.lock().unwrap().state.running)
                {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.jobs.builds.0.remove(&ProjectBuilds::key(&repo));
                crate::play::pad_bridge::remove_placed(
                    &crate::core::dirs::workspace(),
                    &crate::build::uninstall::pad_bridge_roots(&repo),
                );
                self.settings.saved.custom.retain(|q| q.repo != repo);
                mark(&mut self.settings.saved.favorites, &repo, false);
                if self.settings.saved.selected.as_deref() == Some(repo.as_str()) {
                    self.settings.saved.selected = None;
                }
                Value::Null
            }
            // Only builds of the listed projects, already on this PC, can be added outside Developer mode.
            LibraryAction::AddRepoLink { link } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Adding your own build needs Developer mode.").into());
                }
                let parsed = parse_git_link(&link).ok_or(msg_str!(
                    "Enter an HTTPS, HTTP, SSH or Git clone link without a password in it."
                ))?;
                let repo = parsed.repo.clone();
                self.add_custom(repo.clone(), parsed.branch);
                json!(repo)
            }
            LibraryAction::AddDownload { link, file, name } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Adding your own build needs Developer mode.").into());
                }
                let repo = crate::net::download::checked(&link)?.to_string();
                if self.jobs.job.lock().unwrap().state.running {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.add_custom(repo.clone(), None);
                if let Some(added) = self.settings.saved.custom.first_mut() {
                    added.download = Some(file.unwrap_or_default());
                    let name: String = name
                        .unwrap_or_default()
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(DOWNLOAD_NAME_MAX_CHARS)
                        .collect();
                    if !name.trim().is_empty() {
                        added.name = name.trim().to_owned();
                    }
                }
                let project = self.project(&repo)?;
                self.start(&ctx, project, Kind::Install);
                json!(repo)
            }
            LibraryAction::ImportBuildZip { path } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Adding your own build needs Developer mode.").into());
                }
                self.import_build_zip(&ctx, PathBuf::from(path));
                Value::Null
            }
            LibraryAction::DismissImportError => {
                self.jobs.job.lock().unwrap().set_import_error(None);
                Value::Null
            }
            LibraryAction::SetProjectNotes { repo, notes } => {
                self.launch_mut(&repo).notes = notes;
                self.tidy_launch(&repo);
                Value::Null
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }

    /// Ends the running warm-up (its process and the workers it started).
    pub(crate) fn stop_job(&self) {
        // An install runs beside the shared job, and only while it downloads can it be stopped.
        let builds = self.jobs.builds.0.values().filter(|job| {
            let job = job.lock().unwrap();
            job.state.running && job.process.stoppable
        });
        builds.for_each(stop_play);
        stop_play(&self.jobs.job);
    }

    /// Puts a repo added by link at the top of the list and picks it.
    pub(crate) fn add_custom(&mut self, repo: String, branch: Option<String>) {
        // A link to one folder of a repo is named after that folder.
        let name = repo
            .rsplit_once('#')
            .map_or(repo.as_str(), |(_, folder)| folder)
            .split('/')
            .next_back()
            .unwrap_or(&repo)
            .trim_end_matches(".git")
            .to_string();
        self.settings.saved.custom.retain(|p| p.repo != repo);
        self.settings.saved.custom.insert(
            0,
            Project {
                name,
                repo: repo.clone(),
                branch,
                gpu: Vec::new(),
                fps: None,
                render: None,
                verified: false,
                summary: String::new(),
                custom: true,
                local_exe: None,
                archive_exe: None,
                download: None,
                highlights: Vec::new(),
                blockers: Vec::new(),
                listing: Default::default(),
            },
        );
        self.settings.saved.selected = Some(repo);
    }
}

/// Stop: ends the job's program (the game, a warm-up) and the workers it started, politely
/// first so the game can save. The quit hotkey (quit_hotkey.rs) closes the game through here too.
pub(crate) fn stop_play(job: &Arc<Mutex<Job>>) {
    let (pid, repo) = crate::job::process::stop(job);
    // A git the job runs ends with the programs it started, not left working on its own.
    if let Some(repo) = &repo {
        crate::build::git_locks::stop_for(repo);
    }
    if let Some(pid) = pid {
        // A close first, so the game can save; forced only if it is still running later.
        crate::platform::stop_program(pid);
        // On a Mac the pid is the runner's: the game is a Windows program in its bottle or prefix.
        // Still there after the close and the forced stop: end what runs there.
        let through_runner = job.lock().unwrap().process.through_runner;
        if let (true, Some(runner)) = (through_runner, crate::play::runner::current()) {
            let job = job.clone();
            std::thread::spawn(move || {
                std::thread::sleep(RUNNER_END_WAIT);
                if job.lock().unwrap().process.pid == Some(pid) {
                    runner.end_all();
                }
            });
        }
    }
}
