// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A project's view: its install, its advice, its launch settings, ReShade and activity.

use crate::api::view::JobView;
use crate::app::App;
use crate::core::dirs::target_dir;
use crate::core::i18n::{localize, localize_opt};
use crate::core::text::project_key;
use crate::play::own::OwnLauncher;
use crate::play::plan::project_exe;
use crate::play::reshade::reshade_dir;
use crate::play::reshade::reshade_store;
use crate::projects::installed::previous_dir;
use crate::projects::installed::project_installed;
use crate::projects::installed::rust_install;
use crate::projects::installed::RepoState;
use crate::projects::reported;
use crate::projects::Project;
use crate::settings::GraphicsSettings;
use serde::Serialize;
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;

/// How long, in seconds, whether a project is installed is taken from the cache before the
/// disk is looked at again.
const INSTALLED_CACHE_SECS: f32 = 2.0;

/// One piece of advice for the window. `recommended` is true only for two-machine A/B
/// evidence; the window words everything else as a possible setting.
#[derive(Serialize)]
pub(crate) struct AdviceView {
    id: String,
    switch: String,
    summary: String,
    source: String,
    recommended: bool,
}

#[derive(Serialize)]
pub(crate) struct ProjectView {
    name: String,
    pub(crate) repo: String,
    /// The GitHub account, for its picture; none for other hosts and imports.
    owner: Option<String>,
    gpu: Vec<String>,
    fps: Option<f64>,
    personal_fps: Option<f64>,
    playtime: Option<String>,
    /// The last measured sessions, newest last (session_record.rs).
    sessions: Vec<crate::bench::session_record::SessionRecord>,
    build_job: Option<JobView>,
    render: Option<f64>,
    verified: bool,
    /// The player marked it as a favourite.
    favorite: bool,
    summary: String,
    /// What works, from the tracker.
    highlights: Vec<String>,
    /// What still stops it, from the tracker.
    blockers: Vec<String>,
    /// The branch a git project is built from (the player's choice, else the feed's).
    branch: Option<String>,
    /// Whether the player chose `branch` (otherwise it is the feed's).
    branch_chosen: bool,
    /// Possible settings for this PC (known_problems.rs). Shown with Apply; never set by themselves.
    advice: Vec<AdviceView>,
    /// The memory the author says it uses, read from the words above.
    reported: reported::Reported,
    /// Whether the PC's commit limit is short of the author's peak commit plus the margin
    /// (system.rs COMMIT_MARGIN_GB); None when the commit limit or the peak is not known.
    commit_short: Option<bool>,
    custom: bool,
    /// "git", "zip" or "local".
    kind: &'static str,
    /// The program's format: "windows", "native", "script" or "unknown". A
    /// Windows program needs a compatibility runner on a Mac.
    binary: Option<&'static str>,
    web_url: Option<String>,
    listing: crate::projects::model::Listing,
    pub(crate) installed: bool,
    checking: bool,
    built: Option<String>,
    /// Identity recorded for the installed build, when local FPS can be compared.
    build_identity: Option<String>,
    /// A newer version online than the one installed (its commit), unless put off.
    update: Option<String>,
    /// The build before the last update, when one can be restored: its commit (empty if not recorded).
    previous_build: Option<String>,
    /// Installed from its GitHub release (its source cannot be built here): the tag and file.
    release: Option<crate::build::release::Record>,
    /// The project's own launcher (Vesper's VesperLauncher): its name, and whether it is on this PC
    /// or comes from its release when opened.
    own_launcher: Option<OwnLauncher>,
    /// Runs on its own (a Rust program or a ZIP build), not through the game files.
    pub(crate) standalone: bool,
    /// Has a program to start once installed.
    pub(crate) runnable: bool,
    /// Developer mode: the installed channel build's package starts the plain game, without the
    /// framework or a server (features.json `single_player`): the menu's "Launch single-player".
    single_player: bool,
    /// The installed program's launch profile (runtime/profile.rs), e.g. `larp`: its options
    /// show on the Graphics tab.
    launch_profile: Option<&'static str>,
    /// ReShade for a build started through a launch profile, on Windows (reshade.rs).
    reshade: Option<ReshadeView>,
    /// Vice Mods VI's view of the installed build (vicemods_bridge.rs): its preset for the
    /// Builds row and the Overview's Mods row. None when not installed or off Windows.
    vicemods: Option<crate::mods::vicemods_bridge::BuildView>,
    activity: Option<ActivityView>,
    launch: LaunchView,
}

