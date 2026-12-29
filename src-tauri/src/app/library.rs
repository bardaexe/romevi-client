// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! App's start-up, the project list and its update checks, and the game file check.

use crate::app::state::{AppSettings, GameFiles, Jobs, Library, Services};
use crate::app::App;
use crate::app::Job;
use crate::build::output::cargo_workspace;
use crate::build::uninstall::empty_trash_in_background;
use crate::core::dirs::default_workspace;
use crate::core::dirs::has_projects;
use crate::core::dirs::repo_dir;
use crate::core::dirs::target_dir;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::core::text::project_key;
use crate::gamefiles::required::FILES_RECHECK;
use crate::gamefiles::required::REQUIRED;
use crate::gamefiles::search::drive_connected;
use crate::gamefiles::search::find_game_in;
use crate::gamefiles::search::find_moved_game;
use crate::gamefiles::search::normalize_dir;
use crate::gamefiles::EXE_NAME;
use crate::projects::installed::archive_hash_file;
use crate::projects::installed::built_file;
use crate::projects::installed::keep_installed;
use crate::projects::installed::project_installed;
use crate::projects::installed::repo_state;
use crate::projects::installed::RepoState;
use crate::projects::list::custom_build_project;
use crate::projects::list::fetch_projects;
use crate::projects::Project;
use crate::settings::legacy::legacy_workspace;
use crate::settings::Saved;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Instant;

/// How many random bytes name an imported build ZIP (`archive://<hex>`).
const ARCHIVE_ID_BYTES: usize = 16;
/// How many folders deep the game's program is looked for under the folder the player chose.
const GAME_SEARCH_DEPTH: u32 = 2;
impl App {
    pub(crate) fn import_build_zip(&mut self, ctx: &Ctx, input: PathBuf) {
        if self.jobs.builds.running() > 0 {
            return;
        }
        let name = input
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Imported build")
            .to_owned();
        let job = self.jobs.job.clone();
        let ctx = ctx.clone();
        {
            let mut state = job.lock().unwrap();
            if state.state.running {
                return;
            }
            *state = Job {
                state: crate::job::JobState {
                    running: true,
                    stage: msg_str!("Extracting build ZIP").into(),
                    ..Default::default()
                },
                ..Job::default()
            };
        }
        std::thread::spawn(move || {
            let result = (|| -> Result<Project, String> {
                use ring::rand::{SecureRandom, SystemRandom};
                let mut id = [0; ARCHIVE_ID_BYTES];
                SystemRandom::new()
                    .fill(&mut id)
                    .map_err(|_| msg_str!("Could not create a build ID."))?;
                let hex: String = id.iter().map(|byte| format!("{byte:02x}")).collect();
                let repo = format!("archive://{hex}");
                std::fs::create_dir_all(workspace().join("repos"))
                    .map_err(|error| error.to_string())?;
                let folder = repo_dir(&repo);
                // The archive's hash is the build's identity (the same ZIP is the same build).
                let archive_hash = crate::bench::session_record::sha256_file(&input);
                // A program is ready to play. A source tree is not built yet: Install builds it,
                // as it builds a linked repo, so nothing is recorded as built here.
                let executable = match crate::build::zip::extract(
                    &input,
                    &folder,
                    &[name.as_str()],
                )? {
                    crate::build::zip::Extracted::Program(exe) => Some(exe),
                    crate::build::zip::Extracted::Source => {
                        let is_victory = cargo_workspace(&folder).is_ok_and(|workspace| {
                            workspace.join("apps/victory/Cargo.toml").is_file()
                        });
                        if !is_victory {
                            let _ = std::fs::remove_dir_all(&folder);
                            return Err(msg_str!("The ZIP contains no program.").into());
                        }
                        job.lock().unwrap().state.log.push(
                            "Source imported. Press Install to build it (the first build takes several minutes)."
                                .into(),
                        );
                        None
                    }
                };
                if let Ok(hash) = &archive_hash {
                    let kept = std::fs::create_dir_all(target_dir(&repo))
                        .and_then(|_| std::fs::write(archive_hash_file(&repo), hash));
                    if let Err(error) = kept {
                        job.lock()
                            .unwrap()
                            .state
                            .log
                            .push(format!("Could not record the archive's hash: {error}"));
                    }
                }
                if executable.is_some() {
                    let target = target_dir(&repo);
                    if let Err(error) = std::fs::create_dir_all(&target)
                        .and_then(|_| std::fs::write(built_file(&repo), "zip"))
                        .and_then(|_| {
                            crate::projects::build_activity::BuildActivity::record_build(
                                &target, false,
                            )
                        })
                    {
                        job.lock()
                            .unwrap()
                            .state
                            .log
                            .push(format!("Could not record the import date: {error}"));
                    }
                }
                Ok(Project {
                    name,
                    repo,
                    archive_exe: executable,
                    download: None,
                    custom: true,
                    branch: None,
                    gpu: Vec::new(),
                    fps: None,
                    render: None,
                    verified: false,
                    summary: String::new(),
                    local_exe: None,
                    highlights: Vec::new(),
                    blockers: Vec::new(),
                    listing: Default::default(),
                })
            })();
            let mut state = job.lock().unwrap();
            state.state.running = false;
            match result {
                Ok(project) => {
                    state.state.stage = msg_str!("Build imported").into();
                    state.set_imported_project(Some(Box::new(project)));
                }
                Err(error) => {
                    state.state.stage = msg_str!("Build import failed").into();
                    state.state.failed = true;
                    state.state.log.push(format!("ERROR: {error}"));
                    state.set_import_error(Some(error));
                }
            }
            ctx.request_repaint();
        });
    }

