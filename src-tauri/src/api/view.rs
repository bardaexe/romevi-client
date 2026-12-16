// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the window shows, in one snapshot: the window asks for it again
//! each time the launcher says something changed. Taking one also moves the
//! launcher along (finished jobs, update checks, the game folder check).

use crate::app::App;
use crate::app::Job;
use crate::core::brand;
use crate::core::dirs::cache_root;
use crate::core::dirs::shared_saves;
use crate::core::dirs::target_dir;
use crate::core::dirs::workspace;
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
use crate::selfupdate::State as UpdaterState;
use crate::settings::saved::NOTICE_VERSION;
use crate::settings::GraphicsSettings;
use crate::settings::LaunchPreset;
use crate::settings::OfflineFolder;
use serde::Serialize;
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Serialize)]
pub(crate) struct Snapshot {
    version: &'static str,
    /// The language the launcher's messages below are in: "en" or an installed pack's tag.
    locale: String,
    /// Whether that language reads right to left.
    locale_rtl: bool,
    /// The installed language packs (language_pack.rs); English is always there and not listed.
    languages: Vec<crate::core::i18n::pack::Info>,
    /// Whether the player agreed to the current legal notice.
    notice_accepted: bool,
    brand: BrandView,
    list: ListView,
    custom: Vec<ProjectView>,
    selected: Option<String>,
    settings: SettingsView,
    files: FilesView,
    /// Chosen folders on a drive that is not connected now (install, cache, saves, game).
    offline: Vec<OfflineFolder>,
    tools: Option<ToolsView>,
    job: JobView,
    active_builds: usize,
    bulk: Option<BulkView>,
    updater: UpdaterView,
    pending_move: Option<(String, String)>,
    presets: Vec<LaunchPreset>,
    backgrounds: Vec<String>,
    /// The player's PC; none while it is still being looked at.
    system: Option<crate::integrations::system::SystemInfo>,
    /// Play on open (#313): the game the window counts down to, once, at the launcher's start.
    autoplay: Option<String>,
    /// A server asks for some of the player's profile (romevi/profiles.rs): the prompt the
    /// window shows, above everything, until it is answered or closed.
    profile_prompt: Option<crate::online::profiles::PromptView>,
}

#[derive(Serialize)]
struct BrandView {
    name: &'static str,
    /// Who makes it, translated ("VIPortLive team").
    team: String,
    site: &'static str,
    site_label: &'static str,
    /// Where players can support the launcher's maker.
    support: &'static str,
    support_label: &'static str,
    source: &'static str,
    /// "windows", "macos" or the system's own name: the UI follows it for
    /// labels, shortcuts and window chrome.
    platform: &'static str,
    /// The ROME VI portal's address (accounts, the server list, the benchmark).
    portal: String,
}

#[derive(Serialize)]
struct ListView {
    /// "loading", "error" or "ready".
    status: &'static str,
    error: Option<String>,
    items: Vec<ProjectView>,
}

/// The keyboard-as-controller settings: on or off, and every control with its key.
#[derive(Serialize)]
pub(crate) struct ControllerKeysView {
    on: bool,
    controls: Vec<ControlView>,
}

/// Settings › Developer (dev_kit.rs, job/log.rs).
#[derive(Serialize)]
pub(crate) struct DeveloperView {
    /// Developer mode is on (agent access from before it existed counts).
    on: bool,
    /// The account has the developer role, so Developer mode may be turned on.
    allowed: bool,
    keep_log_history: bool,
    verbose_builds: bool,
    diagnostics_builds: bool,
    /// Where the job logs are (`<workspace>/logs`).
    logs_dir: String,
    /// The agent kit's folder once it is written (Developer mode on), else None.
    kit_dir: Option<String>,
    /// The recommended and optional developer tools (dev_tools.rs), with whether each is there.
    tools: Vec<crate::dev::tools::DevToolView>,
    /// The test harness is on (harness.rs).
    harness_on: bool,
    /// The newest harness verdict of any project, while Developer mode and the harness are on.
    harness_last: Option<crate::dev::harness::Summary>,
    /// The agent runner (agent_runner.rs), while Developer mode is on.
    agent_runner: Option<crate::dev::agent_runner::RunnerView>,
}

/// The PS4/PS5 controller bridge (pad_bridge.rs).
#[derive(Serialize)]
pub(crate) struct PsPadsView {
    on: bool,
    /// This launcher carries the bridge (Windows).
    available: bool,
}

#[derive(Serialize)]
pub(crate) struct ControlView {
    id: &'static str,
    label: &'static str,
    default_key: u16,
    key: u16,
}