/// ReShade beside a build's program (reshade.rs), for its Graphics tab.
#[derive(Serialize)]
pub(crate) struct ReshadeView {
    #[serde(flatten)]
    state: crate::mods::reshade::State,
    /// reshade.me's newest version, once looked up.
    latest: Option<String>,
    /// `latest` is newer than the version installed.
    update: bool,
    /// The newest version and the package list were looked up (or tried).
    checked: bool,
    /// A download runs for this build: what it says.
    busy: Option<String>,
    /// A download runs for another build: this one waits.
    waiting: bool,
    /// Why the last change failed.
    error: Option<String>,
    /// ReShade's list of effect packages, with which are installed here.
    package_list: Vec<ReshadePackageView>,
}

#[derive(Serialize)]
pub(crate) struct ReshadePackageView {
    name: String,
    description: String,
    repository: Option<String>,
    required: bool,
    recommended: bool,
    installed: bool,
}

#[derive(Serialize)]
pub(crate) struct ActivityView {
    /// "Updated 3 days ago" ("Installed …" for a first install), translated.
    updated_ago: String,
    /// Only how long ago: "3 days ago", translated.
    updated_when: String,
    pending: Option<String>,
    new_install: bool,
    last_run: Option<String>,
    /// The build has not run since it was made: the first runs are slow while shaders compile.
    warm_up: bool,
}

#[derive(Serialize)]
pub(crate) struct LaunchView {
    args: Option<String>,
    switches: Option<String>,
    script_options: Option<crate::play::script_preset::Options>,
    /// Which script toggles are on in the switches.
    script_state: ScriptState,
    selected_preset: Option<String>,
    graphics: GraphicsSettings,
    graphics_override: bool,
    keep_game_settings: bool,
    /// A ROME VI build's shader preparation: before each Play, and with the pipelines.
    prepare_shaders: bool,
    prepare_pipelines: bool,
    notes: String,
}

#[derive(Serialize, Default)]
pub(crate) struct ScriptState {
    ray_tracing: bool,
    probe_rays: bool,
    hooks: bool,
}

/// A time as the player's clock shows it (none where the system cannot say).
pub(crate) fn local_time(seconds: u64) -> Option<String> {
    crate::platform::local_time(seconds)
}

impl App {
    /// The advice that applies to a project on this PC now (known_problems.rs).
    fn advice_for(&self, repo: &str, switches: &str) -> Vec<AdviceView> {
        let Ok(manifest) = crate::fix::known_problems::shipped() else {
            return Vec::new();
        };
        let hardware = self.hardware();
        crate::fix::known_problems::advice_for(&manifest, repo, &hardware, switches)
            .into_iter()
            .filter_map(|entry| {
                let advice = entry.advice.as_ref()?;
                Some(AdviceView {
                    id: entry.id.clone(),
                    switch: advice.switch.clone(),
                    summary: crate::core::i18n::localize(&entry.summary),
                    source: advice.source.clone(),
                    recommended: crate::fix::known_problems::presentation(advice.evidence)
                        == crate::fix::known_problems::Presentation::Recommended,
                })
            })
            .collect()
    }

    fn reshade_view(&self, project: &Project, installed: bool) -> Option<ReshadeView> {
        if !installed {
            return None;
        }
        let dir = reshade_dir(project)?;
        let state = crate::mods::reshade::state(&dir, &reshade_store(&project.repo));
        let work = crate::mods::reshade::lock(&self.services.reshade).clone();
        let busy = work
            .busy
            .as_ref()
            .filter(|(repo, _)| repo == &project.repo)
            .map(|(_, said)| localize(said));
        let package_list = work
            .packages
            .iter()
            .map(|package| ReshadePackageView {
                installed: state.packages.contains(&package.name),
                name: package.name.clone(),
                description: package.description.clone(),
                repository: package.repository.clone(),
                required: package.required,
                recommended: package.recommended,
            })
            .collect();
        let latest = work.latest.map(|(version, _)| version);
        Some(ReshadeView {
            update: match (&latest, &state.version) {
                (Some(latest), Some(installed)) => {
                    crate::mods::reshade::is_newer(latest, installed)
                }
                _ => false,
            },
            latest,
            checked: work.checked,
            waiting: work.busy.is_some() && busy.is_none(),
            busy,
            error: work
                .said
                .filter(|(repo, _)| repo == &project.repo)
                .map(|(_, error)| localize(&error)),
            package_list,
            state,
        })
    }