    /// The launcher's state alone: nothing is looked up, on disk or online.
    pub(crate) fn without_background(ctx: Ctx, saved: Saved) -> App {
        App {
            settings: AppSettings {
                saved,
                system_languages: Vec::new(),
                pending_move: None,
            },
            library: Library::default(),
            gamefiles: GameFiles::default(),
            jobs: Jobs::default(),
            services: Services::default(),
            started: Instant::now(),
            ctx,
            beside_a_game: false,
            beside: Default::default(),
        }
    }

    /// An App with no background work, for tests outside this module (api_golden_tests.rs).
    #[cfg(test)]
    pub(crate) fn for_tests(saved: Saved) -> App {
        App::without_background(Ctx::new(|| {}), saved)
    }

    /// This PC's main graphics card maker: `nvidia`, `amd`, `intel` or `other`; None before
    /// the system is read.
    pub(crate) fn gpu_vendor(&self) -> Option<&'static str> {
        self.services
            .system
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|system| system.gpus.first())
            .map(|gpu| match gpu.vendor {
                crate::integrations::system::Vendor::Nvidia => "nvidia",
                crate::integrations::system::Vendor::Amd => "amd",
                crate::integrations::system::Vendor::Intel => "intel",
                _ => "other",
            })
    }

    pub(crate) fn new(ctx: Ctx, mut saved: Saved) -> App {
        tell_games(&saved);
        crate::game_settings::controller_keys::configure(
            saved.controller_keys_on,
            &saved.controller_key_bindings,
        );
        crate::play::pad_bridge::configure(saved.ps_pads_on);
        if saved.render_scale <= 0.0 {
            saved.render_scale = 0.5;
        }
        let mut app = App::without_background(ctx.clone(), saved);
        crate::core::i18n::pack::load_all();
        app.apply_language();
        if !app.settings.saved.defaults_set {
            app.settings.saved.defaults_set = true;
            app.settings.saved.fix_8gb = true;
            app.settings.saved.bright_shadows = true;
            app.settings.saved.series_s = true;
            app.settings.saved.render_scale = 0.5;
        }
        if app.settings.saved.install_dir.trim().is_empty() && !has_projects(&default_workspace()) {
            if let Some(old) = legacy_workspace() {
                app.settings.saved.install_dir = old.display().to_string();
            }
        }
        crate::core::dirs::apply(&crate::core::dirs::Folders {
            install: &app.settings.saved.install_dir,
            cache: &app.settings.saved.cache_dir,
            saves: &app.settings.saved.saves_dir,
        });
        // An update of a build that was cut off is finished or undone.
        crate::build::source::channel::finish_all_interrupted();
        // Folders an uninstall moved aside before the launcher closed are deleted now.
        empty_trash_in_background();
        #[cfg(feature = "updater")]
        app.services.updater.check(&ctx);
        app.refresh_projects(&ctx);
        let (system, system_ctx) = (app.services.system.clone(), ctx.clone());
        std::thread::spawn(move || {
            let info = crate::integrations::system::detect();
            *system.lock().unwrap() = Some(info);
            system_ctx.request_repaint();
        });
        // Found once in the background, for the views that ask for them. The job's stage is not touched: a
        // job may have begun, or ended with its reason, by then.
        std::thread::spawn(move || {
            let _ = crate::build::tools::detect();
            ctx.request_repaint();
        });
        app
    }

    pub(crate) fn refresh_projects(&mut self, ctx: &Ctx) {
        *self.library.projects.lock().unwrap() = None;
        self.library.kept_synced = false;
        let (slot, ctx) = (self.library.projects.clone(), ctx.clone());
        let developer = self.settings.saved.developer();
        std::thread::spawn(move || {
            let fetched = fetch_projects(developer);
            *slot.lock().unwrap() = Some(fetched);
            ctx.request_repaint();
        });
    }

    pub(crate) fn check_files(&mut self) {
        // Looked at again every few seconds, so a drive pulled out while the launcher is open shows up.
        let fresh = self
            .gamefiles
            .files_checked
            .is_some_and(|at| at.elapsed() < FILES_RECHECK);
        let same = self.gamefiles.files_for == self.settings.saved.game_dir
            && !self.gamefiles.files.is_empty();
        if same && fresh {
            return;
        }
        // Walking the folder tree only when the folder changed or Play asked; the drive-letter lookup is cheap.
        let walk = !same || self.gamefiles.files_checked.is_none();
        self.gamefiles.files_checked = Some(Instant::now());
        let chosen = !self.settings.saved.game_dir.trim().is_empty();
        let mut dir = normalize_dir(&self.settings.saved.game_dir);
        // The exe in a folder under the one given: that folder is the game's.
        // Or the same folder on another drive, when the drive letter changed.
        if chosen && !dir.join(EXE_NAME).is_file() {
            let below = if walk {
                find_game_in(&dir, GAME_SEARCH_DEPTH)
            } else {
                None
            };
            if let Some(found) = below.or_else(|| find_moved_game(&dir)) {
                dir = found;
            }
        }
        let text = dir.display().to_string();
        if chosen && text != self.settings.saved.game_dir {
            self.settings.saved.game_dir = text;
        }
        self.gamefiles.unplugged = chosen && !drive_connected(&dir);
        self.gamefiles.empty = chosen
            && !self.gamefiles.unplugged
            && std::fs::read_dir(&dir)
                .map(|mut d| d.next().is_none())
                .unwrap_or(true);
        self.gamefiles.files = REQUIRED
            .iter()
            .map(|file| {
                (
                    *file,
                    chosen && !self.gamefiles.unplugged && dir.join(file).is_file(),
                )
            })
            .collect();
        self.gamefiles.files_for = self.settings.saved.game_dir.clone();
    }

    pub(crate) fn files_ok(&self) -> bool {
        !self.gamefiles.files.is_empty() && self.gamefiles.files.iter().all(|f| f.1)
    }

    pub(crate) fn all_projects(&self) -> Vec<Project> {
        let guard = self.library.projects.lock().unwrap();
        let list: &[Project] = match &*guard {
            Some(Ok(list)) => list,
            _ => &[],
        };
        // Only ROME VI's channels: no repos added by link, ZIPs or builds found on the PC.
        let mut projects: Vec<Project> = list.to_vec();
        self.use_found_programs(&mut projects);
        projects.extend(self.custom_build());
        // A branch the player chose replaces the feed's, for install, update and the version check.
        for project in projects.iter_mut().filter(|project| project.is_git()) {
            if let Some(chosen) = self.chosen_branch(&project.repo) {
                project.branch = Some(chosen.to_owned());
            }
        }
        projects
    }

    /// Developer mode's own build, when one is chosen and its folder still holds a package. Keeps
    /// `online::channels`' copy of the folder current for the free functions (play, settings).
    pub(crate) fn custom_build(&self) -> Option<Project> {
        let dir = self
            .settings
            .saved
            .custom_build
            .as_deref()
            .filter(|_| self.settings.saved.developer())
            .map(PathBuf::from);
        crate::online::channels::set_custom_package(dir);
        crate::online::channels::custom_package().map(|dir| custom_build_project(&dir))
    }

    /// Takes the installs the list has now into `saved.kept`, as the list has them.
    pub(crate) fn sync_kept(&mut self, list: &[Project]) {
        self.settings.saved.kept =
            keep_installed(&self.settings.saved.kept, list, project_installed);
    }

    /// Kept installs the list does not carry (dropped, or taken down and left out).
    /// A program found on this PC (Add a build › On this PC) plays where it is, unless the
    /// launcher installed the project itself since. For the actions and the window's list alike.
    pub(crate) fn use_found_programs(&self, projects: &mut [Project]) {
        let mut data = std::collections::BTreeMap::new();
        for project in projects.iter_mut().filter(|project| project.is_git()) {
            let key = project_key(&project.repo);
            if let Some(exe) = self.settings.saved.found_programs.get(&key) {
                if !repo_dir(&project.repo).exists() {
                    project.local_exe = Some(exe.clone());
                    if let Some(dir) = Path::new(exe).parent() {
                        data.insert(key, dir.join("data"));
                    }
                }
            }
        }
        crate::core::dirs::set_found_data(data);
    }

    pub(crate) fn kept_missing(&self, list: &[Project]) -> Vec<Project> {
        self.settings
            .saved
            .kept
            .iter()
            .filter(|kept| {
                !list
                    .iter()
                    .any(|p| project_key(&p.repo) == project_key(&kept.repo))
            })
            .cloned()
            .collect()
    }

    /// The branch the player chose for `repo`, if any.
    pub(crate) fn chosen_branch(&self, repo: &str) -> Option<&str> {
        self.settings
            .saved
            .branches
            .iter()
            .find(|(saved, _)| project_key(saved) == project_key(repo))
            .map(|(_, branch)| branch.as_str())
    }

    /// Looks again at `p`'s install and the newest version online.
    #[cfg(feature = "updater")]
    pub(crate) fn check_repo(&self, ctx: &Ctx, project: &Project) {
        {
            let mut entries = self.library.repos.lock().unwrap();
            let entry = entries.entry(project.repo.clone()).or_default();
            if entry.checking {
                return;
            }
            entry.checking = true;
        }
        let (repos, ctx, project) = (self.library.repos.clone(), ctx.clone(), project.clone());
        std::thread::spawn(move || {
            let state = repo_state(&project);
            repos.lock().unwrap().insert(project.repo.clone(), state);
            ctx.request_repaint();
        });
    }

    pub(crate) fn state_of(&self, repo: &str) -> Option<RepoState> {
        self.library.repos.lock().unwrap().get(repo).cloned()
    }

    /// Resolve endpoints here, never trust a webview-supplied base or head.
    pub(crate) fn update_notes_key(
        &self,
        repo: &str,
    ) -> Option<crate::projects::update_notes::Key> {
        let project = self
            .all_projects()
            .into_iter()
            .find(|project| project.repo == repo)?;
        // A release install's versions are tags, not commits to compare; so are a found build's.
        if project.local_exe.is_some()
            || crate::build::release::read(&target_dir(repo))
                .is_some_and(|r| r.kind != crate::build::release::Kind::Repo)
        {
            return None;
        }
        let head = self.update_for(&project)?;
        let base = std::fs::read_to_string(built_file(repo))
            .ok()?
            .trim()
            .to_owned();
        Some((project.repo, project.branch, base, head))
    }

    /// The update the player is offered. None while one that began by itself waits for the
    /// connection: the installed version is played until then.
    pub(crate) fn update_for(&self, project: &Project) -> Option<String> {
        let waits = self.jobs.builds.get(&project.repo).is_some_and(|job| {
            let state = &job.lock().unwrap().state;
            state.automatic && state.away
        });
        if waits {
            return None;
        }
        self.newer_for(project)
    }

    /// A newer version online than the one installed, and not put off.
    pub(crate) fn newer_for(&self, project: &Project) -> Option<String> {
        if let Some(exe) = self.found_program_of(project) {
            return self.found_update_for(project, exe);
        }
        if !project.is_git() {
            return None;
        }
        // Not while this project is being installed or updated.
        if self
            .jobs
            .builds
            .get(&project.repo)
            .is_some_and(|job| job.lock().unwrap().state.running)
        {
            return None;
        }
        {
            let locked = self.jobs.job.lock().unwrap();
            if locked.state.running && locked.state.repo.as_deref() == Some(project.repo.as_str()) {
                return None;
            }
        }
        let remote = self.state_of(&project.repo)?.remote?;
        // What is installed now, from disk: a check that started before the
        // last update finished must not bring the old version back.
        if !project_installed(&project.repo) {
            return None;
        }
        let built = std::fs::read_to_string(built_file(&project.repo))
            .ok()
            .map(|s| s.trim().to_string());
        let newer = built.as_deref() != Some(remote.as_str());
        let put_off = &self.settings.saved.later;
        // ROME VI's own builds never are: they update by themselves (auto_check.rs).
        let later = !project.is_channel()
            && (put_off.iter()).any(|(r, c)| r == &project.repo && c == &remote);
        (newer && !later).then_some(remote)
    }

    /// The program of `p` when it plays from a build found on this PC (found_programs).
    pub(crate) fn found_program_of<'a>(&self, project: &'a Project) -> Option<&'a str> {
        let exe = project.local_exe.as_deref()?;
        (self
            .settings
            .saved
            .found_programs
            .get(&project_key(&project.repo))
            .map(String::as_str)
            == Some(exe))
        .then_some(exe)
    }

    /// A newer release than the found build's version (found_update.rs), and not put off.
    pub(crate) fn found_update_for(&self, project: &Project, exe: &str) -> Option<String> {
        if self.jobs.job.lock().unwrap().state.running
            && self.jobs.job.lock().unwrap().state.repo.as_deref() == Some(project.repo.as_str())
        {
            return None;
        }
        if !Path::new(exe).is_file() {
            return None;
        }
        let state = self.state_of(&project.repo)?;
        let (built, remote) = (state.built?, state.remote?);
        let later = self
            .settings
            .saved
            .later
            .iter()
            .any(|(r, c)| r == &project.repo && c == &remote);
        (crate::projects::found_update::is_newer(&remote, &built) && !later).then_some(remote)
    }

    /// Development only: whether the current job runs, and its stage.
    pub(crate) fn job_running(&self) -> (bool, String) {
        let job = self.jobs.job.lock().unwrap();
        (
            job.state.running || self.jobs.builds.running() > 0,
            job.state.stage.clone(),
        )
    }

    /// The command line (cli.rs): `repo`'s job, if it has one: whether it runs, its stage (in
    /// English) and whether it failed.
    pub(crate) fn project_job_state(&self, repo: &str) -> Option<(bool, String, bool)> {
        let job = self.project_job(repo)?.lock().unwrap();
        Some((job.state.running, job.state.stage.clone(), job.state.failed))
    }

    /// The command line (cli.rs): the last test harness run's verdict and its file.
    pub(crate) fn harness_verdict(
        &self,
    ) -> Option<(crate::dev::harness::Verdict, Option<PathBuf>)> {
        self.jobs.job.lock().unwrap().dev.harness_verdict.clone()
    }

    pub(crate) fn project_job(&self, repo: &str) -> Option<&Arc<Mutex<Job>>> {
        if let Some(build) = self.jobs.builds.get(repo) {
            return Some(build);
        }
        (self.jobs.job.lock().unwrap().state.repo.as_deref() == Some(repo))
            .then_some(&self.jobs.job)
    }

    /// Development only: whether the project list has arrived.
    pub(crate) fn list_ready(&self) -> bool {
        self.library
            .projects
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|list| list.is_ok())
    }
}

/// What a game's link answers with, from the player's settings.
pub(super) fn tell_games(saved: &Saved) {
    crate::online::join::set_telemetry_notice(saved.telemetry_notice_current());
    crate::online::join::set_developer_mode(saved.developer_chosen());
    crate::online::join::set_voice(saved.voice.answer(), saved.voice.enabled);
    crate::online::asset_game::set_choice(saved.asset_choice());
    crate::online::overlay::set_keys(
        saved.overlay.key,
        &saved.overlay.key_name,
        saved.overlay.pad_buttons(),
    );
    crate::online::overlay::set_compact(saved.overlay.compact);
}