fn controller_keys_view(saved: &crate::settings::Saved) -> ControllerKeysView {
    ControllerKeysView {
        on: saved.controller_keys_on,
        controls: crate::game_settings::controller_keys::CONTROLS
            .iter()
            .map(|control| ControlView {
                id: control.id,
                label: control.label,
                default_key: control.default_key,
                key: crate::game_settings::controller_keys::key_of(
                    &saved.controller_key_bindings,
                    control,
                ),
            })
            .collect(),
    }
}

/// VIctory-NVIDIA's mods folder (mods.rs) and what is in it. None where there is none (off
/// Windows).
#[derive(Serialize)]
pub(crate) struct ModsView {
    folder: String,
    items: Vec<crate::mods::Mod>,
    /// `bindings.ini`, the game's own mouse and keyboard keys, is in the runtime's home.
    bindings: bool,
}

fn mods_view() -> Option<ModsView> {
    let home = crate::mods::victory_home()?;
    let folder = home.join("mods");
    Some(ModsView {
        items: crate::mods::list(&folder),
        folder: folder.display().to_string(),
        bindings: home.join("bindings.ini").is_file(),
    })
}

impl crate::app::state::App {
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
}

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
    repo: String,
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
    installed: bool,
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
    standalone: bool,
    /// Has a program to start once installed.
    runnable: bool,
    /// Developer mode: the installed channel build's package starts the plain game, without the
    /// framework or a server (features.json `single_player`): the menu's "Launch single-player".
    single_player: bool,
    /// The installed program's launch profile (launch_profile.rs), e.g. `larp`: its options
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
struct ReshadeView {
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
struct ReshadePackageView {
    name: String,
    description: String,
    repository: Option<String>,
    required: bool,
    recommended: bool,
    installed: bool,
}

impl crate::app::state::App {
    fn reshade_view(&self, p: &Project, installed: bool) -> Option<ReshadeView> {
        if !installed {
            return None;
        }
        let dir = reshade_dir(p)?;
        let state = crate::mods::reshade::state(&dir, &reshade_store(&p.repo));
        let work = crate::mods::reshade::lock(&self.services.reshade).clone();
        let busy = work
            .busy
            .as_ref()
            .filter(|(repo, _)| repo == &p.repo)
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
                .filter(|(repo, _)| repo == &p.repo)
                .map(|(_, error)| localize(&error)),
            package_list,
            state,
        })
    }
}