    pub(crate) fn project_view(&self, project: &Project) -> ProjectView {
        let on_disk = self.installed_on_disk(project);
        let state = match self.state_of(&project.repo) {
            Some(state) => state,
            // The picked project and installed ones are looked at closely (and
            // online); the rest only on disk, so opening the list stays quiet.
            None if on_disk
                || self.settings.saved.selected.as_deref() == Some(project.repo.as_str()) =>
            {
                self.check_repo(&self.ctx, project);
                RepoState {
                    checking: cfg!(feature = "updater"),
                    ..Default::default()
                }
            }
            None => RepoState::default(),
        };
        // While the first look runs, what is on disk already says installed or not.
        let installed = state.installed || (state.checking && on_disk);
        let standalone = project.runs_standalone();
        let runnable = !standalone
            || project.archive_exe.is_some()
            || rust_install(&project.repo).is_some_and(|i| i.executable.is_some());
        let key = project_key(&project.repo);
        let sessions = self.settings.saved.play_stats.sessions(&key);
        let build_identity = (installed && sessions.iter().any(|run| run.fps.is_some()))
            .then(|| crate::projects::installed::build_identity(project))
            .flatten();
        let stats = self
            .settings
            .saved
            .play_stats
            .profile(&key, self.settings.saved.include_exact_60_fps);
        let launch = self.settings.saved.project_launch.get(&key);
        let switches = launch.and_then(|l| l.switches.clone());
        let effective = switches
            .clone()
            .unwrap_or_else(|| self.settings.saved.extra_env.clone());
        let script_state = ScriptState {
            ray_tracing: crate::play::script_preset::enabled(
                &effective,
                crate::play::script_preset::RAY_TRACING,
            ),
            probe_rays: crate::play::script_preset::enabled(
                &effective,
                crate::play::script_preset::PROBE_RAYS,
            ),
            hooks: crate::play::script_preset::enabled(
                &effective,
                crate::play::script_preset::HOOKS,
            ),
        };
        let binary = project
            .archive_program()
            .or_else(|| project.local_exe.as_deref().map(PathBuf::from))
            .map(|path| match crate::platform::binary_kind(&path) {
                crate::platform::Binary::Windows => "windows",
                crate::platform::Binary::Native => "native",
                crate::platform::Binary::Script => "script",
                crate::platform::Binary::Unknown => "unknown",
            });
        let kind = if project.archive_exe.is_some() {
            "zip"
        } else if project.local_exe.is_some() {
            "local"
        } else {
            "git"
        };
        let owner = (kind == "git" && !project.repo.contains("://")).then(|| {
            project
                .repo
                .split('/')
                .next()
                .unwrap_or_default()
                .to_owned()
        });
        let web = project.web_url();
        let reported = self.reported(project);
        // Commit pressure: the PC's commit limit against the author's peak commit (Windows
        // only; None when either is not known, so the window shows "unknown").
        let commit_short = self
            .services
            .system
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|system| system.commit_limit_gb)
            .zip(reported.commit_gb)
            .map(|(limit, peak)| crate::integrations::system::commit_short(limit, peak));
        ProjectView {
            name: project.name.clone(),
            repo: project.repo.clone(),
            owner,
            gpu: project.gpu.clone(),
            fps: project.fps,
            personal_fps: stats.as_ref().and_then(|stats| stats.average_fps),
            playtime: stats.map(|stats| stats.playtime),
            sessions,
            build_job: self
                .jobs
                .builds
                .get(&project.repo)
                .map(|job| JobView::from(&*job.lock().unwrap())),
            render: project.render,
            verified: project.verified,
            favorite: self.settings.saved.favorites.contains(&key),
            summary: project.summary.clone(),
            highlights: project.highlights.clone(),
            blockers: project.blockers.clone(),
            branch: project.branch.clone(),
            branch_chosen: self.chosen_branch(&project.repo).is_some(),
            advice: self.advice_for(&project.repo, &effective),
            reported,
            commit_short,
            custom: project.custom,
            kind,
            binary,
            web_url: (kind == "git" && (web.starts_with("https://") || web.starts_with("http://")))
                .then_some(web),
            listing: project.listing.clone(),
            installed,
            checking: state.checking,
            built: state.built.clone(),
            build_identity,
            update: self.update_for(project),
            previous_build: crate::build::previous::previous_commit(&previous_dir(&project.repo)),
            release: crate::build::release::read(&target_dir(&project.repo)),
            own_launcher: state.own_launcher.clone(),
            standalone,
            runnable,
            single_player: installed && self.single_player_offered(&project.repo),
            launch_profile: installed
                .then(|| project_exe(project).ok())
                .flatten()
                .and_then(|exe| crate::runtime::profile_of(&exe))
                .map(|profile| profile.id),
            reshade: self.reshade_view(project, installed),
            vicemods: installed
                .then(|| {
                    self.vicemods_build_view(
                        project,
                        crate::mods::vicemods_status::cached().as_deref(),
                    )
                })
                .flatten(),
            activity: state.activity.as_ref().map(|activity| ActivityView {
                updated_ago: localize(&activity.updated_ago()),
                updated_when: localize(&activity.ago()),
                pending: localize_opt(activity.pending_label()),
                new_install: activity.new_install,
                last_run: activity.last_run.and_then(local_time),
                warm_up: activity.warm_up_pending(),
            }),
            launch: LaunchView {
                args: launch.and_then(|l| l.args.clone()),
                switches,
                script_options: launch.and_then(|l| l.script_options),
                script_state,
                selected_preset: launch.and_then(|l| l.selected_preset.clone()),
                graphics: self.settings.saved.graphics_for(&project.repo),
                graphics_override: launch.is_some_and(|l| l.graphics.is_some()),
                keep_game_settings: launch.is_some_and(|l| l.keep_game_settings),
                prepare_shaders: launch.is_some_and(|l| l.prepare_shaders),
                prepare_pipelines: launch.is_some_and(|l| l.prepare_pipelines),
                notes: launch.map(|l| l.notes.clone()).unwrap_or_default(),
            },
        }
    }

    /// The memory `project`'s summary and lists report. Reading the text is about half of
    /// a snapshot's cost, and the text changes only with the project list.
    fn reported(&self, project: &Project) -> reported::Reported {
        use std::hash::{Hash, Hasher};
        let texts = || {
            std::iter::once(project.summary.as_str()).chain(
                project
                    .highlights
                    .iter()
                    .chain(&project.blockers)
                    .map(String::as_str),
            )
        };
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        texts().for_each(|t| t.hash(&mut hasher));
        let key = hasher.finish();
        let mut cache = self.library.reported_cache.lock().unwrap();
        if let Some((hash, found)) = cache.get(&project.repo) {
            if *hash == key {
                return *found;
            }
        }
        let found = reported::parse(texts());
        cache.insert(project.repo.clone(), (key, found));
        found
    }

    /// Whether `project` is installed, from disk, looked up again every 2 seconds.
    pub(crate) fn installed_on_disk(&self, project: &Project) -> bool {
        let mut cache = self.library.installed_cache.lock().unwrap();
        if let Some((at, installed)) = cache.get(&project.repo) {
            if at.elapsed().as_secs_f32() < INSTALLED_CACHE_SECS {
                return *installed;
            }
        }
        let installed = project
            .archive_program()
            .is_some_and(|exe| crate::platform::is_program(&exe))
            || project
                .local_exe
                .as_deref()
                .is_some_and(|exe| Path::new(exe).is_file())
            || (project.is_git() && project_installed(&project.repo));
        cache.insert(project.repo.clone(), (Instant::now(), installed));
        installed
    }
}