#[derive(Serialize)]
struct ActivityView {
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
struct LaunchView {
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
struct ScriptState {
    ray_tracing: bool,
    probe_rays: bool,
    hooks: bool,
}

#[derive(Serialize)]
struct SettingsView {
    proxy_url: String,
    game_dir: String,
    workspace: String,
    install_dir_custom: bool,
    /// Where the shader and pipeline caches are (one folder per build inside).
    cache_dir: String,
    cache_dir_custom: bool,
    /// Where builds play their saves from: the shared folder, or `<workspace>\data` (one per build).
    saves_dir: String,
    saves_shared: bool,
    warm_before_play: bool,
    play_on_open: bool,
    warm_pipelines: bool,
    /// The in-game bar over the game while it plays (ingame_bar.rs).
    ingame_bar: bool,
    /// The keys that close the game from inside it (quit_hotkey.rs): "Alt+F4", or "off".
    quit_hotkey: String,
    /// Strict handle checks in the sandbox that draws server pages (`ROMEVI_PAGES_STRICT_HANDLES`).
    pages_strict_handles: bool,
    launch_args: String,
    extra_env: String,
    graphics: GraphicsSettings,
    /// NVIDIA's Streamline files for DLSS and frame generation (Get NVIDIA's files).
    nvidia: NvidiaView,
    /// The FSR upscaler DLL the player chose, and whether that file is still there.
    fsr_dll: Option<String>,
    fsr_ok: bool,
    /// Windows builds on a Mac (runner.rs); empty elsewhere.
    mac_runner: MacRunnerView,
    gpu_filter: usize,
    show_nuked: bool,
    list_sort: usize,
    include_exact_60_fps: bool,
    /// Sessions go to the portal's benchmark when they end (Settings › Privacy).
    share_sessions: bool,
    list_tier: usize,
    spec_ram_gb: Option<f64>,
    spec_vram_gb: Option<f64>,
    backgrounds_dir: String,
    skip_update_warning: bool,
    save_protection: bool,
    agent_access: bool,
    developer: DeveloperView,
    /// No question when a session ends whether to share it.
    never_ask_share: bool,
    /// Discord shows what the player is doing.
    discord_presence: bool,
    /// The game may record gameplay telemetry (Settings › Privacy; the server's owner decides too).
    gameplay_telemetry: bool,
    controller_keys: ControllerKeysView,
    mods: Option<ModsView>,
    ps_pads: PsPadsView,
    acknowledged: Vec<String>,
    /// Projects (repo) the player said they trust before their first install.
    trusted: Vec<String>,
    /// The player's language choice; none: the system's.
    language: Option<String>,
}

#[derive(Serialize, Default)]
struct MacRunnerView {
    #[serde(flatten)]
    choice: crate::play::runner::Choice,
    /// Why the chosen runner cannot start anything (translated), or none.
    problem: Option<String>,
    /// CrossOver is installed, and its bottles.
    crossover: bool,
    bottles: Vec<String>,
    /// A Wine program found in the usual places, to offer first.
    found_wine: Option<String>,
    /// The chosen Streamline folder has the files DLSS needs.
    streamline_ok: bool,
    /// Linux: the Proton installs found, best first (the first is used unless one is chosen).
    protons: Vec<ProtonView>,
}

#[derive(Serialize)]
struct ProtonView {
    path: String,
    name: String,
}

#[derive(Serialize)]
struct NvidiaView {
    /// A download is running.
    busy: bool,
    /// What the last fetch said (translated), or none.
    status: Option<String>,
    /// NVIDIA's files for DLSS and frame generation are there and checked.
    ready: bool,
    /// Download progress in MB, while busy.
    got_mb: u64,
    total_mb: u64,
    /// The folder the files are kept in.
    dir: String,
}

#[derive(Serialize)]
struct FilesView {
    chosen: bool,
    ok: bool,
    empty: bool,
    unplugged: bool,
    missing: Vec<&'static str>,
    searching: bool,
    find_error: Option<String>,
}

#[derive(Serialize)]
struct ToolsView {
    ready: bool,
    /// The missing tools' names, translated ("C++ build tools").
    missing: Vec<String>,
}

/// The queue of the same job for several projects (bulk.rs).
#[derive(Serialize)]
struct BulkView {
    kind: crate::app::bulk::BulkKind,
    running: bool,
    total: usize,
    done: usize,
    /// The projects still waiting, in the order they start.
    waiting: Vec<String>,
    /// The project at work.
    current: Option<String>,
    failed: Vec<BulkFailureView>,
}

#[derive(Serialize)]
struct BulkFailureView {
    repo: String,
    /// Why it was not started, translated; none: its job failed, see its log.
    reason: Option<String>,
}

impl From<&crate::app::bulk::Bulk> for BulkView {
    fn from(bulk: &crate::app::bulk::Bulk) -> Self {
        Self {
            kind: bulk.kind_now(),
            running: bulk.running(),
            total: bulk.total,
            done: bulk.done,
            waiting: bulk.waiting.iter().map(|item| item.repo.clone()).collect(),
            current: bulk.current.as_ref().map(|(item, _)| item.repo.clone()),
            failed: bulk
                .failed
                .iter()
                .map(|failure| BulkFailureView {
                    repo: failure.repo.clone(),
                    reason: localize_opt(failure.reason.as_deref()),
                })
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct JobView {
    running: bool,
    generation: u64,
    repo: Option<String>,
    /// What the job is doing, for the player (translated).
    stage: String,
    /// The stage as a fixed word the window can act on (see `stage_kind`).
    stage_kind: &'static str,
    failed: bool,
    stoppable: bool,
    /// How far the stage is, while the job runs, when its tools say (progress.rs).
    progress: Option<crate::job::progress::Progress>,
    log_lines: usize,
    import_error: Option<String>,
}

impl From<&Job> for JobView {
    fn from(job: &Job) -> Self {
        Self {
            running: job.state.running,
            generation: job.state.generation,
            repo: job.state.repo.clone(),
            stage: localize(&job.state.stage),
            stage_kind: if job.state.failed && !job.state.stage.starts_with("Update failed:") {
                "failed"
            } else {
                stage_kind(&job.state.stage)
            },
            failed: job.state.failed,
            stoppable: job.state.running && job.process.stoppable,
            progress: job
                .state
                .running
                .then(|| job.state.progress.view())
                .flatten(),
            log_lines: job.state.omitted_log_lines + job.state.log.len(),
            import_error: localize_opt(job.import_error().map(String::as_str)),
        }
    }
}

#[derive(Serialize)]
struct UpdaterView {
    /// "idle", "checking", "current", "available", "downloading", "downloaded" or "failed".
    state: &'static str,
    tag: Option<String>,
    error: Option<String>,
    restart_error: Option<String>,
    releases: &'static str,
    /// Whether Update downloads and installs the release here (Windows, macOS); false on
    /// Linux, where it opens the release's page.
    self_update: bool,
    /// Bytes of the update downloaded so far, and its size (0 before the download starts).
    got: u64,
    total: u64,
    /// While GitHub limits requests from this network ("failed"): until when, in Unix
    /// milliseconds, for the window to show as a time of day.
    limited_until: Option<u64>,
}

#[derive(Serialize)]
pub(crate) struct LogView {
    /// The number of the first line given, counting lines dropped from the buffer.
    pub(crate) from: usize,
    pub(crate) lines: Vec<String>,
    pub(crate) omitted: usize,
}

/// What a job's stage (as the launcher writes it, in English) is about, as a
/// fixed word: the window acts on it ("playing" shows Stop) and shortens it
/// ("building") without reading the stage's own words.
pub(crate) fn stage_kind(stage: &str) -> &'static str {
    match stage {
        "" => "none",
        "Playing" => "playing",
        s if s.starts_with("Update failed:") => "update_failed",
        s if s.starts_with("Downloading") => "downloading",
        s if s.starts_with("Building") => "building",
        s if s.starts_with("Warming")
            || s.starts_with("Preparing the game's shaders")
            || s.starts_with("Preparing the pipelines of earlier runs") =>
        {
            "warming"
        }
        s if s.starts_with("Installing tools") => "installing_tools",
        s if s.starts_with("Uninstalling") => "uninstalling",
        s if s.starts_with("Moving") => "moving",
        s if s.starts_with("Extracting") => "importing",
        s if s.starts_with("Checking") => "checking",
        "Waiting for the other build to finish" => "queued",
        _ => "other",
    }
}

#[test]
fn shader_preparation_uses_the_compact_stage_without_changing_the_detail() {
    for detail in [
        "Preparing the game's shaders for this build (once per build)",
        "Preparing the game's shaders (the first time takes minutes)",
        "Preparing the game's shaders and pipelines (the first time can take long)",
        "Preparing the pipelines of earlier runs (only new ones)",
        "Warming up shaders and pipelines (this can take hours)",
        "Warming up shaders (the first time takes minutes)",
    ] {
        let job = Job {
            state: crate::job::JobState {
                stage: detail.into(),
                ..Default::default()
            },
            ..Job::default()
        };
        let view = JobView::from(&job);
        assert_eq!(view.stage_kind, "warming");
        assert_eq!(view.stage, crate::core::i18n::localize(detail));
        assert_eq!(job.state.stage, detail);
    }
    assert_eq!(stage_kind("Playing"), "playing");
    assert_eq!(stage_kind("Unexpected diagnostic"), "other");
}

#[test]
fn failed_jobs_have_compact_kinds_but_keep_their_detail_and_running_state() {
    for (detail, kind) in [
        (
            "Update failed: the old version is still installed (see the log)",
            "update_failed",
        ),
        ("Install failed (see the log)", "failed"),
        ("Warm-up failed (see the log)", "failed"),
        ("An unexpected failure with diagnostic details", "failed"),
    ] {
        for running in [false, true] {
            let job = Job {
                state: crate::job::JobState {
                    stage: detail.into(),
                    failed: true,
                    running,
                    ..Default::default()
                },
                ..Job::default()
            };
            let view = JobView::from(&job);
            assert_eq!(view.stage_kind, kind);
            assert_eq!(view.stage, crate::core::i18n::localize(detail));
            assert!(view.failed);
            assert_eq!(view.running, running);
            assert_eq!(job.state.stage, detail);
        }
    }
}

/// A time as the player's clock shows it (none where the system cannot say).
fn local_time(seconds: u64) -> Option<String> {
    crate::platform::local_time(seconds)
}

impl App {
    fn developer_view(&self) -> DeveloperView {
        let on = self.settings.saved.developer();
        let workspace = workspace();
        DeveloperView {
            on,
            allowed: crate::online::channels::developer_role(),
            keep_log_history: self.settings.saved.keep_log_history,
            verbose_builds: self.settings.saved.verbose_builds,
            diagnostics_builds: self.settings.saved.diagnostics_builds,
            logs_dir: workspace.join("logs").display().to_string(),
            kit_dir: on
                .then(|| crate::dev::kit::ensure(&workspace))
                .flatten()
                .map(|dir| dir.display().to_string()),
            tools: if on {
                crate::dev::tools::view()
            } else {
                Vec::new()
            },
            harness_on: self.settings.saved.harness_on,
            harness_last: (on && self.settings.saved.harness_on)
                .then(|| {
                    crate::dev::harness::results(&workspace, None, 1)
                        .into_iter()
                        .next()
                })
                .flatten()
                .map(|(file, verdict)| crate::dev::harness::Summary::of(file, &verdict)),
            agent_runner: on.then(|| {
                crate::dev::agent_runner::view(
                    self.settings.saved.agent_runner_on,
                    self.settings.saved.agent_runner_agent.as_deref(),
                    crate::dev::agent_runner::auto_approves(
                        self.settings.saved.agent_runner_auto_approve,
                        on,
                        self.settings.saved.agent_access,
                    ),
                )
            }),
        }
    }

    /// Finished work taken in, then everything the window shows.
    pub(crate) fn snapshot(&mut self) -> Snapshot {
        self.tick();
        let projects = self.library.projects.lock().unwrap().clone();
        if let Some(Ok(list)) = &projects {
            if !self.library.kept_synced {
                self.sync_kept(list);
                self.library.kept_synced = true;
            }
        }
        let (status, error, mut listed) = match projects {
            None => ("loading", None, Vec::new()),
            Some(Err(e)) => ("error", Some(e), Vec::new()),
            Some(Ok(list)) => ("ready", None, list),
        };
        // Installed projects the list does not carry (or not yet, while it loads) stay in the list.
        let kept = self.kept_missing(&listed);
        listed.extend(kept);
        // A build added from a folder on this PC shows as installed, as the actions see it.
        self.use_found_programs(&mut listed);
        // Developer mode's own build, below Dev.
        listed.extend(self.custom_build());
        let items: Vec<ProjectView> = listed.iter().map(|p| self.project_view(p)).collect();
        // Vice Mods VI reads the installed builds from the launcher's list (vicemods.json).
        self.sync_vicemods_list_now_and_then();
        let custom: Vec<ProjectView> = self
            .settings
            .saved
            .custom
            .clone()
            .iter()
            .map(|p| self.project_view(p))
            .collect();
        let job = JobView::from(&*self.jobs.job.lock().unwrap());
        if self.jobs.autoplay == crate::app::autoplay::Autoplay::Armed && status != "loading" {
            self.settle_autoplay(&custom, &items, self.job_running().0);
        }
        let searching = matches!(&*self.gamefiles.finding.lock().unwrap(), Some(None));
        Snapshot {
            version: env!("CARGO_PKG_VERSION"),
            locale: crate::core::i18n::current_tag(),
            locale_rtl: crate::core::i18n::current().is_some_and(|pack| pack.rtl),
            languages: crate::core::i18n::pack::list(),
            notice_accepted: self.settings.saved.notice_accepted >= NOTICE_VERSION,
            brand: BrandView {
                name: brand::NAME,
                team: localize(brand::TEAM),
                site: brand::SITE,
                site_label: brand::SITE_LABEL,
                support: brand::SUPPORT,
                support_label: brand::SUPPORT_LABEL,
                source: brand::SOURCE_URL,
                platform: std::env::consts::OS,
                portal: brand::portal_url(),
            },
            list: ListView {
                status,
                error: localize_opt(error.as_deref()),
                items,
            },
            custom,
            selected: self.settings.saved.selected.clone(),
            settings: SettingsView {
                proxy_url: self.settings.saved.proxy_url.clone(),
                game_dir: self.settings.saved.game_dir.clone(),
                nvidia: self.nvidia_view(),
                fsr_dll: self.settings.saved.fsr_dll.clone(),
                fsr_ok: self
                    .settings
                    .saved
                    .fsr_dll
                    .as_ref()
                    .is_none_or(|path| std::path::Path::new(path).is_file()),
                mac_runner: self.mac_runner_view(),
                workspace: workspace().display().to_string(),
                install_dir_custom: !self.settings.saved.install_dir.is_empty(),
                cache_dir: cache_root().display().to_string(),
                cache_dir_custom: !self.settings.saved.cache_dir.is_empty(),
                saves_dir: shared_saves()
                    .unwrap_or_else(|| workspace().join("data"))
                    .display()
                    .to_string(),
                saves_shared: !self.settings.saved.saves_dir.is_empty(),
                warm_before_play: self.settings.saved.warm_before_play,
                play_on_open: self.settings.saved.play_on_open,
                ingame_bar: self.settings.saved.ingame_bar,
                quit_hotkey: self.settings.saved.quit_hotkey.to_string(),
                pages_strict_handles: !self.settings.saved.pages_strict_handles_off,
                warm_pipelines: self.settings.saved.warm_pipelines,
                launch_args: self.settings.saved.launch_args.clone(),
                extra_env: self.settings.saved.extra_env.clone(),
                graphics: self.settings.saved.default_graphics(),
                gpu_filter: self.settings.saved.gpu_filter.min(2),
                show_nuked: self.settings.saved.show_nuked,
                list_sort: self.settings.saved.list_sort.min(5),
                include_exact_60_fps: self.settings.saved.include_exact_60_fps,
                share_sessions: self.settings.saved.sharing_sessions(),
                list_tier: self.settings.saved.list_tier.min(2),
                spec_ram_gb: self.settings.saved.spec_ram_gb,
                spec_vram_gb: self.settings.saved.spec_vram_gb,
                backgrounds_dir: crate::settings::backgrounds::folder().display().to_string(),
                skip_update_warning: self.settings.saved.skip_update_warning,
                save_protection: self.settings.saved.save_protection,
                agent_access: self.settings.saved.agent_access,
                developer: self.developer_view(),
                never_ask_share: self.settings.saved.never_ask_share,
                discord_presence: !self.settings.saved.discord_off,
                gameplay_telemetry: !self.settings.saved.gameplay_telemetry_off,
                controller_keys: controller_keys_view(&self.settings.saved),
                mods: mods_view(),
                ps_pads: PsPadsView {
                    on: self.settings.saved.ps_pads_on,
                    available: crate::play::pad_bridge::available(),
                },
                acknowledged: self.settings.saved.acknowledged.clone(),
                trusted: self.settings.saved.trusted.clone(),
                language: self.settings.saved.language.clone(),
            },
            offline: self.settings.saved.offline_folders(),
            files: FilesView {
                chosen: !self.settings.saved.game_dir.trim().is_empty(),
                ok: self.files_ok(),
                empty: self.gamefiles.empty,
                unplugged: self.gamefiles.unplugged,
                missing: self
                    .gamefiles
                    .files
                    .iter()
                    .filter(|f| !f.1)
                    .map(|f| f.0)
                    .collect(),
                searching,
                find_error: localize_opt(self.gamefiles.find_error.as_deref()),
            },
            tools: crate::build::tools::current().map(|t| ToolsView {
                ready: t.ready(),
                missing: t.missing().into_iter().map(localize).collect(),
            }),
            job,
            active_builds: self.jobs.builds.running(),
            bulk: self.jobs.bulk.as_ref().map(BulkView::from),
            updater: self.updater_view(),
            pending_move: self
                .settings
                .pending_move
                .as_ref()
                .map(|(a, b)| (a.display().to_string(), b.display().to_string())),
            presets: self.settings.saved.launch_presets.clone(),
            backgrounds: crate::settings::backgrounds::pictures()
                .iter()
                .map(|p| p.display().to_string())
                .collect(),
            system: self.services.system.lock().unwrap().clone(),
            autoplay: match &self.jobs.autoplay {
                crate::app::autoplay::Autoplay::Chosen(repo) => Some(repo.clone()),
                _ => None,
            },
            profile_prompt: crate::online::profiles::current(),
        }
    }

    /// The log from line `from` on (lines dropped from the buffer are skipped).
    pub(crate) fn log_from(&self, from: usize) -> LogView {
        self.project_log_from(None, from)
    }

    pub(crate) fn project_log_from(&self, repo: Option<&str>, from: usize) -> LogView {
        let job = match repo {
            Some(repo) => self.project_job(repo),
            None => Some(&self.jobs.job),
        };
        let Some(job) = job else {
            return LogView {
                from: 0,
                lines: Vec::new(),
                omitted: 0,
            };
        };
        let j = job.lock().unwrap();
        let start = from.max(j.state.omitted_log_lines);
        let skip = start - j.state.omitted_log_lines;
        LogView {
            from: start,
            lines: j.state.log.iter().skip(skip).cloned().collect(),
            omitted: j.state.omitted_log_lines,
        }
    }

    pub(crate) fn whole_log(&self, repo: Option<&str>) -> String {
        match repo {
            Some(repo) => self.project_job(repo),
            None => Some(&self.jobs.job),
        }
        .map(|job| job.lock().unwrap().state.log.join("\n"))
        .unwrap_or_default()
    }

    fn mac_runner_view(&self) -> MacRunnerView {
        if cfg!(target_os = "linux") {
            let choice = self.settings.saved.mac_runner.clone();
            let places = crate::play::runner::Places::here();
            return MacRunnerView {
                problem: localize_opt(
                    crate::play::runner::resolve_linux(&choice, &places)
                        .err()
                        .as_deref(),
                ),
                found_wine: places.wine().map(|wine| wine.display().to_string()),
                protons: places
                    .protons
                    .iter()
                    .map(|install| ProtonView {
                        path: install.path.display().to_string(),
                        name: install.name.clone(),
                    })
                    .collect(),
                choice,
                ..Default::default()
            };
        }
        if !cfg!(target_os = "macos") {
            return MacRunnerView::default();
        }
        let choice = self.settings.saved.mac_runner.clone();
        let streamline = std::path::Path::new(choice.streamline_dir.trim());
        MacRunnerView {
            problem: localize_opt(crate::play::runner::resolve(&choice).err().as_deref()),
            crossover: crate::play::runner::crossover_wine().is_some(),
            bottles: crate::play::runner::bottles(),
            found_wine: crate::play::runner::found_wine().map(|wine| wine.display().to_string()),
            streamline_ok: !choice.streamline_dir.trim().is_empty()
                && crate::play::streamline::present(
                    streamline,
                    &crate::play::streamline::needed(false, true),
                )
                .is_none(),
            choice,
            protons: Vec::new(),
        }
    }

    fn nvidia_view(&self) -> NvidiaView {
        let fetch = self.services.streamline.lock().unwrap().clone();
        let dir = crate::play::streamline::default_dir();
        NvidiaView {
            busy: fetch.busy,
            status: localize_opt(fetch.status.as_deref()),
            ready: crate::play::streamline::missing(
                &dir,
                &crate::play::streamline::needed(true, true),
            )
            .is_none(),
            got_mb: fetch.got >> 20,
            total_mb: fetch.total >> 20,
            dir: dir.display().to_string(),
        }
    }

    fn updater_view(&self) -> UpdaterView {
        // The release being installed, while it downloads, once it is ready and after a failure:
        // the window shows the update card only for a release it can name.
        let found = || {
            self.services
                .updater
                .release
                .as_ref()
                .map(|r| r.tag_name.clone())
        };
        let (state, tag, error) = match &self.services.updater.state {
            UpdaterState::Idle => ("idle", None, None),
            UpdaterState::Checking => ("checking", None, None),
            UpdaterState::Current => ("current", None, None),
            UpdaterState::Available(release) => ("available", Some(release.tag_name.clone()), None),
            UpdaterState::Downloading => ("downloading", found(), None),
            UpdaterState::Downloaded(_) => ("downloaded", found(), None),
            UpdaterState::Failed(error) => ("failed", found(), Some(localize(error))),
            UpdaterState::Limited(until) => (
                "failed",
                found(),
                Some(localize(&crate::selfupdate::limit_message(
                    *until,
                    crate::net::github::now(),
                ))),
            ),
        };
        let limited_until = match &self.services.updater.state {
            UpdaterState::Limited(until) => Some(until.saturating_mul(1000)),
            _ => None,
        };
        let (got, total) = self.services.updater.progress.read();
        UpdaterView {
            state,
            tag,
            error,
            restart_error: localize_opt(self.services.updater.restart_error.as_deref()),
            releases: crate::selfupdate::RELEASES,
            self_update: crate::selfupdate::INSTALLS_UPDATES,
            got,
            total,
            limited_until,
        }
    }

    pub(crate) fn project_view(&self, p: &Project) -> ProjectView {
        let on_disk = self.installed_on_disk(p);
        let state = match self.state_of(&p.repo) {
            Some(state) => state,
            // The picked project and installed ones are looked at closely (and
            // online); the rest only on disk, so opening the list stays quiet.
            None if on_disk || self.settings.saved.selected.as_deref() == Some(p.repo.as_str()) => {
                self.check_repo(&self.ctx, p);
                RepoState {
                    checking: true,
                    ..Default::default()
                }
            }
            None => RepoState::default(),
        };
        // While the first look runs, what is on disk already says installed or not.
        let installed = state.installed || (state.checking && on_disk);
        let standalone = p.runs_standalone();
        let runnable = !standalone
            || p.archive_exe.is_some()
            || rust_install(&p.repo).is_some_and(|i| i.executable.is_some());
        let key = project_key(&p.repo);
        let sessions = self.settings.saved.play_stats.sessions(&key);
        let build_identity = (installed && sessions.iter().any(|run| run.fps.is_some()))
            .then(|| crate::projects::installed::build_identity(p))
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
        let binary = p
            .archive_program()
            .or_else(|| p.local_exe.as_deref().map(PathBuf::from))
            .map(|path| match crate::platform::binary_kind(&path) {
                crate::platform::Binary::Windows => "windows",
                crate::platform::Binary::Native => "native",
                crate::platform::Binary::Script => "script",
                crate::platform::Binary::Unknown => "unknown",
            });
        let kind = if p.archive_exe.is_some() {
            "zip"
        } else if p.local_exe.is_some() {
            "local"
        } else {
            "git"
        };
        let owner = (kind == "git" && !p.repo.contains("://"))
            .then(|| p.repo.split('/').next().unwrap_or_default().to_owned());
        let web = p.web_url();
        let reported = self.reported(p);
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
            name: p.name.clone(),
            repo: p.repo.clone(),
            owner,
            gpu: p.gpu.clone(),
            fps: p.fps,
            personal_fps: stats.as_ref().and_then(|stats| stats.average_fps),
            playtime: stats.map(|stats| stats.playtime),
            sessions,
            build_job: self
                .jobs
                .builds
                .get(&p.repo)
                .map(|job| JobView::from(&*job.lock().unwrap())),
            render: p.render,
            verified: p.verified,
            favorite: self.settings.saved.favorites.contains(&key),
            summary: p.summary.clone(),
            highlights: p.highlights.clone(),
            blockers: p.blockers.clone(),
            branch: p.branch.clone(),
            branch_chosen: self.chosen_branch(&p.repo).is_some(),
            advice: self.advice_for(&p.repo, &effective),
            reported,
            commit_short,
            custom: p.custom,
            kind,
            binary,
            web_url: (kind == "git" && (web.starts_with("https://") || web.starts_with("http://")))
                .then_some(web),
            listing: p.listing.clone(),
            installed,
            checking: state.checking,
            built: state.built.clone(),
            build_identity,
            update: self.update_for(p),
            previous_build: crate::build::previous::previous_commit(&previous_dir(&p.repo)),
            release: crate::build::release::read(&target_dir(&p.repo)),
            own_launcher: state.own_launcher.clone(),
            standalone,
            runnable,
            single_player: installed && self.single_player_offered(&p.repo),
            launch_profile: installed
                .then(|| project_exe(p).ok())
                .flatten()
                .and_then(|exe| crate::play::profile::for_program(&exe))
                .map(|profile| profile.id),
            reshade: self.reshade_view(p, installed),
            vicemods: installed
                .then(|| {
                    self.vicemods_build_view(p, crate::mods::vicemods_status::cached().as_deref())
                })
                .flatten(),
            activity: state.activity.as_ref().map(|a| ActivityView {
                updated_ago: localize(&a.updated_ago()),
                updated_when: localize(&a.ago()),
                pending: localize_opt(a.pending_label()),
                new_install: a.new_install,
                last_run: a.last_run.and_then(local_time),
                warm_up: a.warm_up_pending(),
            }),
            launch: LaunchView {
                args: launch.and_then(|l| l.args.clone()),
                switches,
                script_options: launch.and_then(|l| l.script_options),
                script_state,
                selected_preset: launch.and_then(|l| l.selected_preset.clone()),
                graphics: self.settings.saved.graphics_for(&p.repo),
                graphics_override: launch.is_some_and(|l| l.graphics.is_some()),
                keep_game_settings: launch.is_some_and(|l| l.keep_game_settings),
                prepare_shaders: launch.is_some_and(|l| l.prepare_shaders),
                prepare_pipelines: launch.is_some_and(|l| l.prepare_pipelines),
                notes: launch.map(|l| l.notes.clone()).unwrap_or_default(),
            },
        }
    }

    /// The memory `p`'s summary and lists report. Reading the text is about half of
    /// a snapshot's cost, and the text changes only with the project list.
    fn reported(&self, p: &Project) -> reported::Reported {
        use std::hash::{Hash, Hasher};
        let texts = || {
            std::iter::once(p.summary.as_str())
                .chain(p.highlights.iter().chain(&p.blockers).map(String::as_str))
        };
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        texts().for_each(|t| t.hash(&mut hasher));
        let key = hasher.finish();
        let mut cache = self.library.reported_cache.lock().unwrap();
        if let Some((hash, found)) = cache.get(&p.repo) {
            if *hash == key {
                return *found;
            }
        }
        let found = reported::parse(texts());
        cache.insert(p.repo.clone(), (key, found));
        found
    }

    /// Whether `p` is installed, from disk, looked up again every 2 seconds.
    pub(crate) fn installed_on_disk(&self, p: &Project) -> bool {
        let mut cache = self.library.installed_cache.lock().unwrap();
        if let Some((at, installed)) = cache.get(&p.repo) {
            if at.elapsed().as_secs_f32() < 2.0 {
                return *installed;
            }
        }
        let installed = p
            .archive_program()
            .is_some_and(|exe| crate::platform::is_program(&exe))
            || p.local_exe
                .as_deref()
                .is_some_and(|exe| Path::new(exe).is_file())
            || (p.is_git() && project_installed(&p.repo));
        cache.insert(p.repo.clone(), (Instant::now(), installed));
        installed
    }
}

impl App {
    /// Chooses play on open's game once the list is there: the installed one played last (or
    /// the only one), among those that can play now. Nothing when a job already runs.
    fn settle_autoplay(&mut self, custom: &[ProjectView], items: &[ProjectView], busy: bool) {
        let files_ok = self.files_ok();
        let candidates: Vec<(String, Option<u64>)> = custom
            .iter()
            .chain(items)
            .filter(|v| v.installed && v.runnable && (v.standalone || files_ok))
            .map(|v| (v.repo.clone(), crate::app::autoplay::last_run(&v.repo)))
            .collect();
        self.jobs.autoplay = match crate::app::autoplay::choose(&candidates) {
            Some(repo) if !busy => crate::app::autoplay::Autoplay::Chosen(repo),
            _ => crate::app::autoplay::Autoplay::Off,
        };
    }
}
