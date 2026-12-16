// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher itself, without a window: the project list, installs,
//! builds, Play, saves, the settings and the background job. The window
//! (src/main.rs and the web UI in ../src) asks it for a snapshot and sends
//! it actions (src/commands.rs); it says when something changed through
//! [`Ctx`].
//!
//! No game files are included or downloaded: the player supplies their own.

use crate::core::dirs::{
    cache_root, default_workspace, has_projects, move_dir, project_cache, project_data,
    project_state, repo_dir, set_cache_dir, set_install_dir, set_saves_dir, shared_saves,
    target_dir, workspace, PROJECT_PARTS,
};
use crate::core::notify::Ctx;
// R4: the parts moved out so far, until launcher.rs is gone.
#[allow(unused_imports)]
use crate::build::{
    cargo::*, download::*, failures::*, git::*, install::*, output::*, rust::*, uninstall::*,
};
use crate::core::text::{project_key, slug, split_args};
#[allow(unused_imports)]
use crate::gamefiles::{check::*, required::*, search::*};
use crate::platform::hide_window;
use crate::play::OnlineServer;
#[allow(unused_imports)]
use crate::projects::installed::*;
use crate::projects::links::parse_git_link;
use crate::projects::list::{custom_build_project, fetch_projects};
#[cfg(test)]
use crate::projects::model::test_project;
use crate::projects::{Listing, Project};
use crate::settings::legacy::legacy_workspace;
use crate::settings::saved::NOTICE_VERSION;
use crate::settings::{
    GraphicsSettings, LaunchPreset, MemorySaver, OfflineFolder, OutputResolution, ProjectLaunch,
    Saved,
};
use crate::{
    build_activity, build_zip, core::brand, diagnose, fullscreen, own_launcher, previous, release,
    saves, script_preset, tools, updater,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

mod actions;
mod autoplay;
pub(crate) use autoplay::plain_start;
mod bulk;
#[cfg(all(test, windows))]
mod bulk_tests;
mod find_actions;
#[cfg(all(test, windows))]
mod parallel_install_tests;
mod presets;
mod reported;
mod reshade_actions;
mod save_import;
mod start_fixes;
mod version_pick;
mod vicemods_actions;
mod view;

pub(crate) use actions::{Action, Outcome, SaveChoice};
pub(crate) use view::{LogView, Snapshot};

#[cfg(test)]
#[test]
pub(crate) fn switches_from_the_projects_own_script_are_told_from_the_players() {
    let mut saved = Saved::default();
    let preset = LaunchPreset {
        name: "play".into(),
        args: String::new(),
        switches: Some("VICTORY_ASYNC_SUBMIT=1".into()),
        script_options: Some(script_preset::Options::default()),
        projects: Vec::new(),
        repo_script: Some("play".into()),
    };
    let mut launch = ProjectLaunch::default();
    presets::apply_to_profile(
        &mut saved.launch_presets,
        &mut launch,
        "owner/revictory",
        preset,
    )
    .unwrap();
    saved
        .project_launch
        .insert("owner/revictory".into(), launch);
    assert!(saved.script_switches("owner/revictory"));
    assert!(!saved.script_switches("owner/other"));
    // The player changed them: then they are the player's.
    saved
        .project_launch
        .get_mut("owner/revictory")
        .unwrap()
        .switches = Some("VICTORY_ASYNC_SUBMIT=1\nVICTORY_EXPERIMENT=1".into());
    assert!(!saved.script_switches("owner/revictory"));
}

#[cfg(test)]
#[test]
pub(crate) fn keeping_the_game_settings_leaves_the_render_variables_unset() {
    let root = std::env::temp_dir().join(format!("vl-keep-f1-{}", std::process::id()));
    let mut launch = test_launch(root.clone());
    launch.series_s = true;
    launch.output = OutputResolution::P1080;
    let project = test_project();
    let names = |launch: &Launch| {
        let mut c = Command::new("victory");
        victory_env(&mut c, &project, launch);
        c.get_envs()
            .map(|(key, _)| key.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    };
    assert!(names(&launch)
        .iter()
        .any(|key| key == "VICTORY_RENDER_SCALE"));
    launch.keep_game_settings = true;
    let kept = names(&launch);
    assert!(!kept.iter().any(|key| key == "VICTORY_RENDER_SCALE"
        || key == "VICTORY_OUTPUT"
        || key == "VICTORY_OWN_UPSCALER"));
}

/// The background job (download, build, play): what every area shares (job/), what it leaves
/// for the window, and what a Play and a developer run keep with it.
#[derive(Default)]
pub(crate) struct Job {
    pub(crate) state: crate::job::JobState,
    pub(crate) process: crate::job::JobProcess,
    /// What the job leaves for the window to apply on its next look ([`App::apply_job_results`]).
    pub(crate) results: Vec<JobResult>,
    pub(crate) play: crate::play::PlaySession,
    pub(crate) dev: DevJob,
}

impl crate::job::JobParts for Job {
    fn state(&mut self) -> &mut crate::job::JobState {
        &mut self.state
    }
    fn process(&mut self) -> &mut crate::job::JobProcess {
        &mut self.process
    }
}

/// What a developer run and a test harness run keep with the job.
#[derive(Default)]
pub(crate) struct DevJob {
    /// A developer run (Kind::DevRun): run_with_output records its command and output.
    pub(crate) dev_run: bool,
    /// The developer run's live log file, while its program runs.
    pub(crate) dev_live: Option<crate::dev_run::LiveLog>,
    /// A test harness run (Kind::Harness): the scenario's watch over the game's own start.
    pub(crate) harness: Option<Arc<crate::harness::Live>>,
    /// The last harness run's verdict, and its file once written.
    pub(crate) harness_verdict: Option<(crate::harness::Verdict, Option<PathBuf>)>,
}

/// What a job leaves for the window. At most one of each kind is kept: a newer one replaces it.
pub(crate) enum JobResult {
    /// A build imported from a ZIP.
    ImportedProject(Box<Project>),
    /// Why a ZIP could not be imported; shown until the player dismisses it.
    ImportError(String),
    /// The imported build whose archive was removed.
    RemovedArchive(String),
    /// The project whose download found its repository taken down (#282).
    TakenDown(String),
    /// A game folder the fixer found: the window moves the setting to it.
    FixedGameDir(String),
    /// Settings a fixer lowered (project, settings), applied to the saved project on the next look.
    AdjustedGraphics((String, GraphicsSettings)),
    /// Switches a repo's own docs recommend (project, switches): merged into the saved project
    /// on the next look.
    AdjustedSwitches((String, Vec<(String, String)>)),
}

/// For each kind of [`JobResult`]: read it, take it, and set (or clear) it.
macro_rules! job_results {
    ($($variant:ident($ty:ty): $get:ident, $get_mut:ident, $take:ident, $set:ident;)*) => {
        #[allow(dead_code)]
        impl Job {
            $(
                pub(crate) fn $get(&self) -> Option<&$ty> {
                    self.results.iter().find_map(|r| match r {
                        JobResult::$variant(v) => Some(v),
                        _ => None,
                    })
                }

                pub(crate) fn $get_mut(&mut self) -> Option<&mut $ty> {
                    self.results.iter_mut().find_map(|r| match r {
                        JobResult::$variant(v) => Some(v),
                        _ => None,
                    })
                }

                pub(crate) fn $take(&mut self) -> Option<$ty> {
                    let i = self
                        .results
                        .iter()
                        .position(|r| matches!(r, JobResult::$variant(_)))?;
                    match self.results.remove(i) {
                        JobResult::$variant(v) => Some(v),
                        _ => None,
                    }
                }

                pub(crate) fn $set(&mut self, value: Option<$ty>) {
                    self.$take();
                    if let Some(v) = value {
                        self.results.push(JobResult::$variant(v));
                    }
                }
            )*
        }
    };
}

job_results! {
    ImportedProject(Box<Project>): imported_project, imported_project_mut, take_imported_project, set_imported_project;
    ImportError(String): import_error, import_error_mut, take_import_error, set_import_error;
    RemovedArchive(String): removed_archive, removed_archive_mut, take_removed_archive, set_removed_archive;
    TakenDown(String): taken_down, taken_down_mut, take_taken_down, set_taken_down;
    FixedGameDir(String): fixed_game_dir, fixed_game_dir_mut, take_fixed_game_dir, set_fixed_game_dir;
    AdjustedGraphics((String, GraphicsSettings)): adjusted_graphics, adjusted_graphics_mut, take_adjusted_graphics, set_adjusted_graphics;
    AdjustedSwitches((String, Vec<(String, String)>)): adjusted_switches, adjusted_switches_mut, take_adjusted_switches, set_adjusted_switches;
}

/// How a project is started, read from the settings when its job starts.
/// The warm-up and Play share it, so the warm-up fills the cache Play reads.
#[derive(Clone)]
pub(crate) struct Launch {
    pub(crate) save_protection: bool,
    pub(crate) game_dir: PathBuf,
    /// The player's FSR upscaler DLL, if one is set (see [`set_streamline_switches`]).
    fsr_dll: Option<PathBuf>,
    /// On a Mac through a runner with MetalFX on: the player's Streamline folder, for DLSS through MetalFX.
    metalfx: Option<PathBuf>,
    series_s: bool,
    scale: f32,
    output: OutputResolution,
    /// `VICTORY_*` lines: the player's switches and the graphics fixes.
    extra: String,
    use_script_defaults: bool,
    foxhound_preset: bool,
    /// The switches are the project's own play script's, unchanged ([`Saved::script_switches`]).
    script_switches: bool,
    keep_game_settings: bool,
    /// A ROME VI build: prepare its shaders before Play; build the pipelines when preparing.
    prepare_shaders: bool,
    prepare_pipelines: bool,
    fullscreen: bool,
    warm_first: bool,
    pipelines: bool,
    /// Show the in-game bar over the game (ingame_bar.rs).
    ingame_bar: bool,
    /// The keys that close the game from inside it (quit_hotkey.rs).
    quit_hotkey: crate::quit_hotkey::Setting,
    /// A channel build's Play: strict handle checks in the sandbox that draws server pages
    /// (`ROMEVI_PAGES_STRICT_HANDLES`); on unless the player turned them off.
    pages_strict_handles: bool,
    /// The Vice Mods VI preset Play starts the build with, through the app; None plays clean.
    vicemods_preset: Option<String>,
    args: Vec<String>,
    program_args: Vec<String>,
    /// The project's settings, so a fix can lower them and have them saved.
    graphics: GraphicsSettings,
    /// The first video card's maker, for the driver page.
    pub(crate) gpu_vendor: Option<&'static str>,
    /// What the PC is, for the advice conditions (known_problems.rs).
    pub(crate) hardware: crate::known_problems::Hardware,
    /// The main card's video memory (the player's own figure first), for a project's Linux
    /// env preset (env_preset.rs).
    vram_gb: Option<f64>,
    /// Developer mode: keep this job's log in `logs/history/` too.
    log_history: bool,
    /// Developer mode: verbose Cargo output and full Rust backtraces.
    pub(crate) verbose: bool,
    /// Developer mode: the project's diagnostics build where it has one.
    pub(crate) diagnostics: bool,
    /// The program of a build found on this PC (found_programs), which Install updates where
    /// it is from its release (found_update.rs).
    pub(crate) found_exe: Option<PathBuf>,
    /// A channel build's Play: the server it joins (Join), without which it does not start.
    server: Option<OnlineServer>,
    /// A channel build's Play in Developer mode without a server: the plain game (its package's
    /// `launch.ps1 -SinglePlayer`), no framework and no online mode ("Launch single-player").
    single_player: bool,
}

/// The game files `victory translate --cache` reads shaders from (those that exist are passed).
pub(crate) const WARM_FILES: &[&str] = &[
    "shaders.rpf",
    EXE_NAME,
    "XboxBvhBuilder.dll",
    "amd_fidelityfx_upscaler_xbox.dll",
];

#[cfg(test)]
mod tests {
    use super::split_args;

    #[test]
    fn f1_menu_lines_are_the_switches_that_apply_at_the_next_play() {
        let text = "VICTORY_DLSS=1\nVICTORY_DLSS_MODE=quality\nnot a switch\nvictory_lower=1\nVICTORY_FRAMEGEN_X=2\n";
        assert_eq!(
            super::f1_menu_switches(text),
            vec![
                ("VICTORY_DLSS".to_string(), "1".to_string()),
                ("VICTORY_DLSS_MODE".to_string(), "quality".to_string()),
                ("VICTORY_FRAMEGEN_X".to_string(), "2".to_string()),
            ]
        );
    }

    #[test]
    fn rtx_generation_reads_the_card_name_as_neptune_does() {
        use super::rtx_generation;
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 4060"), 40);
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 5090"), 50);
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 3050 Ti"), 30);
        assert_eq!(rtx_generation("NVIDIA GeForce GTX 1080"), 0);
        assert_eq!(rtx_generation("RTX 4060x"), 0);
        assert_eq!(rtx_generation("AMD Radeon RX 7900 XT"), 0);
    }

    #[test]
    fn streamline_switches_are_set_only_where_neptune_would_set_them() {
        use super::streamline_switches;
        let rtx40 = [(Some("nvidia"), "NVIDIA GeForce RTX 4060".to_string())];
        let menu = |text: &str| super::f1_menu_switches(text);
        let dir = std::env::temp_dir().join(format!("vl-streamline-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        // DLSS asked, NVIDIA's files not there: off, and the note names the missing file.
        let dlss = menu("VICTORY_DLSS=1\nVICTORY_DLSS_MODE=quality\n");
        let (env, notes) = streamline_switches(&dlss, "", &rtx40, true, true, false, &dir);
        assert!(env.is_empty());
        assert!(
            notes
                .iter()
                .any(|n| n.contains("sl.interposer.dll is not in")),
            "{notes:?}"
        );

        // With the files: DLSS on, with the menu's mode.
        let files = crate::streamline::needed(true, true);
        for file in &files {
            std::fs::write(dir.join(file), b"").unwrap();
        }
        crate::streamline::record_for_tests(&dir, &files);
        let (env, _) = streamline_switches(&dlss, "", &rtx40, true, true, false, &dir);
        assert!(env.contains(&("VICTORY_DLSS".to_string(), "1".to_string())));
        assert!(env.contains(&("VICTORY_DLSS_MODE".to_string(), "quality".to_string())));
        assert!(env.iter().any(|(name, _)| name == "VICTORY_STREAMLINE_DIR"));
        assert!(!env.iter().any(|(name, _)| name == "VICTORY_FRAMEGEN"));

        // Frame generation needs draw threads; without them it is off.
        let frames = menu("VICTORY_FRAMEGEN=1\nVICTORY_FRAMEGEN_X=3\n");
        let (env, notes) = streamline_switches(&frames, "", &rtx40, true, true, false, &dir);
        assert!(env.is_empty());
        assert!(
            notes.iter().any(|n| n.contains("Extra draw threads")),
            "{notes:?}"
        );

        // With draw threads, an RTX 40 card gets 2x (3x needs RTX 50).
        let (env, notes) =
            streamline_switches(&frames, "VICTORY_THIN=1", &rtx40, true, true, false, &dir);
        assert!(env.contains(&("VICTORY_FRAMEGEN".to_string(), "1".to_string())));
        assert!(env.contains(&("VICTORY_FRAMEGEN_X".to_string(), "2".to_string())));
        assert!(
            notes
                .iter()
                .any(|n| n.contains("more than 2x needs an RTX 50")),
            "{notes:?}"
        );

        // No NVIDIA card, or the player's own Launch options name the switches: nothing is set.
        let amd = [(Some("amd"), "AMD Radeon RX 7900 XT".to_string())];
        let (env, notes) = streamline_switches(&dlss, "", &amd, true, true, false, &dir);
        assert!(env.is_empty());
        assert!(
            notes.iter().any(|n| n.contains("no NVIDIA RTX card")),
            "{notes:?}"
        );
        let (env, _) =
            streamline_switches(&dlss, "VICTORY_DLSS=0", &rtx40, true, true, false, &dir);
        assert!(env.is_empty());

        // The menu's DLSS off and frame generation off: nothing to do, no note.
        let off = menu("VICTORY_DLSS=0\nVICTORY_FRAMEGEN=0\n");
        let (env, notes) = streamline_switches(&off, "", &rtx40, true, true, false, &dir);
        assert!(env.is_empty() && notes.is_empty());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn dlss_runs_through_metalfx_on_a_mac_with_the_players_own_files() {
        use super::streamline_switches;
        let apple = [(Some("apple"), "Apple M5 (Unified Memory)".to_string())];
        let menu = |text: &str| super::f1_menu_switches(text);
        let dir = std::env::temp_dir().join(format!("vl-metalfx-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dlss = menu("VICTORY_DLSS=1\nVICTORY_DLSS_MODE=balanced\nVICTORY_FRAMEGEN=1\n");

        // Without MetalFX, a Mac gets nothing (NVIDIA's files are checked on Windows only).
        let (env, notes) = streamline_switches(&dlss, "", &apple, false, true, false, &dir);
        assert!(env.is_empty());
        assert!(
            notes.iter().any(|n| n.contains("checked on Windows only")),
            "{notes:?}"
        );

        // With MetalFX but an empty folder: off, and the note names the missing file.
        let (env, notes) = streamline_switches(&dlss, "", &apple, false, true, true, &dir);
        assert!(env.is_empty());
        assert!(notes.iter().any(|n| n.contains("is not in")), "{notes:?}");

        // With the files there (no record needed): DLSS on with the menu's mode; frame generation off.
        for file in crate::streamline::needed(false, true) {
            std::fs::write(dir.join(file), b"").unwrap();
        }
        let (env, notes) = streamline_switches(&dlss, "", &apple, false, true, true, &dir);
        assert!(env.contains(&("VICTORY_DLSS".to_string(), "1".to_string())));
        assert!(env.contains(&("VICTORY_DLSS_MODE".to_string(), "balanced".to_string())));
        assert!(!env.iter().any(|(name, _)| name == "VICTORY_FRAMEGEN"));
        assert!(
            notes
                .iter()
                .any(|n| n.contains("frame generation does not run through MetalFX")),
            "{notes:?}"
        );
        assert!(
            notes
                .iter()
                .any(|n| n.contains("through MetalFX, with the Streamline files")),
            "{notes:?}"
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn launch_arguments_split_at_spaces_and_keep_quotes_together() {
        assert_eq!(split_args(""), Vec::<String>::new());
        assert_eq!(split_args("  --strict   "), ["--strict"]);
        assert_eq!(
            split_args("--strict -- -windowed"),
            ["--strict", "--", "-windowed"]
        );
        assert_eq!(
            split_args(r#"-- -name "two words" """#),
            ["--", "-name", "two words", ""]
        );
    }
}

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
    projects: ProjectsSlot,
    pub(crate) job: Arc<Mutex<Job>>,
    builds: ProjectBuilds,
    next_generation: u64,
    /// The same job for several projects, one after another (bulk.rs).
    pub(crate) bulk: Option<bulk::Bulk>,
    files: Vec<(&'static str, bool)>,
    files_for: String,
    /// A new install folder waiting for "move the projects there?" (from, to).
    pub(crate) pending_move: Option<(PathBuf, PathBuf)>,
    /// The folder the files were checked in was empty.
    empty: bool,
    /// The game's drive is not connected (an external SSD that is unplugged).
    unplugged: bool,
    /// When the game files were last looked at.
    files_checked: Option<Instant>,
    /// Whether the kept installs were checked against the list that is loaded now.
    kept_synced: bool,
    /// The drive search: `None` idle, `Some(None)` searching, `Some(Some(r))` done.
    finding: FindingSlot,
    /// What is known about each project's install, by repo.
    repos: Arc<Mutex<std::collections::HashMap<String, RepoState>>>,
    /// When every installed project was last checked for updates.
    last_auto_check: Option<Instant>,
    started: Instant,
    /// Why the last drive search found no game.
    pub(crate) find_error: Option<String>,
    /// Says that something changed, so the window asks for a new snapshot.
    pub(crate) ctx: Ctx,
    /// Which projects are on disk, and when that was looked at.
    installed_cache: Arc<Mutex<std::collections::HashMap<String, (Instant, bool)>>>,
    /// The memory each project's text reports, with a hash of that text: read again only when it changes.
    reported_cache: Mutex<std::collections::HashMap<String, (u64, reported::Reported)>>,
    /// The player's PC, once it was looked at (in the background at start).
    pub(crate) system: Arc<Mutex<Option<crate::system::SystemInfo>>>,
    /// The system's languages in order of preference, as the window reported them.
    pub(crate) system_languages: Vec<String>,
    /// Projects whose download found the repository taken down this session (#282), by key.
    taken_down: std::collections::BTreeSet<String>,
    /// Play on open, for this start (autoplay.rs).
    pub(crate) autoplay: autoplay::Autoplay,
    /// The server Join asked for, taken by the Play it starts.
    join: Option<OnlineServer>,
    /// Developer mode's "Launch single-player" asked for the plain game, taken by the Play it
    /// starts.
    single_player: bool,
}

#[derive(Default)]
pub(crate) struct ProjectBuilds(std::collections::BTreeMap<String, Arc<Mutex<Job>>>);

impl ProjectBuilds {
    fn key(repo: &str) -> String {
        // Use the install folder identity, including Windows' case insensitivity.
        slug(repo).to_ascii_lowercase()
    }

    fn get(&self, repo: &str) -> Option<&Arc<Mutex<Job>>> {
        self.0.get(&Self::key(repo))
    }

    fn start(&mut self, repo: &str, generation: u64) -> Option<Arc<Mutex<Job>>> {
        if self
            .get(repo)
            .is_some_and(|job| job.lock().unwrap().state.running)
        {
            return None;
        }
        let job = Arc::new(Mutex::new(Job {
            state: crate::job::JobState {
                running: true,
                generation,
                repo: Some(repo.to_owned()),
                ..Default::default()
            },
            ..Job::default()
        }));
        self.0.insert(Self::key(repo), job.clone());
        Some(job)
    }

    fn running(&self) -> usize {
        self.0
            .values()
            .filter(|job| job.lock().unwrap().state.running)
            .count()
    }
}

#[test]
pub(crate) fn parallel_builds_reserve_each_install_folder_and_keep_separate_logs() {
    let mut builds = ProjectBuilds::default();
    let first = builds.start("owner/example", 1).unwrap();
    let second = builds.start("owner/other", 2).unwrap();
    assert!(builds.start("Owner/EXAMPLE", 3).is_none());
    first.lock().unwrap().state.log.push("first".into());
    second.lock().unwrap().state.log.push("second".into());
    assert_eq!(builds.running(), 2);
    assert_eq!(
        builds
            .get("owner/example")
            .unwrap()
            .lock()
            .unwrap()
            .state
            .log,
        ["first"]
    );
    assert_eq!(
        builds.get("owner/other").unwrap().lock().unwrap().state.log,
        ["second"]
    );
    first.lock().unwrap().state.running = false;
    assert_eq!(builds.running(), 1);
    assert!(builds.start("owner/example", 3).is_some());
}

/// How often installed projects are checked for updates: every 15 minutes.
pub(crate) const AUTO_CHECK_SECS: f64 = 15.0 * 60.0;

/// A project's own launcher: its name, and whether it is on this PC or comes with its release.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct OwnLauncher {
    pub name: String,
    pub ready: bool,
}

/// What the background job does.
#[derive(Clone, PartialEq)]
pub(crate) enum Kind {
    Install,
    Play(saves::LaunchSave),
    Uninstall,
    /// Shaders into the cache ahead of time, without playing.
    Warm,
    /// A ROME VI build's shaders prepared by its package (`bin\prepare-shaders.ps1`).
    PrepareShaders,
    /// A ROME VI build's runtimes (`bin\runtimes.json`) repaired: the required ones, or the one
    /// component named (an optional one is installed).
    Runtimes(Option<String>),
    /// Known problems: fix and verify them without playing.
    Fix,
    /// The player's "Clear shader cache" (opt-in), through the same fix step as Fix.
    ClearCache,
    /// Swap the installed build with the previous one (previous.rs).
    Rollback,
    /// Developer mode's "Run in console": one start the way Play does it, with no session
    /// record, its output kept live in a file and its command saved as a script (dev_run.rs).
    DevRun,
    /// Developer mode's test harness (harness.rs): a developer run watched by a scenario, which
    /// stops it and writes a verdict.
    Harness(Box<crate::harness::Scenario>),
    /// Open the project's own launcher, fetching it from the release first (own_launcher.rs).
    OwnLauncher,
    /// Set the NVIDIA driver's shader heap for a launch profile's program (larp's
    /// `nv-profile`), as administrator.
    ShaderHeap,
}

/// The folder ReShade goes in for `p` (reshade.rs): its program's, for a build started through
/// a launch profile (larp, which loads `dxgi.dll` from beside it), on Windows only. None for
/// every other build: VIctory is not known to load a `dxgi.dll` from beside its program.
pub(crate) fn reshade_dir(p: &Project) -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let exe = project_exe(p).ok()?;
    crate::launch_profile::for_program(&exe)?;
    exe.parent().map(Path::to_path_buf)
}

/// The launcher's own folder for a build's ReShade: its record and a copy of every file it put
/// beside the program. Inside the build's target folder, so Uninstall takes it too.
pub(crate) fn reshade_store(repo: &str) -> PathBuf {
    target_dir(repo).join("reshade")
}

/// After a job that may have replaced the program folder (an update, a reinstall, a restore),
/// and before Play: ReShade's files go back from the launcher's copy (reshade.rs, `follow`).
pub(crate) fn follow_reshade(job: &Arc<Mutex<Job>>, p: &Project) {
    let Some(dir) = reshade_dir(p) else {
        return;
    };
    if let Some(line) = crate::reshade::follow(&dir, &reshade_store(&p.repo)) {
        job.lock().unwrap().state.log.push(line);
    }
}

/// The name a launcher goes by: its file's name without the extension, and without what a
/// release adds after it (`XSEmuLauncher-windows.zip` is XSEmuLauncher).
pub(crate) fn launcher_name(file: &str) -> String {
    let stem = Path::new(file)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let cut = stem
        .find(['-', '_', ' '])
        .filter(|at| stem[..*at].to_ascii_lowercase().contains("launcher"));
    cut.map_or(stem.clone(), |at| stem[..at].to_owned())
}

/// The installed project's own launcher: on this PC, else in its latest release (not looked
/// for online when the project was taken down).
pub(crate) fn own_launcher_of(p: &Project) -> Option<OwnLauncher> {
    let target = target_dir(&p.repo);
    let play = project_exe(p).ok();
    if let Some(program) = own_launcher::installed(&target, play.as_deref()) {
        let name = program.file_name()?.to_string_lossy().into_owned();
        return Some(OwnLauncher {
            name: launcher_name(&name),
            ready: true,
        });
    }
    if p.off_github() || p.local_exe.is_some() {
        return None;
    }
    let repo = release::github_repo(&p.repo)?;
    let latest = release::latest(&repo).ok().flatten()?;
    let installed_from = release::read(&target).map(|record| record.asset);
    let asset = own_launcher::in_release(&latest.assets, installed_from.as_deref())?;
    Some(OwnLauncher {
        name: launcher_name(&asset.name),
        ready: false,
    })
}

/// Opens the project's own launcher, fetching it from the latest release when it is not on
/// this PC or a newer one is out. It runs beside ROME VI; the job ends once it starts.
pub(crate) fn open_own_launcher(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
) -> Result<(), String> {
    let target = target_dir(&p.repo);
    let play = project_exe(p).ok();
    let say = |line: String| job.lock().unwrap().state.log.push(line);
    let mut program = own_launcher::installed(&target, play.as_deref());
    let online = (!p.off_github() && p.local_exe.is_none())
        .then(|| release::github_repo(&p.repo))
        .flatten();
    if let Some(repo) = online {
        match release::latest(&repo) {
            Ok(Some(latest)) => {
                let installed_from = release::read(&target).map(|record| record.asset);
                let asset = own_launcher::in_release(&latest.assets, installed_from.as_deref());
                // A launcher the project installed itself is used as it is; one fetched from
                // an older release is fetched again.
                let stale = own_launcher::fetched_tag(&target).is_some_and(|tag| tag != latest.tag);
                if let Some(asset) = asset.filter(|_| program.is_none() || stale) {
                    stage(job, ctx, msg_str!("Downloading the project's own launcher"));
                    say(format!(
                        "Getting {} from release {}.",
                        asset.name, latest.tag
                    ));
                    let beside = play
                        .as_deref()
                        .and_then(Path::parent)
                        .map_or_else(|| target.clone(), Path::to_path_buf);
                    program = Some(own_launcher::fetch(
                        asset,
                        &latest.tag,
                        &target,
                        &beside,
                        &say,
                    )?);
                }
            }
            Ok(None) => {}
            // Offline, or GitHub busy: a launcher already here still opens.
            Err(error) if program.is_some() => {
                say(format!("Could not look at its release: {error}"))
            }
            Err(error) => return Err(error),
        }
    }
    let program = program
        .ok_or_else(|| String::from(msg_str!("This project has no launcher of its own.")))?;
    stage(job, ctx, msg_str!("Opening the project's own launcher"));
    let (exe, dir) = crate::platform::program_for(&program);
    let mut command = Command::new(&exe);
    command.current_dir(dir.unwrap_or_else(|| {
        program
            .parent()
            .map_or_else(|| target.clone(), Path::to_path_buf)
    }));
    crate::runner::adapt(&mut command);
    say(format!("Opening {}.", program.display()));
    match command.spawn() {
        Ok(_) => Ok(()),
        // A launcher that asks for administrator rights goes through Windows' prompt.
        // The job waits for the player's answer, so a No is said, not silently dropped.
        Err(error) if crate::platform::needs_elevation(&error) => {
            say(format!(
                "{} asks for administrator rights: opening it through Windows' administrator prompt.",
                program.display()
            ));
            start_elevated_detached(command, launcher_name(&program.to_string_lossy()))
        }
        Err(error) => Err(format!("Could not open {}: {error}", program.display())),
    }
}

/// Starts `command`'s program as administrator, after Windows asks the player, and returns
/// once it started (it runs on beside ROME VI). Err with a plain message when the player
/// answered No, or Windows could not start it.
pub(crate) fn start_elevated_detached(command: Command, name: String) -> Result<(), String> {
    let (sender, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let started = sender.clone();
        let result = crate::platform::run_elevated(&command, move |_| {
            let _ = started.send(Ok(()));
        });
        let failed = match result {
            Ok(Some(_)) => return,
            Ok(None) => msg!("{name} needs administrator rights, and Windows' prompt was answered No, so it was not started. Open it again and choose Yes to start it."),
            Err(error) => format!("could not start {name} as administrator: {error}"),
        };
        let _ = sender.send(Err(failed));
    });
    // The first answer: started, or why not. A thread that ended without one started it.
    answer.recv().unwrap_or(Ok(()))
}

/// The cache folder a run of `repo` gets: [`project_cache`], unless that is inside the game
/// folder (a workspace placed in it), which builds refuse to keep the game files untouched (#244);
/// then the default workspace's cache, else one in the system's temporary folder.
pub(crate) fn run_cache(repo: &str, game_dir: &Path) -> PathBuf {
    start_fixes::cache_outside_game(
        project_cache(repo),
        game_dir,
        &[
            default_workspace().join("cache").join(slug(repo)),
            std::env::temp_dir().join("romevi-cache").join(slug(repo)),
        ],
    )
}

impl App {
    fn import_build_zip(&mut self, ctx: &Ctx, input: PathBuf) {
        if self.builds.running() > 0 {
            return;
        }
        let name = input
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Imported build")
            .to_owned();
        let job = self.job.clone();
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
                let mut id = [0; 16];
                SystemRandom::new()
                    .fill(&mut id)
                    .map_err(|_| msg_str!("Could not create a build ID."))?;
                let hex: String = id.iter().map(|byte| format!("{byte:02x}")).collect();
                let repo = format!("archive://{hex}");
                std::fs::create_dir_all(workspace().join("repos"))
                    .map_err(|error| error.to_string())?;
                let folder = repo_dir(&repo);
                // The archive's hash is the build's identity (the same ZIP is the same build).
                let archive_hash = crate::session_record::sha256_file(&input);
                // A program is ready to play. A source tree is not built yet: Install builds it,
                // as it builds a linked repo, so nothing is recorded as built here.
                let executable = match build_zip::extract(&input, &folder, &[name.as_str()])? {
                    build_zip::Extracted::Program(exe) => Some(exe),
                    build_zip::Extracted::Source => {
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
                        .and_then(|_| build_activity::BuildActivity::record_build(&target, false))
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
    fn without_background(ctx: Ctx, saved: Saved) -> App {
        App {
            saved,
            updater: updater::Updater::default(),
            streamline: Arc::new(Mutex::new(crate::streamline::Fetch::default())),
            reshade: Arc::new(Mutex::new(crate::reshade::Work::default())),
            projects: Arc::new(Mutex::new(None)),
            job: Arc::new(Mutex::new(Job::default())),
            builds: ProjectBuilds::default(),
            next_generation: 0,
            join: None,
            single_player: false,
            bulk: None,
            files: Vec::new(),
            files_for: String::new(),
            pending_move: None,
            empty: false,
            unplugged: false,
            files_checked: None,
            kept_synced: false,
            finding: Arc::new(Mutex::new(None)),
            repos: Arc::new(Mutex::new(std::collections::HashMap::new())),
            last_auto_check: None,
            started: Instant::now(),
            find_error: None,
            ctx,
            installed_cache: Arc::new(Mutex::new(std::collections::HashMap::new())),
            reported_cache: Mutex::new(std::collections::HashMap::new()),
            system: Arc::new(Mutex::new(None)),
            system_languages: Vec::new(),
            taken_down: Default::default(),
            autoplay: Default::default(),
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
        self.system
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|system| system.gpus.first())
            .map(|gpu| match gpu.vendor {
                crate::system::Vendor::Nvidia => "nvidia",
                crate::system::Vendor::Amd => "amd",
                crate::system::Vendor::Intel => "intel",
                _ => "other",
            })
    }

    pub(crate) fn new(ctx: Ctx, mut saved: Saved) -> App {
        crate::romevi::online::set_gameplay_telemetry(!saved.gameplay_telemetry_off);
        crate::controller_keys::configure(saved.controller_keys_on, &saved.controller_key_bindings);
        crate::pad_bridge::configure(saved.ps_pads_on);
        if saved.render_scale <= 0.0 {
            saved.render_scale = 0.5;
        }
        let mut app = App::without_background(ctx.clone(), saved);
        crate::core::i18n::pack::load_all();
        app.apply_language();
        if !app.saved.defaults_set {
            app.saved.defaults_set = true;
            app.saved.fix_8gb = true;
            app.saved.bright_shadows = true;
            app.saved.series_s = true;
            app.saved.render_scale = 0.5;
        }
        if app.saved.install_dir.trim().is_empty() && !has_projects(&default_workspace()) {
            if let Some(old) = legacy_workspace() {
                app.saved.install_dir = old.display().to_string();
            }
        }
        crate::core::dirs::apply(&crate::core::dirs::Folders {
            install: &app.saved.install_dir,
            cache: &app.saved.cache_dir,
            saves: &app.saved.saves_dir,
        });
        // Folders an uninstall moved aside before the launcher closed are deleted now.
        empty_trash_in_background();
        app.updater.check(&ctx);
        app.refresh_projects(&ctx);
        let (system, system_ctx) = (app.system.clone(), ctx.clone());
        std::thread::spawn(move || {
            let info = crate::system::detect();
            *system.lock().unwrap() = Some(info);
            system_ctx.request_repaint();
        });
        let job = app.job.clone();
        std::thread::spawn(move || {
            let _ = tools::detect();
            job.lock().unwrap().state.stage = String::new();
            ctx.request_repaint();
        });
        app
    }

    fn refresh_projects(&mut self, ctx: &Ctx) {
        *self.projects.lock().unwrap() = None;
        self.kept_synced = false;
        let (slot, ctx) = (self.projects.clone(), ctx.clone());
        let developer = self.saved.developer();
        std::thread::spawn(move || {
            let r = fetch_projects(developer);
            *slot.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
    }

    fn check_files(&mut self) {
        // Looked at again every few seconds, so a drive pulled out while the launcher is open shows up.
        let fresh = self
            .files_checked
            .is_some_and(|at| at.elapsed() < FILES_RECHECK);
        let same = self.files_for == self.saved.game_dir && !self.files.is_empty();
        if same && fresh {
            return;
        }
        // Walking the folder tree only when the folder changed or Play asked; the drive-letter lookup is cheap.
        let walk = !same || self.files_checked.is_none();
        self.files_checked = Some(Instant::now());
        let chosen = !self.saved.game_dir.trim().is_empty();
        let mut dir = normalize_dir(&self.saved.game_dir);
        // The exe in a folder under the one given: that folder is the game's.
        // Or the same folder on another drive, when the drive letter changed.
        if chosen && !dir.join(EXE_NAME).is_file() {
            let below = if walk { find_game_in(&dir, 2) } else { None };
            if let Some(found) = below.or_else(|| find_moved_game(&dir)) {
                dir = found;
            }
        }
        let text = dir.display().to_string();
        if chosen && text != self.saved.game_dir {
            self.saved.game_dir = text;
        }
        self.unplugged = chosen && !drive_connected(&dir);
        self.empty = chosen
            && !self.unplugged
            && std::fs::read_dir(&dir)
                .map(|mut d| d.next().is_none())
                .unwrap_or(true);
        self.files = REQUIRED
            .iter()
            .map(|f| (*f, chosen && !self.unplugged && dir.join(f).is_file()))
            .collect();
        self.files_for = self.saved.game_dir.clone();
    }

    fn files_ok(&self) -> bool {
        !self.files.is_empty() && self.files.iter().all(|f| f.1)
    }

    fn all_projects(&self) -> Vec<Project> {
        let guard = self.projects.lock().unwrap();
        let list: &[Project] = match &*guard {
            Some(Ok(list)) => list,
            _ => &[],
        };
        // Only ROME VI's channels: no repos added by link, ZIPs or builds found on the PC.
        let mut v: Vec<Project> = list.to_vec();
        self.use_found_programs(&mut v);
        v.extend(self.custom_build());
        // A branch the player chose replaces the feed's, for install, update and the version check.
        for p in v.iter_mut().filter(|p| p.is_git()) {
            if let Some(chosen) = self.chosen_branch(&p.repo) {
                p.branch = Some(chosen.to_owned());
            }
        }
        v
    }

    /// Developer mode's own build, when one is chosen and its folder still holds a package. Keeps
    /// `romevi::channels`' copy of the folder current for the free functions (play, settings).
    pub(crate) fn custom_build(&self) -> Option<Project> {
        let dir = self
            .saved
            .custom_build
            .as_deref()
            .filter(|_| self.saved.developer())
            .map(PathBuf::from);
        crate::romevi::channels::set_custom_package(dir);
        crate::romevi::channels::custom_package().map(|dir| custom_build_project(&dir))
    }

    /// Takes the installs the list has now into `saved.kept`, as the list has them.
    fn sync_kept(&mut self, list: &[Project]) {
        self.saved.kept = keep_installed(&self.saved.kept, list, project_installed);
    }

    /// Kept installs the list does not carry (dropped, or taken down and left out).
    /// A program found on this PC (Add a build › On this PC) plays where it is, unless the
    /// launcher installed the project itself since. For the actions and the window's list alike.
    fn use_found_programs(&self, projects: &mut [Project]) {
        let mut data = std::collections::BTreeMap::new();
        for p in projects.iter_mut().filter(|p| p.is_git()) {
            let key = project_key(&p.repo);
            if let Some(exe) = self.saved.found_programs.get(&key) {
                if !repo_dir(&p.repo).exists() {
                    p.local_exe = Some(exe.clone());
                    if let Some(dir) = Path::new(exe).parent() {
                        data.insert(key, dir.join("data"));
                    }
                }
            }
        }
        crate::core::dirs::set_found_data(data);
    }

    fn kept_missing(&self, list: &[Project]) -> Vec<Project> {
        self.saved
            .kept
            .iter()
            .filter(|k| {
                !list
                    .iter()
                    .any(|p| project_key(&p.repo) == project_key(&k.repo))
            })
            .cloned()
            .collect()
    }

    /// The branch the player chose for `repo`, if any.
    fn chosen_branch(&self, repo: &str) -> Option<&str> {
        self.saved
            .branches
            .iter()
            .find(|(saved, _)| project_key(saved) == project_key(repo))
            .map(|(_, branch)| branch.as_str())
    }

    /// Looks again at `p`'s install and the newest version online.
    fn check_repo(&self, ctx: &Ctx, p: &Project) {
        {
            let mut m = self.repos.lock().unwrap();
            let e = m.entry(p.repo.clone()).or_default();
            if e.checking {
                return;
            }
            e.checking = true;
        }
        let (repos, ctx, p) = (self.repos.clone(), ctx.clone(), p.clone());
        std::thread::spawn(move || {
            let st = repo_state(&p);
            repos.lock().unwrap().insert(p.repo.clone(), st);
            ctx.request_repaint();
        });
    }

    fn state_of(&self, repo: &str) -> Option<RepoState> {
        self.repos.lock().unwrap().get(repo).cloned()
    }

    /// Resolve endpoints here, never trust a webview-supplied base or head.
    pub(crate) fn update_notes_key(&self, repo: &str) -> Option<crate::update_notes::Key> {
        let p = self.all_projects().into_iter().find(|p| p.repo == repo)?;
        // A release install's versions are tags, not commits to compare; so are a found build's.
        if p.local_exe.is_some()
            || release::read(&target_dir(repo)).is_some_and(|r| r.kind != release::Kind::Repo)
        {
            return None;
        }
        let head = self.update_for(&p)?;
        let base = std::fs::read_to_string(built_file(repo))
            .ok()?
            .trim()
            .to_owned();
        Some((p.repo, p.branch, base, head))
    }

    /// A newer version online than the one installed, and not put off.
    fn update_for(&self, p: &Project) -> Option<String> {
        if let Some(exe) = self.found_program_of(p) {
            return self.found_update_for(p, exe);
        }
        if !p.is_git() {
            return None;
        }
        // Not while this project is being installed or updated.
        if self
            .builds
            .get(&p.repo)
            .is_some_and(|job| job.lock().unwrap().state.running)
        {
            return None;
        }
        {
            let j = self.job.lock().unwrap();
            if j.state.running && j.state.repo.as_deref() == Some(p.repo.as_str()) {
                return None;
            }
        }
        let remote = self.state_of(&p.repo)?.remote?;
        // What is installed now, from disk: a check that started before the
        // last update finished must not bring the old version back.
        if !project_installed(&p.repo) {
            return None;
        }
        let built = std::fs::read_to_string(built_file(&p.repo))
            .ok()
            .map(|s| s.trim().to_string());
        let newer = built.as_deref() != Some(remote.as_str());
        let later = self
            .saved
            .later
            .iter()
            .any(|(r, c)| r == &p.repo && c == &remote);
        (newer && !later).then_some(remote)
    }

    /// The program of `p` when it plays from a build found on this PC (found_programs).
    pub(crate) fn found_program_of<'a>(&self, p: &'a Project) -> Option<&'a str> {
        let exe = p.local_exe.as_deref()?;
        (self
            .saved
            .found_programs
            .get(&project_key(&p.repo))
            .map(String::as_str)
            == Some(exe))
        .then_some(exe)
    }

    /// A newer release than the found build's version (found_update.rs), and not put off.
    fn found_update_for(&self, p: &Project, exe: &str) -> Option<String> {
        if self.job.lock().unwrap().state.running
            && self.job.lock().unwrap().state.repo.as_deref() == Some(p.repo.as_str())
        {
            return None;
        }
        if !Path::new(exe).is_file() {
            return None;
        }
        let state = self.state_of(&p.repo)?;
        let (built, remote) = (state.built?, state.remote?);
        let later = self
            .saved
            .later
            .iter()
            .any(|(r, c)| r == &p.repo && c == &remote);
        (crate::found_update::is_newer(&remote, &built) && !later).then_some(remote)
    }

    /// Development only: whether the current job runs, and its stage.
    pub(crate) fn job_running(&self) -> (bool, String) {
        let job = self.job.lock().unwrap();
        (
            job.state.running || self.builds.running() > 0,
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
    pub(crate) fn harness_verdict(&self) -> Option<(crate::harness::Verdict, Option<PathBuf>)> {
        self.job.lock().unwrap().dev.harness_verdict.clone()
    }

    fn project_job(&self, repo: &str) -> Option<&Arc<Mutex<Job>>> {
        if let Some(build) = self.builds.get(repo) {
            return Some(build);
        }
        (self.job.lock().unwrap().state.repo.as_deref() == Some(repo)).then_some(&self.job)
    }

    /// Development only: whether the project list has arrived.
    pub(crate) fn list_ready(&self) -> bool {
        self.projects
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|list| list.is_ok())
    }

    fn start(&mut self, ctx: &Ctx, p: Project, kind: Kind) {
        if self.job.lock().unwrap().state.running {
            return;
        }
        self.next_generation += 1;
        let job = if kind == Kind::Install {
            let Some(job) = self.builds.start(&p.repo, self.next_generation) else {
                return;
            };
            job
        } else {
            if self.builds.running() > 0 {
                return;
            }
            self.builds.0.remove(&ProjectBuilds::key(&p.repo));
            self.job.clone()
        };
        let found_exe = self.found_program_of(&p).map(PathBuf::from);
        let updating = kind == Kind::Install && (project_installed(&p.repo) || found_exe.is_some());
        let skip_save_io = (updating || kind == Kind::Rollback) && !self.saved.save_protection;
        {
            let mut j = job.lock().unwrap();
            let last: Vec<String> =
                if j.state.log.is_empty() || j.state.repo.as_deref() != Some(p.repo.as_str()) {
                    if skip_save_io {
                        Vec::new()
                    } else {
                        // After a restart, the last run's output is read from where the crash saved it.
                        std::fs::read_to_string(project_state(&p.repo).join("last-run.txt"))
                            .map(|text| text.lines().map(str::to_owned).collect())
                            .unwrap_or_default()
                    }
                } else {
                    j.state.log.iter().rev().take(800).rev().cloned().collect()
                };
            *j = Job {
                state: crate::job::JobState {
                    running: true,
                    generation: self.next_generation,
                    stage: msg_str!("Starting").into(),
                    repo: Some(p.repo.clone()),
                    last_log: last,
                    ..Default::default()
                },
                play: crate::play::PlaySession {
                    play_stats: matches!(kind, Kind::Play(_))
                        .then(|| self.saved.play_stats.clone()),
                    ..Default::default()
                },
                dev: DevJob {
                    dev_run: matches!(kind, Kind::DevRun | Kind::Harness(_)),
                    ..Default::default()
                },
                ..Default::default()
            };
        }
        // A channel build whose game settings nobody has chosen yet: set up for this PC first.
        if matches!(kind, Kind::Play(_)) {
            if let Some(line) = self.auto_configure(&p) {
                job.lock().unwrap().state.log.push(line);
            }
        }
        let settings = self.saved.project_launch.get(&project_key(&p.repo));
        let (args, extra) = self.saved.launch_overrides(&p.repo);
        let graphics = self.saved.graphics_for(&p.repo);
        let gpu_vendor = self.gpu_vendor();
        let mut launch = Launch {
            save_protection: self.saved.save_protection,
            game_dir: PathBuf::from(&self.saved.game_dir),
            series_s: graphics.series_s,
            scale: graphics.render_scale,
            output: graphics.output,
            extra,
            use_script_defaults: settings.is_some_and(|settings| {
                settings.switches.is_some() && settings.script_options.is_some()
            }),
            foxhound_preset: settings.is_some_and(|settings| {
                settings.confirmed_repo_script.as_deref() == Some("play-foxhound")
            }),
            script_switches: self.saved.script_switches(&p.repo),
            keep_game_settings: self
                .saved
                .project_launch
                .get(&project_key(&p.repo))
                .is_some_and(|launch| launch.keep_game_settings),
            prepare_shaders: settings.is_some_and(|settings| settings.prepare_shaders),
            prepare_pipelines: settings.is_some_and(|settings| settings.prepare_pipelines),
            fullscreen: graphics.fullscreen,
            warm_first: self.saved.warm_before_play,
            pipelines: self.saved.warm_pipelines,
            ingame_bar: self.saved.ingame_bar,
            quit_hotkey: self.saved.quit_hotkey,
            pages_strict_handles: !self.saved.pages_strict_handles_off,
            vicemods_preset: matches!(kind, Kind::Play(_))
                .then(|| self.vicemods_play_preset(&p))
                .flatten(),
            args,
            program_args: settings
                .and_then(|settings| settings.args.as_deref())
                .map(split_args)
                .unwrap_or_default(),
            graphics,
            gpu_vendor,
            hardware: self.hardware(),
            vram_gb: self.saved.spec_vram_gb.or_else(|| {
                self.system
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|system| crate::system::main_gpu(&system.gpus))
                    .and_then(|gpu| gpu.vram_gb)
            }),
            fsr_dll: self.saved.fsr_dll.as_ref().map(PathBuf::from),
            metalfx: {
                crate::runner::apply(&self.saved.mac_runner);
                crate::runner::metalfx_dir()
            },
            log_history: self.saved.developer() && self.saved.keep_log_history,
            verbose: self.saved.developer() && self.saved.verbose_builds,
            diagnostics: self.saved.developer() && self.saved.diagnostics_builds,
            found_exe,
            server: if matches!(kind, Kind::Play(_)) {
                self.join.take()
            } else {
                None
            },
            single_player: matches!(kind, Kind::Play(_))
                && std::mem::take(&mut self.single_player)
                && self.saved.developer(),
        };
        let (ctx, repos) = (ctx.clone(), self.repos.clone());
        let installed_cache = self.installed_cache.clone();
        let system = self.system.lock().unwrap().clone();
        let sharing = (self.saved.sharing_sessions(), self.private_text());
        let preset = settings
            .and_then(|settings| settings.selected_preset.as_deref())
            .map(|name| recorded_preset(&self.saved.launch_presets, name));
        // What the saved log must not hold: the folders the player chose, and a local program's.
        let mut chosen = self.saved.chosen_dirs();
        chosen.extend(
            p.local_exe
                .as_deref()
                .and_then(|exe| Path::new(exe).parent())
                .map(|dir| dir.to_string_lossy().into_owned()),
        );
        std::thread::spawn(move || {
            // An update, a rollback or a removal replaces the build's folder, where Vice Mods VI's
            // larp loader keeps its saves: they go to the save backups first.
            if (kind == Kind::Install && updating)
                || matches!(kind, Kind::Uninstall | Kind::Rollback)
            {
                keep_modded_saves(&job, &p);
            }
            let r = match &kind {
                Kind::Install => install(&job, &ctx, &p, updating, &mut launch)
                    .inspect(|()| follow_reshade(&job, &p))
                    .inspect(|()| restore_launcher_profile(&p)),
                Kind::Play(choice) => {
                    let r = play(&job, &ctx, &p, &mut launch, choice);
                    if let Some(record) =
                        finish_session(&job, &p, &launch, system.as_ref(), preset.as_deref())
                    {
                        keep_and_share(&job, &p, record, sharing.0, &sharing.1);
                    }
                    r
                }
                Kind::Uninstall => uninstall(&job, &ctx, &p),
                Kind::Warm => warm(&job, &ctx, &p, &launch),
                Kind::PrepareShaders => {
                    prepare_channel_shaders(&job, &ctx, &p, &launch).and_then(|r| r)
                }
                Kind::Runtimes(name) => runtimes_job(&job, &ctx, &p, name.as_deref()),
                Kind::Fix => fix_known_problems(&job, &ctx, &p, &mut launch),
                Kind::ClearCache => clear_shader_cache_job(&job, &ctx, &p, &mut launch),
                Kind::Rollback => rollback(&job, &ctx, &p, launch.save_protection)
                    .inspect(|()| follow_reshade(&job, &p))
                    .inspect(|()| restore_launcher_profile(&p)),
                // No finish_session: a developer run is not a played session.
                Kind::DevRun => play(&job, &ctx, &p, &mut launch, &saves::LaunchSave::Continue),
                Kind::Harness(scenario) => harness_run(&job, &ctx, &p, &mut launch, scenario),
                Kind::OwnLauncher => open_own_launcher(&job, &ctx, &p),
                Kind::ShaderHeap => shader_heap_job(&job, &ctx, &p, &launch),
            };
            // The kinds that start the game (record_play_spawn): Discord is told it ended.
            if matches!(kind, Kind::Play(_) | Kind::DevRun | Kind::Harness(_)) {
                crate::discord::stopped_playing();
            }
            {
                let mut j = job.lock().unwrap();
                j.process.pid = None;
                j.process.stoppable = false;
                match r {
                    _ if j.process.stopped => j.state.stage = msg_str!("Stopped").into(),
                    Ok(()) => {
                        if kind == Kind::Uninstall && p.archive_exe.is_some() {
                            j.set_removed_archive(Some(p.repo.clone()));
                        }
                        j.state.stage = match kind {
                            Kind::Install if updating => msg_str!("Updated: ready to play").into(),
                            Kind::Install => msg_str!("Installed: ready to play").into(),
                            Kind::Play(_) => {
                                if p.runs_standalone() {
                                    msg_str!("Program closed").into()
                                } else {
                                    msg_str!("Game closed").into()
                                }
                            }
                            Kind::Uninstall => msg_str!("Uninstalled").into(),
                            Kind::Warm => msg_str!("Shaders warmed up: ready to play").into(),
                            Kind::PrepareShaders => {
                                msg_str!("Shaders prepared: ready to play").into()
                            }
                            Kind::Runtimes(_) => msg_str!("Runtimes checked and in place").into(),
                            Kind::Fix => {
                                msg_str!("Checked: everything a known fix covers is in place")
                                    .into()
                            }
                            Kind::Rollback => {
                                msg_str!("Restored the previous build: ready to play").into()
                            }
                            Kind::ClearCache => msg_str!("Shader cache cleared").into(),
                            Kind::DevRun => msg_str!("Developer run ended").into(),
                            Kind::Harness(_) => msg_str!("Test harness: passed").into(),
                            Kind::OwnLauncher => {
                                msg_str!("The project's own launcher is open").into()
                            }
                            Kind::ShaderHeap => msg_str!("NVIDIA shader heap set").into(),
                        }
                    }
                    Err(e) => {
                        j.state.failed = true;
                        j.state.stage = match kind {
                            Kind::Install if updating => msg_str!(
                                "Update failed: the old version is still installed (see the log)"
                            )
                            .into(),
                            Kind::Install => msg_str!("Install failed (see the log)").into(),
                            Kind::Warm => msg_str!("Warm-up failed (see the log)").into(),
                            Kind::PrepareShaders => {
                                msg_str!("Preparing the shaders failed (see the log)").into()
                            }
                            Kind::Runtimes(_) => {
                                msg_str!("Repairing the runtimes failed (see the log)").into()
                            }
                            Kind::Fix => msg_str!("Fix and verify failed (see the log)").into(),
                            Kind::Rollback => msg_str!("Restore failed (see the log)").into(),
                            Kind::DevRun => msg_str!("Developer run failed (see the log)").into(),
                            Kind::Harness(_) => {
                                msg_str!("Test harness: did not pass (see the verdict)").into()
                            }
                            Kind::ClearCache => {
                                msg_str!("Clearing the shader cache failed (see the log)").into()
                            }
                            Kind::OwnLauncher => msg_str!(
                                "The project's own launcher could not be opened (see the log)"
                            )
                            .into(),
                            Kind::ShaderHeap => {
                                msg_str!("Setting the NVIDIA shader heap failed (see the log)")
                                    .into()
                            }
                            _ => msg_str!("Failed").into(),
                        };
                        j.state.log.push(format!("ERROR: {e}"));
                    }
                }
            }
            // The output stays on disk for `log <repo>` after the window closes (logs\<slug>.log).
            let final_stage = job.lock().unwrap().state.stage.clone();
            // The game folder the job used, which a fixer may have moved from the saved one.
            chosen.push(launch.game_dir.to_string_lossy().into_owned());
            let private = crate::report::private_text(&workspace(), chosen);
            // The verdict's file goes in the log too.
            if matches!(kind, Kind::Harness(_)) {
                write_harness_verdict(&job, &p, &private);
            }
            let output = job.lock().unwrap().state.log.clone();
            crate::job::log::write(
                &workspace(),
                &slug(&p.repo),
                &final_stage,
                &output,
                &private,
                matches!(kind, Kind::Play(_)),
                launch.log_history,
            );
            if matches!(
                kind,
                Kind::Install | Kind::Uninstall | Kind::Rollback | Kind::OwnLauncher
            ) {
                let st = repo_state(&p);
                repos.lock().unwrap().insert(p.repo.clone(), st);
                // The window's short-lived answer from disk is stale now: an uninstall can finish
                // within the two seconds it is kept.
                installed_cache.lock().unwrap().remove(&p.repo);
            } else if matches!(kind, Kind::Play(_)) && p.local_exe.is_none() {
                if let Some(state) = repos.lock().unwrap().get_mut(&p.repo) {
                    state.activity = build_activity::BuildActivity::read(&target_dir(&p.repo));
                }
            }
            job.lock().unwrap().state.running = false;
            ctx.request_repaint();
        });
    }
}

pub(crate) fn stage(job: &Arc<Mutex<Job>>, ctx: &Ctx, s: &str) {
    let mut j = job.lock().unwrap();
    j.state.stage = s.to_string();
    j.state.progress.reset();
    j.state.log.push(format!("== {s}"));
    ctx.request_repaint();
}

#[test]
pub(crate) fn build_changes_only_read_the_active_save_when_enabled() {
    // Install and shared save folders are process-wide settings.
    const CHILD: &str = "ROMEVI_TEST_SAVE_PROTECTION";
    if std::env::var_os(CHILD).is_none() {
        let root = std::env::temp_dir().join(format!("romevi-save-opt-in-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let result = Command::new(std::env::current_exe().unwrap())
            .env(CHILD, &root)
            .args([
                "--exact",
                "launcher::build_changes_only_read_the_active_save_when_enabled",
                "--nocapture",
            ])
            .output()
            .unwrap();
        std::fs::remove_dir_all(root).unwrap();
        assert!(
            result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    let root = PathBuf::from(std::env::var_os(CHILD).unwrap());
    set_install_dir(root.to_str().unwrap());
    let project = Project {
        repo: "archive://fixture".into(),
        ..test_project()
    };
    let data = project_data(&project.repo);
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("active-save"), b"invalid").unwrap();
    let ctx = Ctx::new(|| {});
    let job = Arc::new(Mutex::new(Job::default()));
    let mut launch = test_launch(root.join("no-game"));
    for enabled in [false, true] {
        launch.save_protection = enabled;
        let update = install(&job, &ctx, &project, true, &mut launch).unwrap_err();
        let revert = rollback(&job, &ctx, &project, enabled).unwrap_err();
        if enabled {
            assert!(update.contains("Invalid active save profile"), "{update}");
            assert_eq!(update, revert);
        } else {
            assert!(
                update.contains("imported source folder is missing"),
                "{update}"
            );
            assert_eq!(revert, "No previous build is kept for this project.");
        }
    }
    assert!(!root.join("checkpoints").exists());
}

#[cfg(test)]
pub(crate) fn test_launch(dir: PathBuf) -> Launch {
    Launch {
        save_protection: false,
        game_dir: dir,
        keep_game_settings: false,
        prepare_shaders: false,
        prepare_pipelines: false,
        series_s: true,
        scale: 0.5,
        output: OutputResolution::Default,
        extra: String::new(),
        use_script_defaults: false,
        foxhound_preset: false,
        script_switches: false,
        fullscreen: false,
        warm_first: false,
        pipelines: false,
        ingame_bar: false,
        quit_hotkey: crate::quit_hotkey::Setting::default(),
        pages_strict_handles: true,
        vicemods_preset: None,
        args: Vec::new(),
        program_args: Vec::new(),
        graphics: GraphicsSettings {
            series_s: true,
            render_scale: 0.5,
            fix_8gb: true,
            bright_shadows: true,
            fullscreen: false,
            output: OutputResolution::Default,
            memory: MemorySaver::Normal,
            runtime: Default::default(),
        },
        gpu_vendor: Some("nvidia"),
        hardware: Default::default(),
        vram_gb: None,
        fsr_dll: None,
        metalfx: None,
        log_history: false,
        verbose: false,
        diagnostics: false,
        found_exe: None,
        server: None,
        single_player: false,
    }
}

#[test]
pub(crate) fn an_out_of_memory_fix_lowers_and_records_the_settings() {
    let job = Arc::new(Mutex::new(Job::default()));
    let p = test_project();
    let mut launch = test_launch(PathBuf::from("x"));
    launch.graphics.series_s = false;
    launch.graphics.fix_8gb = false;
    launch.graphics.render_scale = 0.75;
    launch.graphics.output = OutputResolution::P2160;
    launch.series_s = false;
    launch.scale = 0.75;
    launch.output = OutputResolution::P2160;

    fix_graphics(&job, &p, &mut launch, true).unwrap();
    assert_eq!(launch.graphics.render_scale, 0.25);
    assert!(launch.graphics.fix_8gb && launch.graphics.series_s);
    assert_eq!(launch.graphics.output, OutputResolution::P1080);
    assert!(launch.extra.contains("VICTORY_TEXTURE_DROP_MIPS"));
    let saved = job.lock().unwrap().take_adjusted_graphics();
    assert_eq!(saved.map(|(_, g)| g.render_scale), Some(0.25));
}

#[test]
pub(crate) fn a_repo_switch_replaces_a_players_value_and_keeps_other_lines() {
    let merged = merge_switches(
        "VICTORY_OTHER=1\nVICTORY_BVH_BUILDER=1\nVICTORY_LAST=2",
        &[("VICTORY_BVH_BUILDER".into(), "0".into())],
    );
    assert_eq!(
        merged,
        "VICTORY_OTHER=1\nVICTORY_BVH_BUILDER=0\nVICTORY_LAST=2"
    );
    assert!(merged.contains("VICTORY_OTHER=1"));
}

#[test]
pub(crate) fn a_broken_cache_is_deleted_and_checked() {
    let p = Project {
        repo: format!("test/broken-cache-{}", std::process::id()),
        ..test_project()
    };
    let dir = workspace().join("cache").join(slug(&p.repo));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("pipelines")).unwrap();
    std::fs::write(dir.join("pipelines").join("host-pipelines.bin"), b"bad").unwrap();
    let job = Arc::new(Mutex::new(Job::default()));

    let done = fix_cache(&p, &job, Path::new("")).unwrap();
    assert!(done.contains("Deleted"));
    assert!(!dir.exists());
}

/// Ends every process whose program lives under `dir` (the game and the runner).
pub(crate) fn stop_programs_under(dir: &Path) {
    crate::platform::stop_programs_under(dir);
}

/// Checks a program can run here: a native or script file, with its execute
/// bit, not under quarantine. Fixes what it can and says what the player can
/// do when it cannot. A macOS `.app` bundle is handed back as it is.
pub(crate) fn runnable(path: PathBuf) -> Result<PathBuf, String> {
    let bundle = path.extension().is_some_and(|ext| ext == "app") && path.is_dir();
    if !bundle && !path.is_file() {
        return Err(format!(
            "{} is missing: install the build again.",
            path.display()
        ));
    }
    if !bundle {
        if crate::platform::binary_kind(&path) == crate::platform::Binary::Windows
            && cfg!(target_os = "macos")
            && crate::runner::current().is_none()
        {
            let program = path.display();
            return Err(msg!(
                "{program} is a Windows program. Choose a runner (CrossOver or Wine) in Settings under Windows builds on this Mac, or build the project from source on macOS."
            ));
        }
        if crate::platform::binary_kind(&path) == crate::platform::Binary::Windows
            && cfg!(target_os = "linux")
            && crate::runner::current().is_none()
        {
            return Err(crate::runner::NO_PROTON.to_owned());
        }
        crate::platform::make_executable(&path);
        if crate::platform::is_quarantined(&path) {
            crate::platform::clear_quarantine(&path);
            if crate::platform::is_quarantined(&path) {
                return Err(format!(
                    "macOS still holds {} in quarantine. Allow it in System Settings > Privacy & Security, or run: xattr -dr com.apple.quarantine \"{}\"",
                    path.display(),
                    path.display()
                ));
            }
        }
    }
    Ok(path)
}

/// The program `p` runs with: its build (under whatever name the project gives it), or a
/// build already on this PC.
pub(crate) fn project_exe(p: &Project) -> Result<PathBuf, String> {
    let exe = p
        .archive_program()
        .or_else(|| p.local_exe.as_ref().map(PathBuf::from))
        .unwrap_or_else(|| installed_exe(&p.repo));
    if crate::platform::is_program(&exe) {
        Ok(exe)
    } else {
        Err("this project is not installed yet: press Install".into())
    }
}

/// The environment victory.exe runs with, the same for the warm-up and for
/// Play: the project's own env vars (from its scripts/play.ps1) first, then
/// the mode, its data and cache folders, and the player's switches.
/// The `VICTORY_OUTPUT` a start sends: the chosen output size, but none on Series S (see
/// [`victory_env`]), where the title keeps its own.
pub(crate) fn output_switch(l: &Launch) -> Option<String> {
    if l.series_s {
        return None;
    }
    l.output.dimensions()
}

#[cfg(test)]
#[test]
pub(crate) fn series_s_starts_keep_the_titles_output_size() {
    let mut l = test_launch(std::env::temp_dir());
    l.output = OutputResolution::P1440;
    l.series_s = true;
    assert_eq!(
        output_switch(&l),
        None,
        "#237: Series S with 2560x1440 stopped at start"
    );
    l.series_s = false;
    assert_eq!(output_switch(&l).as_deref(), Some("2560x1440"));
    l.output = OutputResolution::Default;
    assert_eq!(output_switch(&l), None);
}

pub(crate) fn victory_env(c: &mut Command, p: &Project, l: &Launch) {
    // A ZIP build's program, or one in the repo's own files: its folder and launch scripts.
    let shipped = p.archive_program().or_else(|| {
        release::read(&target_dir(&p.repo))
            .filter(|r| r.kind == release::Kind::Repo)
            .map(|_| installed_exe(&p.repo))
    });
    if let Some(program) = shipped {
        if let Some(directory) = program.parent() {
            c.current_dir(directory);
            if !l.use_script_defaults {
                for (key, value) in build_zip::launch_defaults(directory) {
                    c.env(key, value);
                }
                // A fork's own launch .bat (RAZDA4A XEN.bat) carries its tuned settings.
                for (key, value) in build_zip::batch_defaults(directory) {
                    c.env(key, value);
                }
            }
        }
    }
    // The game's folder is always named, so the runtime never has to guess it (the player's own VICTORY_ lines below still win).
    c.env("VICTORY_GAME_DIR", &l.game_dir);
    // Developer mode: a crash prints its whole backtrace into the log (the player's own lines still win).
    if l.verbose {
        c.env("RUST_BACKTRACE", "full");
    }
    if !l.use_script_defaults {
        for (k, v) in detect_launch_env(&repo_dir(&p.repo)) {
            c.env(&k, &v);
        }
    }
    if !l.keep_game_settings {
        if l.series_s {
            c.env("VICTORY_OWN_UPSCALER", "1");
            c.env("VICTORY_RENDER_SCALE", format!("{:.2}", l.scale));
        }
        // Not on Series S: the output-size patch was worked out on Series X, and on a Series S
        // start (victory-amd, RX 9070 XT, #237) the title stopped in its back-buffer setup 0.7 s
        // in with it; with the title's own output it played. Series S keeps the title's size.
        if let Some(size) = output_switch(l) {
            c.env("VICTORY_OUTPUT", size);
        }
    }
    let data = project_data(&p.repo);
    let _ = std::fs::create_dir_all(&data);
    c.env("VICTORY_DATA_DIR", &data);
    c.env("VICTORY_CACHE_DIR", run_cache(&p.repo, &l.game_dir));
    for line in l.extra.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            // KLBF Lab's own switches (KLBF_FPS_CAP, KLBF_DSTORAGE_CACHE_MB...) as well as VICTORY_ ones.
            if script_preset::has_switch_prefix(k) && k != script_preset::OWN_STARTER_ONLY {
                c.env(k, v.trim());
            }
        }
    }
    // `auto`, from whichever source, is refused by builds that know only `default` and the
    // model letters (#195); it is the default model.
    let preset = c
        .get_envs()
        .find(|(key, _)| *key == "VICTORY_DLSS_PRESET")
        .and_then(|(_, value)| value)
        .map(|value| value.to_string_lossy().into_owned());
    if let Some(fixed) = preset.as_deref().and_then(start_fixes::dlss_preset) {
        c.env("VICTORY_DLSS_PRESET", fixed);
    }
}

/// The F1 menu's file. The game writes it when a choice applies at the next Play; Neptune's own
/// launcher reads it the same way (`%LOCALAPPDATA%\ProjectNeptune\menu.txt`).
pub(crate) fn f1_menu_file() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        // On a Mac the game runs in a runner's bottle or prefix, and keeps the file there.
        .or_else(|| crate::runner::current().and_then(|runner| runner.local_app_data()))
        .map(|dir| dir.join("ProjectNeptune").join("menu.txt"))
}

pub(crate) fn f1_menu_text() -> Option<String> {
    std::fs::read_to_string(f1_menu_file()?).ok()
}

/// The `VICTORY_NAME=value` lines of the F1 menu's file, in order.
pub(crate) fn f1_menu_switches(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (name, value) = line.trim().split_once('=')?;
            let valid = name.starts_with("VICTORY_")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
            valid.then(|| (name.to_string(), value.trim().to_string()))
        })
        .collect()
}

/// The RTX generation of a card's name (`NVIDIA GeForce RTX 4060` is 40); 0 when it names none.
pub(crate) fn rtx_generation(name: &str) -> u32 {
    let lower = name.to_ascii_lowercase();
    let Some(at) = lower.find("rtx") else {
        return 0;
    };
    if lower[..at]
        .chars()
        .last()
        .is_some_and(|c| c.is_ascii_alphanumeric())
    {
        return 0;
    }
    let rest = lower[at + 3..].trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if rest[digits.len()..]
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric())
    {
        return 0;
    }
    let b = digits.as_bytes();
    match b {
        [g @ b'2'..=b'9', b'0', b'5'..=b'9', b'0'] => u32::from(g - b'0') * 10,
        _ => 0,
    }
}

pub(crate) fn extra_sets(extra: &str, name: &str, value: &str) -> bool {
    extra.lines().any(|line| {
        line.split_once('=')
            .is_some_and(|(k, v)| k.trim() == name && v.trim() == value)
    })
}

/// Whether the player's lines name the switch `name`, with any value.
pub(crate) fn extra_names(extra: &str, name: &str) -> bool {
    extra
        .lines()
        .any(|line| line.split_once('=').is_some_and(|(k, _)| k.trim() == name))
}

/// The DLSS and frame-generation switches for one run, set the way Neptune's own launcher sets them:
/// the F1 menu's saved choice, only on NVIDIA RTX cards, with NVIDIA's files in `dir`. The player's own
/// Launch options that name these switches win (nothing is set then). Returns the switches and, for the
/// run's log, why any were left off.
pub(crate) fn streamline_switches(
    menu: &[(String, String)],
    extra: &str,
    gpus: &[(Option<&str>, String)],
    windows: bool,
    series_s: bool,
    metalfx: bool,
    dir: &Path,
) -> (Vec<(String, String)>, Vec<String>) {
    let mut notes = Vec::new();
    let names_own = ["VICTORY_STREAMLINE_DIR", "VICTORY_DLSS", "VICTORY_FRAMEGEN"]
        .iter()
        .any(|name| {
            extra
                .lines()
                .any(|line| line.split_once('=').is_some_and(|(k, _)| k.trim() == *name))
        });
    if names_own {
        return (Vec::new(), notes);
    }
    let value = |name: &str| {
        menu.iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    };
    let dlss = value("VICTORY_DLSS") == Some("1");
    let mut frames: u32 = if value("VICTORY_FRAMEGEN") == Some("1") {
        value("VICTORY_FRAMEGEN_X")
            .and_then(|x| x.trim().parse::<u32>().ok())
            .filter(|x| *x >= 2)
            .map_or(1, |x| (x - 1).min(5))
    } else {
        0
    };
    if !dlss && frames == 0 {
        return (Vec::new(), notes);
    }
    let gen = gpus
        .iter()
        .filter(|(vendor, _)| *vendor == Some("nvidia"))
        .map(|(_, name)| rtx_generation(name))
        .max()
        .unwrap_or(0);
    let mut why: Option<String> = None;
    if metalfx {
        // A Mac through a runner: its D3DMetal runs DLSS upscaling on MetalFX, on any Apple GPU.
        if frames > 0 {
            notes.push("frame generation does not run through MetalFX: off".into());
            frames = 0;
        }
        if !dlss {
            why = Some("nothing left to turn on".into());
        }
    } else if !windows {
        why = Some("NVIDIA's files are checked on Windows only".into());
    } else if gen < 20 {
        why = Some("no NVIDIA RTX card found".into());
    } else {
        if frames > 0 && gen < 40 {
            notes.push("frame generation needs an RTX 40 or 50 card: off".into());
            frames = 0;
        }
        if frames > 1 && gen < 50 {
            notes.push("more than 2x needs an RTX 50 card: 2x".into());
            frames = 1;
        }
        let draw_threads = extra_sets(extra, "VICTORY_THIN", "1")
            || extra_sets(extra, "VICTORY_ASYNC_SUBMIT", "1");
        if frames > 0 && !draw_threads {
            notes.push(
                "frame generation needs Extra draw threads (VICTORY_THIN=1 in Launch options): off"
                    .into(),
            );
            frames = 0;
        }
        if frames > 0 && !dlss && !series_s {
            notes.push("frame generation on Series X needs DLSS upscaling as well: off".into());
            frames = 0;
        }
        if frames == 0 && !dlss {
            why = Some("nothing left to turn on".into());
        }
    }
    if why.is_none() {
        let files = crate::streamline::needed(frames > 0, dlss);
        // The player's own folder on a Mac has no Windows signature check behind it: the files must be there.
        why = if metalfx {
            crate::streamline::present(dir, &files)
        } else {
            crate::streamline::missing(dir, &files)
        };
    }
    if let Some(why) = why {
        notes.push(format!("DLSS and frame generation off: {why}"));
        return (Vec::new(), notes);
    }
    let mut env = vec![(
        "VICTORY_STREAMLINE_DIR".to_string(),
        dir.display().to_string(),
    )];
    if frames > 0 {
        env.push(("VICTORY_FRAMEGEN".into(), "1".into()));
        env.push(("VICTORY_FRAMEGEN_FRAMES".into(), frames.to_string()));
        env.push(("VICTORY_FRAMEGEN_X".into(), (frames + 1).to_string()));
    }
    if dlss {
        env.push(("VICTORY_DLSS".into(), "1".into()));
        if let Some(mode) = value("VICTORY_DLSS_MODE") {
            env.push(("VICTORY_DLSS_MODE".into(), mode.to_string()));
        }
    }
    if metalfx {
        notes.push(format!(
            "DLSS upscaling through MetalFX, with the Streamline files in {}; the runner's DLSS setting must be on (in CrossOver: the bottle's DLSS)",
            dir.display()
        ));
        return (env, notes);
    }
    let frame_gen = if frames > 0 {
        format!("{}x", frames + 1)
    } else {
        "off".into()
    };
    notes.push(format!(
        "using NVIDIA's Streamline: DLSS upscaling {}, frame generation {frame_gen}, NVIDIA's files in {}",
        if dlss { "on" } else { "off" },
        dir.display()
    ));
    (env, notes)
}

/// Sets this run's Streamline switches on `c` from the F1 menu's file `menu` (see [`streamline_switches`]),
/// logs why any are off, and returns the names it set so the next start can clear them.
pub(crate) fn set_streamline_switches(
    c: &mut Command,
    job: &Arc<Mutex<Job>>,
    l: &Launch,
    menu: &str,
) -> Vec<String> {
    let dir = l
        .metalfx
        .clone()
        .unwrap_or_else(crate::streamline::default_dir);
    let (mut env, notes) = streamline_switches(
        &f1_menu_switches(menu),
        &l.extra,
        &l.hardware.gpus,
        l.hardware.windows,
        l.series_s,
        l.metalfx.is_some(),
        &dir,
    );
    // The FSR upscaler DLL (Settings › Graphics): only when DLSS upscaling is off, as in Neptune's launcher,
    // and not when the player's own Launch options name it. The runtime does not say when its DLL is
    // missing, so the launcher does.
    let dlss_on = env
        .iter()
        .any(|(name, value)| name == "VICTORY_DLSS" && value == "1")
        || extra_sets(&l.extra, "VICTORY_DLSS", "1");
    let names_fsr = l
        .extra
        .lines()
        .filter_map(|line| line.split_once('='))
        .any(|(k, _)| k.trim() == "VICTORY_FSR_DLL");
    let mut notes = notes;
    if let Some(path) = l.fsr_dll.as_ref() {
        if names_fsr {
            // The player's own line wins.
        } else if dlss_on {
            notes.push("the FSR upscaler DLL is not used while DLSS upscaling is on".into());
        } else if path.is_file() {
            env.push(("VICTORY_FSR_DLL".into(), path.display().to_string()));
        } else {
            notes.push(format!(
                "the upscaler DLL {} is not there: the title's FidelityFX upscaler has no file this run",
                path.display()
            ));
        }
    }
    let mut j = job.lock().unwrap();
    for note in notes {
        j.state.log.push(note);
    }
    drop(j);
    env.into_iter()
        .map(|(name, value)| {
            c.env(&name, value);
            name
        })
        .collect()
}

/// Runs the game. When the F1 menu saves a choice that applies at the next Play, the game is
/// closed (it saves first) and started again, so the player does not have to restart it.
/// At most a few restarts in one Play. Each start gets the menu's current Streamline switches.
pub(crate) fn run_until_f1_restart(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    c: &mut Command,
    l: &Launch,
    spawned: impl Fn(u32),
) -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    const RESTARTS_AT_MOST: u32 = 3;
    let mut restarts = 0;
    let mut set_here: Vec<String> = Vec::new();
    loop {
        let menu = f1_menu_text();
        let before = menu.clone();
        for name in set_here.drain(..) {
            c.env_remove(name);
        }
        set_here = set_streamline_switches(c, job, l, menu.as_deref().unwrap_or(""));
        let finished = Arc::new(AtomicBool::new(false));
        let changed = Arc::new(AtomicBool::new(false));
        let watcher = {
            let (job, finished, changed) = (job.clone(), finished.clone(), changed.clone());
            std::thread::spawn(move || {
                while !finished.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    let pid = job.lock().unwrap().process.pid;
                    if let Some(pid) = pid {
                        if f1_menu_text() != before {
                            // Give the game time to finish writing the file, and check it still differs.
                            std::thread::sleep(std::time::Duration::from_millis(1500));
                            if finished.load(Ordering::Relaxed) || f1_menu_text() == before {
                                continue;
                            }
                            changed.store(true, Ordering::Relaxed);
                            job.lock().unwrap().process.ended_by_launcher = true;
                            crate::platform::stop_program(pid);
                            break;
                        }
                    }
                }
            })
        };
        let result = run_with(job, ctx, c, &spawned);
        // The process has exited: no pid is left for the watcher to end.
        job.lock().unwrap().process.pid = None;
        finished.store(true, Ordering::Relaxed);
        let _ = watcher.join();
        // The exit was classified when the process ended (run_with_output). A mark the watcher
        // set after that (the game had already closed by itself) belongs to no start: it must not
        // make the next start's exit look like the launcher's.
        job.lock().unwrap().process.ended_by_launcher = false;
        let stopped = job.lock().unwrap().process.stopped;
        if !changed.load(Ordering::Relaxed) {
            return result;
        }
        // The launcher closed the game for the F1 menu: that is not a crash, so nothing is reported for it.
        if stopped || restarts >= RESTARTS_AT_MOST {
            return Ok(());
        }
        restarts += 1;
        // The session goes on: the next start adds to this Play's record (record_play_spawn).
        stage(
            job,
            ctx,
            msg_str!("Restarting the game to apply the F1 menu's choice"),
        );
    }
}

pub(crate) fn victory_help(exe: &Path, subcommand: &str) -> Option<String> {
    // Asked again for every check and start (through Wine or CrossOver on a Mac, seconds each):
    // one answer per program, subcommand and build of the file.
    type Key = (PathBuf, String, Option<std::time::SystemTime>, u64);
    static ANSWERS: std::sync::OnceLock<Mutex<std::collections::HashMap<Key, Option<String>>>> =
        std::sync::OnceLock::new();
    let meta = std::fs::metadata(exe).ok()?;
    let key = (
        exe.to_path_buf(),
        subcommand.to_owned(),
        meta.modified().ok(),
        meta.len(),
    );
    let answers = ANSWERS.get_or_init(Default::default);
    if let Some(answer) = answers.lock().unwrap().get(&key) {
        return answer.clone();
    }
    let answer = victory_help_uncached(exe, subcommand);
    answers.lock().unwrap().insert(key, answer.clone());
    answer
}

pub(crate) fn victory_help_uncached(exe: &Path, subcommand: &str) -> Option<String> {
    let mut command = Command::new(exe);
    command.args([subcommand, "--help"]);
    crate::runner::adapt(&mut command);
    hide_window(&mut command);
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Whether a program is a VIctory fork under any name: it exports the Agility SDK symbols
/// and its `run` command answers `--help`. Only then is it started with `run`.
pub(crate) fn is_victory_fork(exe: &Path) -> bool {
    crate::diagnose::exe_names_agility(exe) && victory_help(exe, "run").is_some()
}

/// Some forks open their pipeline bookkeeping files even before the first game run.
pub(crate) fn prepare_pipeline_cache(command: &Command) -> Result<(), String> {
    let Some(cache) = command.get_envs().find_map(|(key, value)| {
        (key == "VICTORY_CACHE_DIR")
            .then_some(value)
            .flatten()
            .filter(|path| !path.is_empty())
    }) else {
        return Ok(());
    };
    let cache = Path::new(cache);
    let folder = command
        .get_current_dir()
        .unwrap_or(Path::new("."))
        .join(cache)
        .join("pipelines");
    std::fs::create_dir_all(&folder).map_err(|error| {
        format!(
            "Could not create the pipeline cache folder {}: {error}",
            folder.display()
        )
    })
}

#[cfg(test)]
#[test]
pub(crate) fn pipeline_warm_up_creates_the_configured_cache_on_first_use() {
    let root = std::env::temp_dir().join(format!("romevi-pipeline-cache-{}", std::process::id()));
    let mut command = Command::new("victory.exe");
    command
        .current_dir(&root)
        .env("VICTORY_CACHE_DIR", "custom cache");
    prepare_pipeline_cache(&command).unwrap();
    prepare_pipeline_cache(&command).unwrap();
    assert!(root.join("custom cache").join("pipelines").is_dir());
    std::fs::remove_dir(root.join("custom cache").join("pipelines")).unwrap();
    std::fs::remove_dir(root.join("custom cache")).unwrap();
    std::fs::remove_dir(root).unwrap();
}

/// Makes sure a launch profile's program has its compiled replacement shaders: when none of
/// its places holds them and the profile's ready-made package is offered (launch_profile.rs,
/// `OFFER_PREBUILT`), downloads that package from the third party hosting it (never from the
/// launcher), checks its SHA-256 and unpacks only its `shader-replace` folder into the
/// launcher's folder for the build. The folder found, or why there is none.
pub(crate) fn ensure_replacements(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    profile: &crate::launch_profile::Profile,
    exe: &Path,
) -> Result<PathBuf, NoReplacements> {
    let others = replacement_places(&p.repo, profile);
    let found = profile.replacements_for(exe, &others);
    if let Some(found) = found
        .as_ref()
        .filter(|dir| crate::launch_profile::has_compiled_replacements(dir))
    {
        return Ok(found.clone());
    }
    let (Some(prebuilt), Some(dest)) = (profile.offered_prebuilt(), others.last()) else {
        return Err(NoReplacements::Missing(format!(
            "{} has no compiled replacement shaders, and no package to take them from",
            profile.id
        )));
    };
    if !cfg!(windows) {
        return Err(NoReplacements::Missing(format!(
            "{} is for Windows",
            prebuilt.asset
        )));
    }
    stage(
        job,
        ctx,
        msg_str!("Downloading the author's ready-made package"),
    );
    let url = prebuilt.url();
    job.lock().unwrap().state.log.push(format!(
        "This build has no compiled replacement shaders: downloading them in {} {} from {url}, its author's package hosted by a third party (not by ROME VI), checked against its SHA-256.",
        prebuilt.asset, prebuilt.tag
    ));
    let downloads = target_dir(&p.repo).join("download");
    std::fs::create_dir_all(&downloads)
        .map_err(|error| NoReplacements::Download(error.to_string()))?;
    let file = downloads.join(prebuilt.asset);
    let result = (|| {
        let response = ureq::AgentBuilder::new()
            .timeout_connect(std::time::Duration::from_secs(30))
            .timeout_read(std::time::Duration::from_secs(120))
            .user_agent(crate::core::brand::USER_AGENT)
            .build()
            .get(&url)
            .call()
            .map_err(|error| {
                NoReplacements::Download(format!("Could not download {}: {error}", prebuilt.asset))
            })?;
        let digest = release::save(
            response,
            prebuilt.asset,
            None,
            4 * 1024 * 1024 * 1024,
            &file,
            &|line| {
                job.lock().unwrap().state.log.push(line);
                ctx.request_repaint();
            },
        )
        .map_err(NoReplacements::Download)?;
        if !crate::launch_profile::checksum_matches(prebuilt, &digest) {
            return Err(NoReplacements::Checksum(format!(
                "{} does not match its SHA-256 checksum (expected {}, got {digest}), so it was not used",
                prebuilt.asset, prebuilt.sha256
            )));
        }
        crate::launch_profile::install_replacements(prebuilt, &file, &digest, dest)
            .map_err(NoReplacements::Missing)
    })();
    let _ = std::fs::remove_file(&file);
    let count = result?;
    job.lock().unwrap().state.log.push(format!(
        "Put {count} files of the package's compiled replacement shaders in {}.",
        dest.display()
    ));
    Ok(dest.clone())
}

/// Why a launch profile's program has no compiled replacement shaders (`ensure_replacements`);
/// each holds the English reason for the log.
#[derive(Debug)]
pub(crate) enum NoReplacements {
    /// None was found and none could be taken from a package.
    Missing(String),
    /// The author's package could not be downloaded.
    Download(String),
    /// The package downloaded is not the one in the table (its SHA-256 differs).
    Checksum(String),
}

impl NoReplacements {
    pub(crate) fn reason(&self) -> &str {
        match self {
            Self::Missing(reason) | Self::Download(reason) | Self::Checksum(reason) => reason,
        }
    }

    /// The plain explanation Play stops with.
    fn explain(&self) -> String {
        match self {
            Self::Missing(_) => msg!("This build has no compiled replacement shaders (its shader-replace folder), so the game cannot start. The build makes them from the project's shaders folder with the shader compiler from the Windows SDK. Press Fix and verify, then Update to build it again. If its source has no shaders folder, only the project's makers can provide them."),
            Self::Download(_) => msg!("This build has no compiled replacement shaders, so the launcher tried to download them in their author's ready-made package, and the download failed. The game cannot start without them. Check the internet connection, then press Play again."),
            Self::Checksum(_) => msg!("This build has no compiled replacement shaders, so the launcher downloaded them in their author's ready-made package, but the file was not the expected one (its checksum differs), so it was not used. The game cannot start without them. Try again later; if it keeps happening, the launcher needs an update."),
        }
    }
}

/// The version a build is: its release's tag when it was installed from one, else the commit
/// (or tag) it was built from.
pub(crate) fn installed_version(repo: &str) -> Option<String> {
    release::read(&target_dir(repo))
        .filter(|r| r.kind != release::Kind::Repo)
        .map(|r| r.tag)
        .or_else(|| std::fs::read_to_string(built_file(repo)).ok())
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

/// Where a launch profile's compiled replacement shaders may be besides the program's own
/// places: the launcher's target folder for the build, where `place_build_outputs` copies
/// them, the source's own `target`, where its build script writes them (CNF's
/// `target\shader-replace`, #375), and last where `ensure_replacements` unpacks the
/// author's package's (kept apart, so a sync of the build's own never empties it). The program looks only beside itself and two folders up
/// (`<install>\target\shader-replace`, shared by every build), so the launcher names the
/// folder it found in the profile's variable.
pub(crate) fn replacement_places(
    repo: &str,
    profile: &crate::launch_profile::Profile,
) -> Vec<PathBuf> {
    let Some((_, folder)) = profile.replacements else {
        return Vec::new();
    };
    let source = repo_dir(repo);
    let source = cargo_workspace(&source).unwrap_or(source);
    vec![
        target_dir(repo).join(folder),
        source.join("target").join(folder),
        target_dir(repo).join("package").join(folder),
    ]
}

/// The command for a runtime with a launch profile (launch_profile.rs, after XSEmu's larp
/// runner): its caches emptied when the version changed, a note when its first run will make
/// every pipeline, then the start its own launch script makes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn profile_command(
    job: &Arc<Mutex<Job>>,
    profile: &crate::launch_profile::Profile,
    l: &Launch,
    exe: &Path,
    replacements: &[PathBuf],
    cache: &Path,
    data: &Path,
    version: Option<&str>,
) -> Command {
    let say = |line: String| job.lock().unwrap().state.log.push(line);
    // `cache` is the launcher's own cache folder for this build (`run_cache`), never a driver's.
    if let Some(version) = version {
        match profile.clear_for_version(cache, version) {
            Ok(cleared) if !cleared.is_empty() => say(format!(
                "A new version of {}: emptied its old translated shaders and pipelines in {}.",
                profile.id,
                cache.display()
            )),
            Ok(_) => {}
            Err(error) => say(format!("Could not empty the old version's caches: {error}")),
        }
    }
    if profile.first_run(cache) {
        say("First run of this build: it holds the game at its menu, with a count across the top, while it makes about 58,000 pipelines (minutes to an hour, depending on the processor). Later runs reuse them, so keep the cache.".to_owned());
    }
    let folders = crate::launch_profile::Folders {
        cache,
        data,
        replacements,
    };
    let _ = std::fs::create_dir_all(cache);
    let _ = std::fs::create_dir_all(data);
    say(format!(
        "Starting {} as its own launch script does (launch profile {}).",
        exe.display(),
        profile.id
    ));
    profile.command(
        exe,
        &l.game_dir.join(EXE_NAME),
        l.series_s,
        l.vram_gb,
        l.graphics.runtime,
        &folders,
        &l.extra,
        &l.args,
    )
}

/// On a PC with more than one graphics chip (a laptop's processor graphics and its card),
/// asks the system to run the program about to start on the fast one, when the player has
/// not chosen for it (platform's `prefer_high_performance_gpu`; #381: started on Intel's
/// graphics, the game failed). Only a program the launcher installed, in its target folder.
pub(crate) fn prefer_main_gpu(job: &Arc<Mutex<Job>>, p: &Project, l: &Launch, exe: &Path) {
    if l.hardware.gpus.len() < 2 || !exe.starts_with(target_dir(&p.repo)) {
        return;
    }
    let line = match crate::platform::prefer_high_performance_gpu(exe) {
        Ok(false) => return,
        Ok(true) => "This PC has more than one graphics chip: set Windows' graphics choice for this program to High performance (Settings, System, Display, Graphics changes it).".to_owned(),
        Err(error) => format!("Could not set the program's graphics choice: {error}"),
    };
    job.lock().unwrap().state.log.push(line);
}

/// The log's line for a warm-up that failed before Play: the reason without its own full
/// stop, so the sentence ends with one.
pub(crate) fn warm_up_failed_line(reason: &str) -> String {
    let reason = reason.trim().trim_end_matches('.');
    format!("Warm-up failed: {reason}. Starting the game anyway.")
}

#[cfg(test)]
#[test]
pub(crate) fn a_failed_warm_up_is_logged_with_one_full_stop() {
    for reason in [
        "this build offers neither translate --cache nor shaders for shader warm-up",
        "This build offers neither translate --cache nor shaders for shader warm-up.",
    ] {
        let line = warm_up_failed_line(reason);
        assert!(!line.contains(".."), "{line}");
        assert!(
            line.ends_with("warm-up. Starting the game anyway."),
            "{line}"
        );
    }
}

/// Fills the same shader cache as Play, using the commands the installed fork exposes.
pub(crate) fn warm(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &Launch,
) -> Result<(), String> {
    place_build_outputs(job, p);
    if let Some(profile) = project_exe(p)
        .ok()
        .and_then(|exe| crate::launch_profile::for_program(&exe))
    {
        return Err(format!(
            "{} makes its shaders and pipelines itself on its first run, so the launcher's warm-up is not used for it",
            profile.id
        ));
    }
    let (exe, _) = crate::platform::program_for(&runnable(project_exe(p)?)?);
    let files: Vec<PathBuf> = WARM_FILES
        .iter()
        .map(|f| l.game_dir.join(f))
        .filter(|f| f.is_file())
        .collect();
    if files.is_empty() {
        return Err("the game files were not found: choose their folder in Settings".into());
    }
    let translate = victory_help(&exe, "translate");
    let supports_flag = |help: &str, flag: &str| help.split_whitespace().any(|word| word == flag);
    let translate_cache = translate
        .as_deref()
        .filter(|help| supports_flag(help, "--cache"));
    let mut commands = Vec::new();
    let mut shaders = Command::new(&exe);
    if let Some(help) = translate_cache {
        shaders.args(["translate", "--cache"]);
        if l.pipelines && supports_flag(help, "--pipelines") {
            shaders.arg("--pipelines");
        }
    } else if victory_help(&exe, "shaders").is_some() {
        shaders.arg("shaders");
    } else {
        return Err(
            "this build offers neither translate --cache nor shaders for shader warm-up".into(),
        );
    }
    shaders.args(&files);
    commands.push(shaders);
    if l.pipelines && !translate_cache.is_some_and(|help| supports_flag(help, "--pipelines")) {
        if victory_help(&exe, "warm").is_some_and(|help| supports_flag(&help, "--used")) {
            let mut pipelines = Command::new(&exe);
            pipelines.args(["warm", "--used"]);
            commands.push(pipelines);
        } else {
            job.lock().unwrap().state.log.push(
                "This build does not expose a supported pipeline warm-up. Warming shaders only."
                    .into(),
            );
        }
    }
    stage(
        job,
        ctx,
        if l.pipelines {
            msg_str!("Warming up shaders and pipelines (this can take hours)")
        } else {
            msg_str!("Warming up shaders (the first time takes minutes)")
        },
    );
    for mut command in commands {
        victory_env(&mut command, p, l);
        if command.get_args().next().is_some_and(|arg| arg == "warm") {
            prepare_pipeline_cache(&command)?;
        }
        job.lock().unwrap().process.stoppable = true;
        let began = std::time::Instant::now();
        let result = run_with(job, ctx, &mut command, |pid| {
            job.lock().unwrap().process.pid = Some(pid)
        });
        shader_prep_took(job, began);
        let stopped = {
            let mut j = job.lock().unwrap();
            j.process.stoppable = false;
            j.process.pid = None;
            j.process.stopped
        };
        if stopped {
            return Err("stopped".into());
        }
        result?;
    }
    Ok(())
}

/// The mark of the last translation ahead, in the project's cache: the [`shader_stamp`] it was made for.
pub(crate) const SHADERS_AHEAD_MARK: &str = "shaders-ahead.txt";
/// The pipelines runs wrote down (`VICTORY_PIPELINE_BOOK=1`), and the mark of the last `victory warm`
/// that made them, both in the cache's `pipelines` folder (where `victory warm` keeps its own files).
pub(crate) const PIPELINE_BOOK: &str = "known-pipelines.bin";
pub(crate) const PIPELINES_WARMED_MARK: &str = "warmed.txt";

/// The preparation KLBF Lab's play.ps1 does before each start, for any build that offers its commands:
/// the game's shaders translated ahead once per translator (`victory shaders`), then the pipelines earlier
/// runs wrote down made ahead into the driver's cache (`victory warm`), only when runs wrote down new ones.
/// Without it the game translates and compiles while it plays: stutter, and on KLBF Lab black screens.
/// A step that fails or is missing is logged and Play goes on; the player's Stop stops Play.
pub(crate) fn prepare_ahead(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &Launch,
    exe: &Path,
) -> Result<(), String> {
    let cache = run_cache(&p.repo, &l.game_dir);
    let rpf = l.game_dir.join("shaders.rpf");
    // The player's own warm-up (Settings) translated them already for this Play.
    if !l.warm_first && rpf.is_file() && victory_help(exe, "shaders").is_some() {
        let mut command = Command::new(exe);
        command.arg("shaders").arg(&rpf);
        victory_env(&mut command, p, l);
        let stamp = shader_stamp(exe, &command);
        let mark = cache.join(SHADERS_AHEAD_MARK);
        let have = std::fs::read_to_string(&mark).unwrap_or_default();
        if stamp.as_deref() != Some(have.trim()) {
            stage(
                job,
                ctx,
                msg_str!("Preparing the game's shaders for this build (once per build)"),
            );
            let began = std::time::Instant::now();
            let ran = run_stoppable(job, ctx, &mut command);
            shader_prep_took(job, began);
            match ran? {
                Ok(()) => {
                    if let Some(stamp) = stamp {
                        let _ = std::fs::create_dir_all(&cache);
                        let _ = std::fs::write(&mark, stamp);
                    }
                }
                Err(error) => job.lock().unwrap().state.log.push(format!(
                    "Translating the shaders ahead failed ({error}); they are translated while playing instead."
                )),
            }
        }
    }
    let pipelines = cache.join("pipelines");
    if warm_needed(
        &pipelines.join(PIPELINE_BOOK),
        &pipelines.join(PIPELINES_WARMED_MARK),
    ) && victory_help(exe, "warm").is_some()
    {
        stage(
            job,
            ctx,
            msg_str!("Preparing the pipelines of earlier runs (only new ones)"),
        );
        let mut command = Command::new(exe);
        command.arg("warm");
        victory_env(&mut command, p, l);
        prepare_pipeline_cache(&command)?;
        let began = std::time::Instant::now();
        let ran = run_stoppable(job, ctx, &mut command);
        shader_prep_took(job, began);
        match ran? {
            Ok(()) => {
                // Only its time counts (warm_needed).
                let _ = std::fs::write(pipelines.join(PIPELINES_WARMED_MARK), "warmed\n");
            }
            Err(error) => job.lock().unwrap().state.log.push(format!(
                "Making the pipelines ahead stopped early ({error}); the rest are made while playing."
            )),
        }
    }
    Ok(())
}

/// Adds the time since `began` to this Play's shader preparation (the benchmark's `shp`).
pub(crate) fn shader_prep_took(job: &Arc<Mutex<Job>>, began: std::time::Instant) {
    if let Some(telemetry) = job.lock().unwrap().play.telemetry.as_mut() {
        telemetry.add_shader_prep(began.elapsed().as_secs_f64());
    }
}

/// Runs `command` as a step the player may stop. The outer error is the player's Stop (Play ends
/// there); the inner one is the step's own failure.
pub(crate) fn run_stoppable(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    command: &mut Command,
) -> Result<Result<(), String>, String> {
    crate::job::process::stoppable(job, |noted| run_with(job, ctx, command, noted))
}

/// What the translations ahead depend on, as KLBF Lab's play.ps1 keys them: the build's translator
/// (`victory shader-fingerprint` where the build has it, else the program's size and time), and the two
/// switches that change what is translated. `None` when the program cannot be read.
pub(crate) fn shader_stamp(exe: &Path, command: &Command) -> Option<String> {
    let translator = victory_output(exe, &["shader-fingerprint"])
        .map(|out| out.trim().to_owned())
        .filter(|id| {
            (1..=64).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .map(|id| format!("translator|{id}"))
        .or_else(|| {
            let meta = std::fs::metadata(exe).ok()?;
            let modified = meta
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?;
            Some(format!("{}|{}", meta.len(), modified.as_nanos()))
        })?;
    let switch = |name: &str| {
        command
            .get_envs()
            .find(|(key, _)| *key == name)
            .and_then(|(_, value)| value)
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    Some(format!(
        "{translator}|probe={}|rays={}",
        switch("VICTORY_PROBE_RAYS"),
        switch("VICTORY_BVH_BUILDER")
    ))
}

/// Whether `victory warm` has work: runs wrote down pipelines (`book`) after the last warm (`mark`).
pub(crate) fn warm_needed(book: &Path, mark: &Path) -> bool {
    let modified = |path: &Path| std::fs::metadata(path).and_then(|meta| meta.modified());
    match (modified(book), modified(mark)) {
        (Err(_), _) => false,
        (Ok(_), Err(_)) => true,
        (Ok(book), Ok(mark)) => book > mark,
    }
}

/// The output of `exe args`, when it ran and succeeded. No window.
pub(crate) fn victory_output(exe: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new(exe);
    command.args(args).stdin(Stdio::null());
    crate::runner::adapt(&mut command);
    hide_window(&mut command);
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
#[test]
pub(crate) fn pipelines_are_made_ahead_only_after_runs_wrote_new_ones() {
    let dir = std::env::temp_dir().join(format!("romevi-warm-needed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (book, mark) = (dir.join(PIPELINE_BOOK), dir.join(PIPELINES_WARMED_MARK));
    assert!(!warm_needed(&book, &mark), "no book: nothing to make");
    std::fs::write(&book, b"1").unwrap();
    assert!(warm_needed(&book, &mark), "a book never warmed");
    std::fs::write(&mark, b"1").unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    std::fs::File::options()
        .write(true)
        .open(&mark)
        .unwrap()
        .set_modified(later)
        .unwrap();
    assert!(!warm_needed(&book, &mark), "warmed after the book");
    std::fs::File::options()
        .write(true)
        .open(&book)
        .unwrap()
        .set_modified(later + std::time::Duration::from_secs(60))
        .unwrap();
    assert!(warm_needed(&book, &mark), "runs wrote new pipelines since");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Finds the game folder again: in the chosen folder, under it, on another drive under
/// the same path, else in the home folder and on every drive. Accepts only a folder with
/// every file. With no folder chosen (#365, #367, #368, #373) the search starts at the home
/// folder and the drives.
pub(crate) fn fix_game_files(l: &mut Launch, log: &dyn Fn(String)) -> Result<String, String> {
    let places = game_search_places(
        &l.game_dir,
        crate::platform::home_folder(),
        crate::platform::game_search_roots(),
    );
    fix_game_files_in(l, &places, log)
}

/// [`fix_game_files`] searching `places` after the chosen folder.
pub(crate) fn fix_game_files_in(
    l: &mut Launch,
    places: &[PathBuf],
    log: &dyn Fn(String),
) -> Result<String, String> {
    let chosen = l.game_dir.clone();
    if chosen.is_dir() {
        let missing = missing_game_files(&chosen);
        if !missing.is_empty() {
            log(format!("Not in the chosen folder: {}.", missing.join(", ")));
        }
    }
    log(game_search_start(&chosen, places));
    let search = search_for_game(&chosen, places);
    if let Some(found) = search.complete {
        l.game_dir = found.clone();
        log(format!("Every required file is in {}.", found.display()));
        return Ok(format!(
            "Found the game in {} and checked every required file.",
            found.display()
        ));
    }
    Err(game_not_found(&search, places))
}

/// Installs the missing build tools with the system's own installer and looks again.
pub(crate) fn install_missing_tools(job: &Arc<Mutex<Job>>, ctx: &Ctx) -> Result<(), String> {
    let mut have = tools::detect();
    if have.ready() {
        return Ok(());
    }
    // rustup is there but cargo does not answer: no default toolchain (#183, a Linux
    // distribution's rustup, #189) or a damaged one (#163). rustup repairs it; no installer.
    if have.cargo.is_none() && tools::rustup().is_some() {
        repair_rust_toolchain(job, ctx, None)?;
        have = tools::detect();
        if have.ready() {
            return Ok(());
        }
    }
    // Visual Studio is there without the C++ libraries or the Windows SDK (#268, #87):
    // its own installer adds them; winget would report the Build Tools as installed.
    if !have.clt {
        let missing = crate::platform::build_tools_missing();
        if !missing.is_empty() {
            job.lock().unwrap().state.log.push(format!(
                "The C++ build tools are missing: {}.",
                missing.join(", ")
            ));
        }
        if let Some((installer, arguments)) = crate::platform::build_tools_modify() {
            let failure = add_build_tools_parts(job, ctx, &installer, &arguments);
            have = tools::detect();
            if have.ready() {
                return Ok(());
            }
            // #342: only the C++ parts are missing and Visual Studio's own installer refused
            // to add them. winget cannot add parts to an installed Visual Studio either, so
            // its absence is not the reason: say what the installer's code means.
            if let Some(failure) = failure {
                if have.git.is_some() && have.cargo.is_some() {
                    return Err(failure);
                }
            }
        }
    }
    let steps = tools::install_steps(&have);
    if steps.is_empty() && cfg!(all(unix, not(target_os = "macos"))) {
        return Err(tools::LINUX_PACKAGES_HINT.to_string());
    }
    if !tools::has_manager() {
        return Err(install_by_hand());
    }
    for step in steps {
        let what = step.what;
        stage(job, ctx, &msg!("Installing {what} (this can take a while)"));
        if step.program == "winget" {
            install_with_winget(job, ctx, what, &step.args)?;
            if what == tools::BUILD_TOOLS {
                add_cpp_tools_to_visual_studio(job, ctx);
            }
            continue;
        }
        let mut c = Command::new(step.program);
        c.args(&step.args);
        if let Err(error) = run(job, ctx, &mut c) {
            // `xcode-select --install` refuses when it thinks the tools are there (a
            // Command Line Tools folder left by an old or moved Xcode): no window opens.
            if !step.opens_installer {
                return Err(format!("{what}: {error}"));
            }
            if !tools::wait_until_installed(what, 5) {
                return Err(format!(
                    "{what}: the installer did not start ({error}). In Terminal run `sudo xcode-select --reset`, then `xcode-select --install`, finish Apple's installer and press Install again."
                ));
            }
            continue;
        }
        if step.opens_installer {
            // Apple's installer returns at once and asks the player in its own window;
            // wait for the tools to answer rather than for the command.
            stage(
                job,
                ctx,
                msg_str!("Waiting for the Command Line Tools installer"),
            );
            if !tools::wait_until_installed(what, 900) {
                return Err(msg!(
                    "the {what} installer was not finished (its window may still be open). Run Install missing tools again when it is."
                ));
            }
        }
    }
    // Rustup can be present while its stable toolchain is not, and then cargo never appears.
    if tools::detect().cargo.is_none() && tools::rustup().is_some() {
        repair_rust_toolchain(job, ctx, None)?;
    }
    // Every installer ran and Visual Studio still lacks a part (winget says the Build Tools are
    // installed, #303): name the parts, so the player can add them in its installer.
    let missing = crate::platform::build_tools_missing();
    if !missing.is_empty() && !tools::detect().clt {
        let parts = missing.join(", ");
        return Err(msg!(
            "The C++ build tools are still missing {parts}. Open the Visual Studio Installer, press Modify on your Visual Studio, add them under Individual components, then press Install missing tools again."
        ));
    }
    // On Linux the launcher installs only Rust (with curl or wget); Git and the C
    // compiler need the system's package manager, so say what to run when a tool is
    // still missing.
    if cfg!(all(unix, not(target_os = "macos"))) {
        let now = tools::detect();
        if !now.ready() {
            return Err(tools::LINUX_PACKAGES_HINT.to_string());
        }
    }
    Ok(())
}

/// Adds the missing C++ tools to the Visual Studio install on this PC with its own installer
/// (Windows asks for permission). A failure is logged and returned as what to do; the
/// look-again decides.
pub(crate) fn add_build_tools_parts(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    installer: &Path,
    arguments: &str,
) -> Option<String> {
    let what = tools::BUILD_TOOLS;
    stage(job, ctx, &msg!("Installing {what} (this can take a while)"));
    job.lock().unwrap().state.log.push(format!(
        "Visual Studio is installed without the C++ libraries or the Windows SDK; adding them: {} {arguments}",
        installer.display()
    ));
    match crate::platform::run_setup(installer, arguments) {
        // 3010: done, a restart of Windows is needed to finish.
        Ok(0 | 3010) => {
            // The installer can hand the work to its own window and return first.
            if !tools::wait_until_installed(what, 600) {
                job.lock().unwrap().state.log.push(
                    "The Visual Studio Installer finished, but the C++ libraries or the Windows SDK are still missing.".into(),
                );
            }
            None
        }
        Ok(code) => {
            job.lock().unwrap().state.log.push(format!(
                "The Visual Studio Installer ended with code {code}."
            ));
            Some(vs_installer_failure(code))
        }
        Err(error) => {
            job.lock().unwrap().state.log.push(format!(
                "Could not start the Visual Studio Installer: {error}"
            ));
            None
        }
    }
}

/// What the Visual Studio Installer's exit code means for the player, by Microsoft's table
/// (learn.microsoft.com/visualstudio/install/use-command-line-parameters-to-install-visual-studio,
/// "Error codes"). 5007 is "Operation was blocked - the computer does not meet the
/// requirements" (#342).
pub(crate) fn vs_installer_failure(code: i32) -> String {
    let reason = match code {
        5007 => msg_str!(
            "it refused the change because this PC does not meet one of its requirements (a restart Windows is still waiting for can cause this). Restart Windows, then press Fix and verify again. If it refuses again, open the Visual Studio Installer and press Modify on your Visual Studio: it shows what is missing."
        ),
        1001 => msg_str!(
            "the Visual Studio Installer is already open. Close it, then press Fix and verify again."
        ),
        1003 | 8006 => msg_str!(
            "Visual Studio is open. Close it, then press Fix and verify again."
        ),
        1618 => msg_str!(
            "another installation is running. Let it finish (or restart Windows), then press Fix and verify again."
        ),
        740 | 1602 | 5004 | -1073741510 => msg_str!(
            "the change was cancelled, or Windows' permission prompt was declined. Press Fix and verify again and choose Yes when Windows asks."
        ),
        8010 => msg_str!(
            "this version of Windows is not supported by that Visual Studio. Update Windows, then press Fix and verify again."
        ),
        -1073720687 => msg_str!(
            "it could not reach Microsoft's servers. Check the internet connection, then press Fix and verify again."
        ),
        _ => msg_str!(
            "open the Visual Studio Installer, press Modify on your Visual Studio, add Desktop development with C++, then press Fix and verify again. Its logs (dd_setup files in %TEMP%) say what failed."
        ),
    };
    msg!("The Visual Studio Installer could not add the C++ build tools (code {code}): {reason}")
}

#[test]
pub(crate) fn the_visual_studio_installers_codes_say_what_to_do() {
    // #342: "The Visual Studio Installer ended with code 5007." was followed by "winget is
    // not on this PC", which was not why the C++ parts stayed missing.
    let blocked = vs_installer_failure(5007);
    assert!(blocked.contains("code 5007"));
    assert!(blocked.contains("Restart Windows"));
    assert!(!blocked.contains("winget"));
    assert!(vs_installer_failure(8006).contains("Visual Studio is open"));
    assert!(vs_installer_failure(1618).contains("another installation"));
    assert!(vs_installer_failure(1).contains("dd_setup"));
}

/// One winget install. "Already installed" and "restart to finish" are not failures (the
/// look-again decides); a refused permission prompt or a busy Windows Installer stops with
/// what to do; anything else refreshes winget's package list and tries once more.
pub(crate) fn install_with_winget(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    what: &str,
    args: &[String],
) -> Result<(), String> {
    let log = |line: String| job.lock().unwrap().state.log.push(line);
    let settled = |error: &str| -> Option<Result<(), String>> {
        use tools::WingetOutcome::*;
        match tools::winget_outcome(error) {
            AlreadyInstalled => {
                log(format!("{what} is already installed; checking it."));
                Some(Ok(()))
            }
            RestartToFinish => {
                log(format!(
                    "{what} is installed; Windows asks for a restart to finish ({error})."
                ));
                Some(Ok(()))
            }
            Cancelled => Some(Err(format!(
                "{what}: the install was cancelled, or Windows' permission prompt was declined ({error}). Press Install again and choose Yes when Windows asks."
            ))),
            Blocked => Some(Err(format!(
                "{what}: another installation is running, or Windows needs a restart first ({error}). Let it finish (or restart Windows), then press Install again."
            ))),
            Failed => None,
        }
    };
    let mut c = Command::new("winget");
    c.args(args);
    let error = match run(job, ctx, &mut c) {
        Ok(()) => return Ok(()),
        Err(error) => error,
    };
    if let Some(result) = settled(&error) {
        return result;
    }
    log(format!("{what}: winget failed ({error}); retrying once."));
    stage(
        job,
        ctx,
        "Resetting winget's package list, then trying again",
    );
    // `source update` needs no administrator; `source reset` does, so it is the fallback.
    let mut update = Command::new("winget");
    update.args(["source", "update"]);
    if run(job, ctx, &mut update).is_err() {
        let mut reset = Command::new("winget");
        reset.args(["source", "reset", "--force"]);
        let _ = run(job, ctx, &mut reset);
    }
    let mut again = Command::new("winget");
    again.args(args);
    let error = match run(job, ctx, &mut again) {
        Ok(()) => return Ok(()),
        Err(error) => error,
    };
    settled(&error).unwrap_or_else(|| {
        Err(format!(
            "{what}: {error}. Install {what} by hand from {} and press Fix again.",
            tools::manual_install_page(what)
        ))
    })
}

/// Adds the C++ tools and the Windows SDK to a Visual Studio install that is already there,
/// when winget's install left them missing: winget only answers "no newer version" for an
/// installed Build Tools and never adds the components (#87, #208). Nothing happens without
/// a Visual Studio install (and off Windows).
pub(crate) fn add_cpp_tools_to_visual_studio(job: &Arc<Mutex<Job>>, ctx: &Ctx) {
    if crate::platform::build_tools_installed() {
        return;
    }
    if let Some((installer, arguments)) = crate::platform::build_tools_modify() {
        let _ = add_build_tools_parts(job, ctx, &installer, &arguments);
    }
}

/// What to install by hand, on this system.
pub(crate) fn install_by_hand() -> String {
    #[cfg(windows)]
    {
        "winget (the Windows package manager) is not on this PC. Install them by hand: git-scm.com, rustup.rs and the Visual Studio Build Tools (Desktop development with C++).".into()
    }
    #[cfg(target_os = "macos")]
    {
        "Install them by hand: `xcode-select --install` in Terminal, then GitHub Desktop or Homebrew's git, then rustup from rustup.rs.".into()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        tools::LINUX_PACKAGES_HINT.into()
    }
}

pub(crate) fn fix_tools(job: &Arc<Mutex<Job>>, ctx: &Ctx) -> Result<String, String> {
    install_missing_tools(job, ctx)?;
    let have = tools::detect();
    if have.ready() {
        Ok(format!(
            "Git, Rust and the {} are installed and answer{}. The installed git is {}.",
            tools::BUILD_TOOLS,
            if cfg!(windows) { "" } else { " on this Mac" },
            tools::git_version().unwrap_or_else(|| "git".into())
        ))
    } else {
        let missing = have.missing();
        Err(format!(
            "these tools still do not answer: {}. {}",
            missing.join(", "),
            tools::by_hand_hint(&missing)
        ))
    }
}

pub(crate) fn fix_build(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
) -> Result<String, String> {
    if project_exe(p).is_ok() {
        return Ok("The build and its program are still there.".into());
    }
    stage(job, ctx, msg_str!("Rebuilding the missing program"));
    install(job, ctx, p, project_installed(&p.repo), l)?;
    // The build just ran, so a missing program is not "not installed": the file is gone
    // (antivirus often removes a new program) or the build left it elsewhere.
    let expected = installed_exe(&p.repo);
    let found = project_exe(p).map_err(|_| {
        format!(
            "The build finished, but its program is not at {}. Check whether antivirus removed it, then press Fix and verify again.",
            expected.display()
        )
    })?;
    // A release's program is a finished app: started with --version, it would open.
    if release::read(&target_dir(&p.repo)).is_some() {
        return Ok(format!(
            "Installed again from its release: {}.",
            found.display()
        ));
    }
    let (exe, _) = crate::platform::program_for(&found);
    let mut c = Command::new(&exe);
    c.arg("--version");
    hide_window(&mut c);
    let answers = c.output().is_ok_and(|out| out.status.success());
    if !answers {
        return Err(format!(
            "{} was rebuilt but did not answer --version.",
            exe.display()
        ));
    }
    Ok(format!(
        "Rebuilt and checked that {} answers.",
        exe.display()
    ))
}

/// Sets the NVIDIA driver's shader heap for a launch profile's program, as larp's setup guide
/// and its `2-Fix-NVIDIA-ShaderHeap-RunAsAdmin.bat` do (larpcity/larp, GPL-3.0-or-later): the
/// driver's default 512 MB heap fills right after the loading screen and the device is
/// removed (0x887A0005). Runs `<program> nv-profile --mb <2048 from 12 GB, else 1024>` through
/// Windows' administrator prompt, then reads the setting back without it. Windows and NVIDIA
/// cards only; a build without the subcommand is told apart.
pub(crate) fn shader_heap_job(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &Launch,
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Setting the NVIDIA shader heap"));
    if !cfg!(windows) {
        return Err(msg!("The NVIDIA shader heap is set on Windows only."));
    }
    if !l
        .hardware
        .gpus
        .iter()
        .any(|(vendor, _)| *vendor == Some("nvidia"))
    {
        return Err(msg!(
            "This PC has no NVIDIA graphics card, so there is no NVIDIA shader heap to set."
        ));
    }
    let exe = project_exe(p)?;
    let Some(subcommand) =
        crate::launch_profile::for_program(&exe).and_then(|profile| profile.shader_heap_command)
    else {
        return Err(msg!(
            "This build has no command that sets the NVIDIA shader heap."
        ));
    };
    if victory_help(&exe, subcommand).is_none() {
        return Err(msg!("This build of larp has no nv-profile command, which sets the NVIDIA shader heap. Update it to a newer version, then try again."));
    }
    let mb = crate::launch_profile::Profile::shader_heap_mb(l.vram_gb);
    let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut c = Command::new(&exe);
    c.args([subcommand, "--mb", &mb.to_string()])
        .current_dir(&dir);
    job.lock().unwrap().state.log.push(format!(
        "Setting the NVIDIA driver's shader heap for {} to {mb} MB ({} {subcommand} --mb {mb}), through Windows' administrator prompt.",
        exe.display(),
        exe.file_name().unwrap_or_default().to_string_lossy()
    ));
    let status = crate::platform::run_elevated(&c, |_| {})
        .map_err(|error| format!("could not start {} as administrator: {error}", exe.display()))?
        .ok_or_else(|| {
            msg!("Setting the NVIDIA shader heap needs administrator rights, and Windows' prompt was answered No, so nothing was changed.")
        })?;
    if !status.success() {
        return Err(format!("{subcommand} --mb {mb} ended with {status}"));
    }
    // Read back, without administrator rights.
    let mut check = Command::new(&exe);
    check.arg(subcommand).current_dir(&dir);
    hide_window(&mut check);
    match check.output() {
        Ok(out) => {
            let mut j = job.lock().unwrap();
            j.state.log.extend(
                String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .chain(String::from_utf8_lossy(&out.stderr).lines())
                    .map(str::trim_end)
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned),
            );
        }
        Err(error) => job
            .lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not read the setting back: {error}")),
    }
    job.lock().unwrap().state.log.push(format!(
        "The NVIDIA shader heap for {} is set to {mb} MB.",
        exe.display()
    ));
    Ok(())
}

/// The opt-in "Clear shader cache": the one fix the player asked for, run through the
/// same step as Fix and verify (`apply_finding`), so its log and result read the same.
pub(crate) fn clear_shader_cache_job(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Clearing the shader cache"));
    // The fix does not need the program; a missing one is passed as an empty path.
    let exe = project_exe(p).unwrap_or_default();
    let finding = diagnose::Finding {
        title: "The player asked to clear the shader cache.".to_string(),
        detail: "Deletes what is inside the project's cache folder and checks that it is empty; the next Play fills it again.".to_string(),
        fix: Some(diagnose::FIX_CLEAR_SHADER_CACHE),
        heavy: false,
        data: None,
        advice: None,
    };
    apply_finding(job, ctx, p, l, &exe, &finding).map(|_| ())
}

/// Clears the project's shader cache folder (the one `VICTORY_CACHE_DIR` names, a channel's
/// shared one for a ROME VI build) and checks it. A ROME VI build's package may keep a cache of
/// its own too (one made before the channel's folder, or by a start by hand): it is cleared too.
pub(crate) fn clear_shader_cache(p: &Project) -> Result<String, String> {
    let root = cache_root();
    let dir = project_cache(&p.repo);
    let mut bytes = crate::shader_cache::clear(&root, &dir)?;
    let mut cleared = vec![dir.display().to_string()];
    if let Some(package) = channel_package(&p.repo) {
        let own = package.join("cache");
        if own.is_dir() {
            bytes += crate::shader_cache::clear(&package, &own)?;
            cleared.push(own.display().to_string());
        }
    }
    Ok(format!(
        "Cleared {:.1} MB from {} and checked it is empty; the next Play fills it again.",
        bytes as f64 / 1_000_000.0,
        cleared.join(" and ")
    ))
}

pub(crate) fn fix_cache(
    p: &Project,
    job: &Arc<Mutex<Job>>,
    game_dir: &Path,
) -> Result<String, String> {
    let dir = run_cache(&p.repo, game_dir);
    if !dir.exists() {
        return Ok("The cache folder was already gone.".into());
    }
    remove_tree_forcibly(&dir, &|line| job.lock().unwrap().state.log.push(line))?;
    if dir.exists() && std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!("{} is still not empty.", dir.display()));
    }
    Ok(format!(
        "Deleted {}; it is rebuilt on the next Play.",
        dir.display()
    ))
}

/// Deletes the program images the build keeps in its cache folder (`images\`, #370) and checks
/// they are gone; the shaders beside them stay. The next Play writes the image again.
pub(crate) fn fix_image_cache(cache: &Path, job: &Arc<Mutex<Job>>) -> Result<String, String> {
    let dir = cache.join("images");
    if !dir.exists() {
        return Ok("The cached program image was already gone.".into());
    }
    remove_tree_forcibly(&dir, &|line| job.lock().unwrap().state.log.push(line))?;
    if dir.exists() && std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!("{} is still not empty.", dir.display()));
    }
    Ok(format!(
        "Deleted {}; the shader cache stays, and the next Play makes the image again.",
        dir.display()
    ))
}

#[cfg(test)]
#[test]
pub(crate) fn the_image_cache_fix_keeps_the_shaders() {
    let cache = std::env::temp_dir().join(format!("vil-image-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cache);
    std::fs::create_dir_all(cache.join("images")).unwrap();
    std::fs::write(cache.join("images").join("victory-image-1.dll"), b"MZ").unwrap();
    std::fs::write(cache.join("pipelines.bin"), b"x").unwrap();
    let job = Arc::new(Mutex::new(Job::default()));
    let done = fix_image_cache(&cache, &job).unwrap();
    assert!(done.contains("Deleted"), "{done}");
    assert!(!cache.join("images").exists());
    assert!(cache.join("pipelines.bin").exists());
    assert!(fix_image_cache(&cache, &job)
        .unwrap()
        .contains("already gone"));
    std::fs::remove_dir_all(&cache).unwrap();
}

/// Clears macOS's quarantine flag from the build and checks it is gone.
pub(crate) fn fix_quarantine(exe: &Path) -> Result<String, String> {
    if !crate::platform::is_quarantined(exe) {
        return Ok(format!("{} is no longer in quarantine.", exe.display()));
    }
    crate::platform::clear_quarantine(exe);
    if crate::platform::is_quarantined(exe) {
        return Err(format!(
            "{} is still in quarantine. Allow it in System Settings > Privacy & Security, or run: xattr -dr com.apple.quarantine \"{}\"",
            exe.display(),
            exe.display()
        ));
    }
    Ok(format!(
        "Cleared the quarantine flag from {} and checked it.",
        exe.display()
    ))
}

/// Sets the execute bit on the build and checks the system sees it.
pub(crate) fn fix_exec_bit(exe: &Path) -> Result<String, String> {
    #[cfg(unix)]
    {
        crate::platform::make_executable(exe);
        use std::os::unix::fs::PermissionsExt;
        let mode = exe
            .metadata()
            .map_err(|error| error.to_string())?
            .permissions()
            .mode();
        if mode & 0o111 == 0 {
            return Err(format!(
                "{} still is not executable (mode {mode:o}).",
                exe.display()
            ));
        }
        Ok(format!(
            "Set the execute bit on {} and checked it.",
            exe.display()
        ))
    }
    #[cfg(not(unix))]
    {
        let _ = exe;
        Ok("The system has no execute bit.".into())
    }
}

/// Clears read-only flags and proves both folders can be written.
pub(crate) fn fix_permissions(p: &Project, game_dir: &Path) -> Result<String, String> {
    let data = project_data(&p.repo);
    let cache = run_cache(&p.repo, game_dir);
    clear_read_only(&data);
    clear_read_only(&cache);
    if !diagnose::writable(&data) {
        return Err(format!("{} is still not writable.", data.display()));
    }
    if !diagnose::writable(&cache) {
        return Err(format!("{} is still not writable.", cache.display()));
    }
    Ok(format!(
        "Cleared read-only flags and wrote a probe in {} and {}.",
        data.display(),
        cache.display()
    ))
}

pub(crate) fn free_bytes(dir: &Path) -> Option<u64> {
    crate::platform::free_bytes(dir)
}

/// What freeing space removed and what it left: (removed, skipped with the reason).
pub(crate) type Freed = (Vec<String>, Vec<(String, String)>);

/// Folders other apps keep beside the game, never removed as "caches": Vice Mods VI's
/// `vicemods` (with its journal), mod folders, script and plugin folders.
pub(crate) const NEVER_FREED: &[&str] =
    &["vicemods", "mods", "scripts", "plugins", "update", "data"];

/// Removes the other projects' cache folders under `root`, best effort: a folder whose
/// game runs (`running`) is left alone, and one that cannot be removed (in use, access
/// denied) is skipped and the next one tried. Nothing here stops a program. When the
/// cache folder is the game folder or holds it (a setting pointed there), nothing is
/// removed: its folders are the game's and other apps' (Vice Mods VI's `vicemods`, `mods`).
pub(crate) fn free_other_caches(
    root: &Path,
    game: Option<&Path>,
    keep: &str,
    running: &dyn Fn(&str) -> bool,
    remove: &dyn Fn(&Path) -> std::io::Result<()>,
    log: &dyn Fn(String),
) -> Freed {
    let (mut removed, mut skipped) = (Vec::new(), Vec::new());
    let canonical = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    if let Some(game) = game.filter(|g| !g.as_os_str().is_empty()) {
        if canonical(game).starts_with(canonical(root)) {
            log(format!(
                "Left the shader cache folder {} alone: it is or holds the game folder.",
                root.display()
            ));
            return (removed, skipped);
        }
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return (removed, skipped);
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| !name.eq_ignore_ascii_case(keep) && name != "agility")
        .filter(|name| !NEVER_FREED.iter().any(|n| name.eq_ignore_ascii_case(n)))
        .collect();
    names.sort();
    for name in names {
        if running(&name) {
            log(format!("Kept the cache of {name}: its game is running."));
            skipped.push((name, "its game is running".to_string()));
            continue;
        }
        let dir = root.join(&name);
        clear_read_only(&dir);
        match remove(&dir) {
            Ok(()) => removed.push(name),
            Err(_) if !dir.exists() => removed.push(name),
            Err(error) => {
                log(format!("Skipped the cache of {name}: {error}"));
                skipped.push((name, error.to_string()));
            }
        }
    }
    (removed, skipped)
}

/// Whether a program runs from `name`'s install or build folder.
pub(crate) fn game_running_from(name: &str) -> bool {
    let ws = workspace();
    [ws.join("repos").join(name), ws.join("target").join(name)]
        .iter()
        .any(|dir| dir.is_dir() && crate::platform::programs_running_under(dir))
}

pub(crate) fn fix_disk(p: &Project, job: &Arc<Mutex<Job>>, game: &Path) -> Result<String, String> {
    let ws = workspace();
    let (removed, skipped) = free_other_caches(
        &cache_root(),
        Some(game),
        &slug(&p.repo),
        &game_running_from,
        &|dir| std::fs::remove_dir_all(dir),
        &|line| job.lock().unwrap().state.log.push(line),
    );
    disk_fix_outcome(removed.len(), skipped.len(), free_bytes(&ws))
}

/// What Fix and verify says after freeing space: `removed` caches went,
/// `skipped` were in use, and the install drive has `after` bytes free. It is
/// joined after the problem's title ("The install drive is nearly full."), so
/// each answer is a sentence of its own (#423).
pub(crate) fn disk_fix_outcome(
    removed: usize,
    skipped: usize,
    after: Option<u64>,
) -> Result<String, String> {
    let kept = if skipped == 0 {
        String::new()
    } else {
        format!(" {skipped} in use were left alone.")
    };
    let did = if removed == 0 {
        "There was no other project's shader cache to remove".to_string()
    } else {
        format!("Removed {removed} old shader cache(s)")
    };
    let Some(after) = after else {
        return Ok(format!("{did}.{kept}"));
    };
    let gb = after as f64 / 1024.0 / 1024.0 / 1024.0;
    if after < 6 * 1024 * 1024 * 1024u64 {
        return Err(format!(
            "{did}, and the install drive still has only {gb:.1} GB free.{kept} The launcher needs 6 GB there: free space on it, then run Fix and verify again."
        ));
    }
    Ok(format!(
        "{did}; the install drive now has {gb:.1} GB free.{kept}"
    ))
}

#[test]
pub(crate) fn the_disk_fix_answer_reads_as_its_own_sentence() {
    const GB: u64 = 1024 * 1024 * 1024;
    let error = disk_fix_outcome(0, 0, Some(3 * GB)).unwrap_err();
    assert!(
        error.starts_with("There was no other project's shader cache to remove, and"),
        "{error}"
    );
    assert!(error.contains("only 3.0 GB free."), "{error}");
    let error = disk_fix_outcome(2, 1, Some(GB)).unwrap_err();
    assert!(
        error.starts_with("Removed 2 old shader cache(s), and"),
        "{error}"
    );
    assert!(error.contains(" 1 in use were left alone."), "{error}");
    let done = disk_fix_outcome(3, 0, Some(20 * GB)).unwrap();
    assert_eq!(
        done,
        "Removed 3 old shader cache(s); the install drive now has 20.0 GB free."
    );
    assert_eq!(
        disk_fix_outcome(1, 0, None).unwrap(),
        "Removed 1 old shader cache(s)."
    );
}

#[test]
pub(crate) fn freeing_space_skips_busy_and_running_caches_and_keeps_going() {
    let root = std::env::temp_dir().join(format!("romevi-free-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for name in ["mine", "agility", "busy", "playing", "old"] {
        std::fs::create_dir_all(root.join(name)).unwrap();
        std::fs::write(root.join(name).join("shaders.bin"), b"x").unwrap();
    }
    let lines = Mutex::new(Vec::new());
    let (removed, skipped) = free_other_caches(
        &root,
        None,
        "MINE",
        &|name| name == "playing",
        &|dir| {
            if dir.ends_with("busy") {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "Access is denied. (os error 5)",
                ))
            } else {
                std::fs::remove_dir_all(dir)
            }
        },
        &|line| lines.lock().unwrap().push(line),
    );
    assert_eq!(removed, ["old"]);
    assert_eq!(
        skipped
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["busy", "playing"]
    );
    for name in ["mine", "agility", "busy", "playing"] {
        assert!(root.join(name).is_dir(), "{name} must stay");
    }
    assert!(!root.join("old").exists());
    assert_eq!(lines.lock().unwrap().len(), 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
pub(crate) fn freeing_space_never_touches_the_game_folder_or_mod_folders() {
    let root = std::env::temp_dir().join(format!("romevi-free-game-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for name in ["vicemods", "mods", "scripts", "old"] {
        std::fs::create_dir_all(root.join(name)).unwrap();
        std::fs::write(root.join(name).join("journal.json"), b"x").unwrap();
    }
    std::fs::write(root.join("menyoo.asi"), b"x").unwrap();
    let remove = |dir: &Path| std::fs::remove_dir_all(dir);
    let log = |_line: String| {};
    // The cache folder set to the game folder, or a folder above it: nothing goes.
    for game in [root.clone(), root.join("old")] {
        let (removed, _) = free_other_caches(&root, Some(&game), "x", &|_| false, &remove, &log);
        assert!(removed.is_empty());
    }
    for name in ["vicemods", "mods", "scripts", "old"] {
        assert!(
            root.join(name).join("journal.json").is_file(),
            "{name} must stay"
        );
    }
    // A cache folder beside the game: only build caches go, never mod folders or files.
    let elsewhere = std::env::temp_dir().join("romevi-free-game-elsewhere");
    let (removed, _) = free_other_caches(&root, Some(&elsewhere), "x", &|_| false, &remove, &log);
    assert_eq!(removed, ["old"]);
    assert!(root.join("vicemods").is_dir() && root.join("mods").is_dir());
    assert!(root.join("scripts").is_dir() && root.join("menyoo.asi").is_file());
    let _ = std::fs::remove_dir_all(&root);
}

/// Sets `K=V` lines in a switch block, replacing an existing value of the same name.
pub(crate) fn merge_switches(existing: &str, pairs: &[(String, String)]) -> String {
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect();
    for (name, value) in pairs {
        let wanted = format!("{name}={value}");
        let prefix = format!("{name}=");
        if let Some(line) = lines
            .iter_mut()
            .find(|line| line.trim_start().starts_with(&prefix))
        {
            *line = wanted;
        } else {
            lines.push(wanted);
        }
    }
    lines.join("\n")
}

/// Adds a switch the project's own docs recommend, then reads it back from the launch block.
pub(crate) fn fix_repo_switch(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &mut Launch,
    data: Option<&str>,
) -> Result<String, String> {
    let pairs: Vec<(String, String)> = data
        .unwrap_or("")
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    if pairs.is_empty() {
        return Err("the repo's switch line could not be read.".into());
    }
    l.extra = merge_switches(&l.extra, &pairs);
    let mut added = Vec::new();
    for (name, value) in &pairs {
        let wanted = format!("{name}={value}");
        if !l.extra.lines().any(|line| line.trim() == wanted) {
            return Err(format!("{wanted} did not stay in the launch switches."));
        }
        added.push(wanted);
    }
    {
        let mut job = job.lock().unwrap();
        match job.adjusted_switches_mut() {
            Some((repo, pending)) if repo == &p.repo => {
                for (name, value) in &pairs {
                    if let Some(slot) = pending.iter_mut().find(|(have, _)| have == name) {
                        slot.1 = value.clone();
                    } else {
                        pending.push((name.clone(), value.clone()));
                    }
                }
            }
            _ => job.set_adjusted_switches(Some((p.repo.clone(), pairs.clone()))),
        }
    }
    Ok(format!(
        "Set {} from the project's own notes and read it back; saved for the next Play.",
        added.join(", ")
    ))
}

/// Lowers the settings a crash needs, then checks that the result is below the limits.
pub(crate) fn fix_graphics(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &mut Launch,
    memory: bool,
) -> Result<String, String> {
    let before = l.graphics;
    let mut g = before;
    if memory {
        g.render_scale = g.render_scale.min(0.25);
        if g.output.height().is_some_and(|height| height > 1080) {
            g.output = OutputResolution::P1080;
        }
        // The memory saver gives idle memory back sooner: what out-of-memory crashes need.
        g.memory = g.memory.max(MemorySaver::Light);
    } else {
        g.render_scale = (g.render_scale - 0.15).max(0.25);
    }
    g.fix_8gb = true;
    g.series_s = true;
    if g == before {
        return Ok(format!(
            "The settings were already safe (render scale {:.2}).",
            g.render_scale
        ));
    }
    if g.render_scale > before.render_scale || !g.fix_8gb || !g.series_s {
        return Err("The lowered settings did not pass the check.".into());
    }
    l.graphics = g;
    l.series_s = g.series_s;
    l.scale = g.render_scale;
    l.output = g.output;
    if !l.extra.contains("VICTORY_TEXTURE_DROP_MIPS") {
        l.extra
            .push_str("\nVICTORY_TEXTURE_DROP_MIPS=2\nVICTORY_NULL_COLOR=grey");
    }
    if g.memory != before.memory {
        // This run's switches were made from the old level: add the new one's (later lines win).
        l.extra.push_str(&g.memory.lines());
    }
    job.lock()
        .unwrap()
        .set_adjusted_graphics(Some((p.repo.clone(), g)));
    Ok(format!(
        "Render scale {:.2} -> {:.2}, Series S, texture fix on, output {:?}, memory saver {:?}; saved for the next Play.",
        before.render_scale, g.render_scale, g.output, g.memory
    ))
}

/// The graphics device was lost: [`fix_graphics`]'s lighter step, and on larp with a card of
/// 10 GB of video memory or less (`vram_gb` under 11, the launcher's 2500 MB step), larp's
/// Lower stream budget too. larp's guide for 0x887A0005: "AMD / Low VRAM: Use series-s.cmd,
/// lower stream_budget, delete Larp\cache" (larpcity/larp, docs/troubleshooting-and-crashes.md,
/// section 1); its profile takes neither the render scale nor the texture switches (#448).
pub(crate) fn fix_graphics_device(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &mut Launch,
    larp: bool,
) -> Result<String, String> {
    let done = fix_graphics(job, p, l, false)?;
    if !larp_stream_budget_helps(larp, l.vram_gb) || l.graphics.runtime.stream_budget {
        return Ok(done);
    }
    let mut g = l.graphics;
    g.runtime.stream_budget = true;
    l.graphics = g;
    job.lock()
        .unwrap()
        .set_adjusted_graphics(Some((p.repo.clone(), g)));
    Ok(format!(
        "{done} larp's Lower stream budget on; saved for the next Play."
    ))
}

/// Whether the device fix turns on larp's Lower stream budget: larp, and a card known to have
/// less than 11 GB of video memory.
pub(crate) fn larp_stream_budget_helps(larp: bool, vram_gb: Option<f64>) -> bool {
    larp && vram_gb.is_some_and(|gb| gb > 0.0 && gb < 11.0)
}

#[test]
pub(crate) fn the_device_fix_lowers_larps_stream_budget_on_a_small_card() {
    assert!(larp_stream_budget_helps(true, Some(8.0)));
    assert!(larp_stream_budget_helps(true, Some(6.0)));
    assert!(!larp_stream_budget_helps(true, Some(12.0)));
    assert!(!larp_stream_budget_helps(true, None));
    assert!(!larp_stream_budget_helps(false, Some(8.0)));
    let job = Arc::new(Mutex::new(Job::default()));
    let mut launch = test_launch(std::env::temp_dir());
    launch.vram_gb = Some(8.0);
    launch.graphics.runtime.stream_budget = false;
    let done = fix_graphics_device(&job, &test_project(), &mut launch, true).unwrap();
    assert!(done.contains("stream budget"), "{done}");
    assert!(launch.graphics.runtime.stream_budget && launch.graphics.series_s);
    let (_, saved) = job.lock().unwrap().adjusted_graphics().cloned().unwrap();
    assert!(saved.runtime.stream_budget);
    // Another build: the stream budget is larp's alone.
    let mut other = test_launch(std::env::temp_dir());
    other.vram_gb = Some(8.0);
    other.graphics.runtime.stream_budget = false;
    fix_graphics_device(&job, &test_project(), &mut other, false).unwrap();
    assert!(!other.graphics.runtime.stream_budget);
}

/// Windows' commit (RAM and page file) ran out: Series S and the memory saver, which ask
/// Windows for less. The render scale, output and texture fix stay: they are for the card's
/// memory, which had room. The page file is the player's to change (the finding says how).
pub(crate) fn fix_commit(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &mut Launch,
) -> Result<String, String> {
    let before = l.graphics;
    let mut g = before;
    g.series_s = true;
    g.memory = g.memory.max(MemorySaver::Light);
    if g == before {
        return Ok(format!(
            "The settings were already light (Series S, memory saver {:?}).",
            g.memory
        ));
    }
    l.graphics = g;
    l.series_s = g.series_s;
    if g.memory != before.memory {
        // This run's switches were made from the old level: add the new one's (later lines win).
        l.extra.push_str(&g.memory.lines());
    }
    job.lock()
        .unwrap()
        .set_adjusted_graphics(Some((p.repo.clone(), g)));
    Ok(format!(
        "Series S, memory saver {:?}; render scale {:.2} and output {:?} kept; saved for the next Play.",
        g.memory, g.render_scale, g.output
    ))
}

#[test]
pub(crate) fn the_commit_fix_keeps_the_picture_and_lightens_memory() {
    let job = Arc::new(Mutex::new(Job::default()));
    let mut launch = test_launch(std::env::temp_dir());
    launch.series_s = false;
    launch.graphics.series_s = false;
    launch.graphics.render_scale = 0.75;
    launch.graphics.output = OutputResolution::P1440;
    launch.graphics.memory = MemorySaver::Normal;
    let done = fix_commit(&job, &test_project(), &mut launch).unwrap();
    assert!(done.contains("Series S"), "{done}");
    let g = launch.graphics;
    assert!(g.series_s && launch.series_s);
    assert_eq!(g.memory, MemorySaver::Light);
    assert_eq!(g.render_scale, 0.75);
    assert_eq!(g.output, OutputResolution::P1440);
    assert!(job.lock().unwrap().adjusted_graphics().is_some());
    // Run again: nothing more to change.
    assert!(fix_commit(&job, &test_project(), &mut launch)
        .unwrap()
        .contains("already"));
}

pub(crate) fn open_driver_page(vendor: Option<&str>) -> Result<String, String> {
    let url = match vendor {
        Some("nvidia") => "https://www.nvidia.com/Download/index.aspx",
        Some("amd") => "https://www.amd.com/en/support",
        Some("intel") => "https://www.intel.com/content/www/us/en/download-center/home.html",
        _ => "https://www.microsoft.com/en-us/windows/windows-update",
    };
    open_url(url)?;
    Ok(format!("Opened {url}; install what the maker offers."))
}

pub(crate) fn open_url(url: &str) -> Result<(), String> {
    crate::platform::open_url(url)
}

/// Runs one finding's fix with every check logged. `Ok(None)` is a finding with no automatic fix.
pub(crate) fn apply_finding(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
    exe: &Path,
    finding: &diagnose::Finding,
) -> Result<Option<String>, String> {
    let Some(id) = finding.fix else {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Warning: {} {}", finding.title, finding.detail));
        return Ok(None);
    };
    job.lock().unwrap().state.log.push(format!(
        "Fix and verify: {} {}",
        finding.title, finding.detail
    ));
    ctx.request_repaint();
    let logger = |line: String| {
        job.lock().unwrap().state.log.push(line);
        ctx.request_repaint();
    };
    let done = match id {
        diagnose::FIX_AGILITY => diagnose::fix_logging(
            id,
            exe,
            &repo_dir(&p.repo),
            &workspace().join("cache").join("agility"),
            &logger,
        ),
        diagnose::FIX_GAME_FILES => fix_game_files(l, &logger).inspect(|_| {
            // The window moves the game folder setting to the folder found.
            job.lock()
                .unwrap()
                .set_fixed_game_dir(Some(l.game_dir.display().to_string()));
        }),
        diagnose::FIX_TOOLS => fix_tools(job, ctx),
        diagnose::FIX_BUILD => fix_build(job, ctx, p, l),
        diagnose::FIX_CACHE => fix_cache(p, job, &l.game_dir),
        diagnose::FIX_CLEAR_SHADER_CACHE => clear_shader_cache(p),
        diagnose::FIX_IMAGE_CACHE => fix_image_cache(&run_cache(&p.repo, &l.game_dir), job),
        diagnose::FIX_PERMISSIONS => fix_permissions(p, &l.game_dir),
        diagnose::FIX_DISK => fix_disk(p, job, &l.game_dir),
        diagnose::FIX_GRAPHICS_MEMORY => fix_graphics(job, p, l, true),
        diagnose::FIX_COMMIT_MEMORY => fix_commit(job, p, l),
        diagnose::FIX_GRAPHICS_DEVICE => {
            let larp = crate::launch_profile::for_program(exe).is_some_and(|pr| pr.id == "larp");
            fix_graphics_device(job, p, l, larp)
        }
        diagnose::FIX_DRIVER_PAGE => open_driver_page(l.gpu_vendor),
        diagnose::FIX_REPO_SWITCH => fix_repo_switch(job, p, l, finding.data.as_deref()),
        diagnose::FIX_QUARANTINE => fix_quarantine(exe),
        diagnose::FIX_EXEC_BIT => fix_exec_bit(exe),
        _ => Err(format!("There is no fix called {id}.")),
    }
    .map(Some)
    .map_err(|error| format!("{} {error}", finding.title));
    if let Err(error) = &done {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not fix: {error}"));
    }
    done
}

/// Checks `p` for every known problem, runs each fix that `all` allows and checks the result.
pub(crate) fn run_fixes(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
    all: bool,
) -> Result<(), String> {
    let exe = project_exe(p)?;
    let ws = workspace();
    let data = project_data(&p.repo);
    let cache = run_cache(&p.repo, &l.game_dir);
    let last_log = job.lock().unwrap().state.last_log.clone();
    let check = diagnose::Check {
        exe: &exe,
        game_dir: &l.game_dir,
        repo_dir: &repo_dir(&p.repo),
        data: &data,
        cache: &cache,
        last_log: &last_log,
        switches: &check_switches(l, starts_native(&exe, l)),
        installed: true,
        game_ok: game_files_ok(&l.game_dir),
        unplugged: !drive_connected(&l.game_dir),
        slow: all,
        free_bytes: all.then(|| free_bytes(&ws)).flatten(),
        gpu: l.gpu_vendor,
        hardware: Some(&l.hardware),
        commit_fix: if last_log.is_empty() {
            diagnose::CommitFix::default()
        } else {
            commit_fix_reach(p, l)
        },
    };
    let findings = diagnose::preflight(&check);
    if findings.is_empty() {
        job.lock()
            .unwrap()
            .state
            .log
            .push("No known problem was found.".to_string());
        return Ok(());
    }
    let mut tried = 0;
    let mut failures = Vec::new();
    let without_game = runs_without_game(p, l);
    for finding in &findings {
        if finding.heavy && !all {
            job.lock().unwrap().state.log.push(format!(
                "Left for Fix and verify (heavy): {}",
                finding.title
            ));
            continue;
        }
        // A standalone program can run without the game folder, unless it is started the
        // VIctory way with the game; and without the Agility SDK when it does not name it.
        // The others cannot.
        if (without_game && finding.fix == Some(diagnose::FIX_GAME_FILES))
            || (p.runs_standalone()
                && finding.fix == Some(diagnose::FIX_AGILITY)
                && !diagnose::exe_names_agility(&exe))
        {
            continue;
        }
        tried += 1;
        match apply_finding(job, ctx, p, l, &exe, finding) {
            Ok(Some(done)) => {
                let mut j = job.lock().unwrap();
                j.state.log.push(format!("Fixed and checked: {done}"));
                if let (Some(telemetry), Some(id)) = (j.play.telemetry.as_mut(), finding.fix) {
                    telemetry.fixes(&[id]);
                }
            }
            Ok(None) => {}
            Err(error) => failures.push(error),
        }
        ctx.request_repaint();
    }
    if failures.is_empty() {
        job.lock().unwrap().state.log.push(format!(
            "Verified: {tried} problem(s) fixed or checked; every check passed."
        ));
        Ok(())
    } else {
        Err(failures.join(" | "))
    }
}

/// Full Fix and verify: rebuild first if the program is gone, then every other fix.
pub(crate) fn fix_known_problems(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Checking every known problem"));
    if project_exe(p).is_err() {
        let done = fix_build(job, ctx, p, l)?;
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Fixed and checked: {done}"));
    }
    run_fixes(job, ctx, p, l, true)
}

/// Whether a build's `play --help` is the play command of VIctory-NVIDIA and the forks with its
/// code: the one that applies the F1 menu's `victory-settings.txt` at every start and restarts the
/// game for it. Told from the program itself, so a build from git, a ZIP or one beside the game
/// is played the same way.
pub(crate) fn has_native_play(help: &str) -> bool {
    [
        "--series-s",
        "--res",
        "--dlss",
        "--set",
        "--no-framegen-ready",
    ]
    .into_iter()
    .all(|flag| help.split_whitespace().any(|word| word == flag))
}

/// The `victory play` arguments for this start, and notes for the log. Err: a launch argument
/// `play` does not take, so the start goes through `run`, where the F1 menu's choices do not apply.
pub(crate) fn native_nvidia_args(
    l: &Launch,
    help: &str,
) -> Result<(Vec<String>, Vec<String>), String> {
    let supports = |flag: &str| help.split_whitespace().any(|word| word == flag);
    let mut notes = Vec::new();
    let mut given: Vec<String> = Vec::new();
    let mut args = l.args.iter();
    while let Some(arg) = args.next() {
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(flag, value)| (flag, Some(value)));
        // `run`'s console choice, as `play` says it.
        if flag == "--console" {
            let value = inline.map(str::to_owned).or_else(|| args.next().cloned());
            match value.as_deref() {
                Some("series-s") => given.push("--series-s".into()),
                Some("series-x") => {}
                _ => return Err(format!("{arg} names no console")),
            }
            continue;
        }
        if !supports(flag) {
            return Err(format!(
                "the launch argument {flag} is one `play` does not take"
            ));
        }
        given.push(arg.clone());
        match flag {
            "--series-s" | "--no-framegen-ready" | "--framegen-ready" | "--preload"
                if inline.is_none() => {}
            "--res" | "--dlss" | "--framegen" | "--fg-type" | "--fps" | "--set" => {
                if inline.is_none() {
                    match args.next() {
                        Some(value) if !value.starts_with("--") => given.push(value.clone()),
                        _ => return Err(format!("the launch argument {flag} has no value")),
                    }
                }
            }
            _ => {
                return Err(format!(
                    "the launch argument {arg} is one `play` does not take"
                ))
            }
        }
    }
    let has = |flag: &str| given.iter().any(|arg| arg.split('=').next() == Some(flag));
    let mut native = Vec::new();
    if l.series_s && !has("--series-s") {
        native.push("--series-s".into());
    }
    if !has("--res") {
        // The F1 menu's own picture size wins over this one; it is only the first start's.
        match l.output {
            OutputResolution::Default | OutputResolution::P1440 => {}
            OutputResolution::P1080 => native.extend(["--res".into(), "1080to1440".into()]),
            OutputResolution::P2160 => native.extend(["--res".into(), "4k".into()]),
            other => notes.push(format!(
                "this build's play has no {other:?} output: it uses its own picture size (F1 menu, else 1440p)"
            )),
        }
    }
    native.extend(given);
    if !extra_names(&l.extra, "VICTORY_NATIVE_SIZE") {
        if let Some(size) = native_size_for_screen(screen_for_native_size()) {
            notes.push(format!(
                "this screen is not 16:9: the picture is {size} (VICTORY_NATIVE_SIZE), against this build stopping at the start on such screens; set VICTORY_NATIVE_SIZE in Launch options for another size"
            ));
        }
    }
    Ok((native, notes))
}

/// The file the F1 menu of `victory play` saves its choices in: `victory-settings.txt` in
/// `VICTORY_HOME`, else in `%LOCALAPPDATA%\victory` (the runtime's own home).
pub(crate) fn victory_menu_file() -> Option<PathBuf> {
    // Tests never read the player's own file.
    if cfg!(test) {
        return None;
    }
    let home = std::env::var_os("VICTORY_HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("victory"))
        })?;
    Some(home.join("victory-settings.txt"))
}

/// Drops from `switches` every one the F1 menu's file (`menu`) holds, with a value or
/// empty (empty: the player turned it off there).
pub(crate) fn without_f1_saved(switches: &mut std::collections::BTreeMap<&str, &str>, menu: &str) {
    for (name, _) in f1_menu_switches(menu) {
        switches.remove(name.as_str());
    }
}

#[test]
pub(crate) fn switches_saved_in_f1_are_left_to_the_menu() {
    let mut switches: std::collections::BTreeMap<&str, &str> = [
        ("VICTORY_RELAY", "2"),
        ("VICTORY_AMBIENT_SPECULAR", "1"),
        ("VICTORY_CARD_CPU_HEAP", "1"),
        ("VICTORY_FULLSCREEN", "1"),
    ]
    .into_iter()
    .collect();
    let menu = "# Saved by the F1 menu
VICTORY_RELAY=0
VICTORY_AMBIENT_SPECULAR=
VICTORY_FULLSCREEN=1
not a switch
";
    without_f1_saved(&mut switches, menu);
    assert_eq!(
        switches.into_iter().collect::<Vec<_>>(),
        vec![("VICTORY_CARD_CPU_HEAP", "1")]
    );
}

/// VIctory-NVIDIA v2026.11.29.01 sizes its picture after the main screen's shape
/// (apps/victory/src/native_1440p.rs), and players with a screen that is not 16:9 (21:9, 32:9,
/// 16:10, a scaled laptop) report it stopping with 0x80000003 at +0x247af2d or +0x56a2afd
/// (upstream issues #2055, #2060, #2073), which `VICTORY_NATIVE_SIZE=2560x1440`, the size it
/// had before, avoids. Some(that) for such a screen; None for a 16:9 one (within 1%, the
/// build's own rule) or one that is not known.
/// The main screen, for [`native_size_for_screen`]; none in tests, which never depend on the
/// screen of the machine they run on.
pub(crate) fn screen_for_native_size() -> Option<(u32, u32)> {
    if cfg!(test) {
        None
    } else {
        crate::platform::primary_screen()
    }
}

pub(crate) fn native_size_for_screen(screen: Option<(u32, u32)>) -> Option<&'static str> {
    let (w, h) = screen?;
    if w == 0 || h == 0 {
        return None;
    }
    let off = (u64::from(w) * 9).abs_diff(u64::from(h) * 16) * 100 > u64::from(h) * 16;
    off.then_some("2560x1440")
}

#[test]
pub(crate) fn a_screen_that_is_not_16_9_gets_the_old_picture_size() {
    for screen in [(2560, 1440), (1920, 1080), (3840, 2160), (1366, 768)] {
        assert_eq!(native_size_for_screen(Some(screen)), None, "{screen:?}");
    }
    for screen in [
        (3440, 1440),
        (5120, 1440),
        (2560, 1600),
        (1920, 1200),
        (1280, 800),
    ] {
        assert_eq!(
            native_size_for_screen(Some(screen)),
            Some("2560x1440"),
            "{screen:?}"
        );
    }
    assert_eq!(native_size_for_screen(None), None);
}

/// The memory saver on VIctory-NVIDIA (`victory play`). That build sizes its own pools for a
/// PC under 24 GB of RAM and a card of 8 GB or less, so the launcher only adds what its
/// docs/windows-memory.md measured against the crashes the saver is for:
/// - Light and up: two pipeline workers. Each compile asks the driver for commit; a 32 GB PC
///   with 8 workers' worth of compiles reached the Windows commit limit and closed, with two
///   it loaded past that point (the default is up to 8 on a PC with 32 GB or less).
/// - Very light: the VRAM kept for render targets that may come later, lowered from its
///   2,560 MiB (8 GB card) default to 768 MiB and given back once the targets settle (8 s):
///   with the default it was never given back on Series S, where targets stay under 1.5 GiB.
///   Also no title buffers on the card (`VICTORY_CARD_WINDOWS_MB=0`, from 9% of the card's
///   budget, about 630 MiB on an 8 GB card): 8 GB testers saw fewer stalls and distant
///   buildings drawn again once the card was full.
pub(crate) fn native_memory_switches(
    memory: MemorySaver,
) -> &'static [(&'static str, &'static str)] {
    match memory {
        MemorySaver::Normal => &[],
        MemorySaver::Light => &[("VICTORY_PIPELINE_WORKERS", "2")],
        MemorySaver::VeryLight => &[
            ("VICTORY_PIPELINE_WORKERS", "2"),
            ("VICTORY_CARD_ROOM_FOR_TARGETS_MB", "768"),
            ("VICTORY_CARD_ROOM_FOR_TARGETS_SETTLE_MS", "8000"),
            ("VICTORY_CARD_WINDOWS_MB", "0"),
        ],
    }
}

#[test]
pub(crate) fn memory_saver_on_native_play_sends_switches_the_build_reads() {
    let root = std::env::temp_dir().join(format!("romevi-nvidia-memory-{}", std::process::id()));
    let mut launch = test_launch(root.clone());
    let set = |launch: &Launch| -> Vec<String> {
        let command = native_nvidia_command(
            &root.join("victory.exe"),
            &root,
            &test_project(),
            launch,
            &[],
        );
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .filter(|arg| arg.starts_with("VICTORY_"))
            .collect()
    };
    launch.graphics.memory = MemorySaver::Normal;
    assert!(!set(&launch)
        .iter()
        .any(|a| a.starts_with("VICTORY_PIPELINE_WORKERS")));
    launch.graphics.memory = MemorySaver::Light;
    let light = set(&launch);
    assert!(light.contains(&"VICTORY_PIPELINE_WORKERS=2".to_string()));
    assert!(!light
        .iter()
        .any(|a| a.starts_with("VICTORY_CARD_ROOM_FOR_TARGETS")));
    launch.graphics.memory = MemorySaver::VeryLight;
    let very = set(&launch);
    assert!(very.contains(&"VICTORY_CARD_ROOM_FOR_TARGETS_MB=768".to_string()));
    assert!(very.contains(&"VICTORY_CARD_WINDOWS_MB=0".to_string()));
    // The player's own value wins.
    launch.extra = "VICTORY_PIPELINE_WORKERS=4".into();
    let own = set(&launch);
    assert!(own.contains(&"VICTORY_PIPELINE_WORKERS=4".to_string()));
    assert!(!own.contains(&"VICTORY_PIPELINE_WORKERS=2".to_string()));
}

/// Whether a start of `exe` with `l` goes through the build's own `victory play`, as [`play`]
/// decides it: the build offers it, and `play` takes this start's launch arguments.
pub(crate) fn starts_native(exe: &Path, l: &Launch) -> bool {
    victory_help(exe, "play")
        .filter(|help| has_native_play(help))
        .is_some_and(|help| native_nvidia_args(l, &help).is_ok())
}

/// What Fix and verify's commit fix (Series S and the memory saver) reaches when [`play`] starts
/// `p`, so the advice after a crash names only that (#444): another build was told about
/// VIctory-NVIDIA.
pub(crate) fn commit_fix_reach(p: &Project, l: &Launch) -> diagnose::CommitFix {
    if p.runs_standalone() {
        match standalone_start(p, l) {
            // Started bare: neither the console nor the switches are given.
            (false, None) => return diagnose::CommitFix::Nothing,
            (false, Some(start_fixes::RunCli::GameDir { console, .. })) => {
                return if console {
                    diagnose::CommitFix::SeriesS
                } else {
                    diagnose::CommitFix::Nothing
                };
            }
            _ => {}
        }
    }
    let Ok(exe) = project_exe(p) else {
        return diagnose::CommitFix::default();
    };
    commit_fix_for(
        &p.repo,
        &exe,
        crate::launch_profile::for_program(&exe).is_some(),
        || starts_native(&exe, l),
    )
}

/// [`commit_fix_reach`] for a program started with VIctory's `run` or `play`, or a launch
/// profile's (`profile`). `native`: whether it goes through VIctory-NVIDIA's own `play`.
pub(crate) fn commit_fix_for(
    repo: &str,
    exe: &Path,
    profile: bool,
    native: impl FnOnce() -> bool,
) -> diagnose::CommitFix {
    let stem = exe
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    // A profile passes only its own prefix's switches (larp: `LARP_`), never the memory saver's.
    if profile {
        return diagnose::CommitFix::SeriesS;
    }
    match crate::vicemods_bridge::runtime_of(repo, exe) {
        "cnf-larp" => diagnose::CommitFix::SeriesS,
        // ReVIctory reads `VICTORY_PIPELINE_WORKERS` but none of the memory saver's switches,
        // and Vesper only its own `VESPER_` ones (monte-alt/vesper README): both get Series S.
        "revictory" => diagnose::CommitFix::SeriesS,
        _ if stem == "vesper" => diagnose::CommitFix::SeriesS,
        _ if native() => diagnose::CommitFix::VictoryNvidia,
        _ => diagnose::CommitFix::Run,
    }
}

#[test]
pub(crate) fn the_commit_fix_is_told_per_runtime() {
    use diagnose::CommitFix;
    let reach = |repo: &str, exe: &str, profile: bool, native: bool| {
        commit_fix_for(repo, Path::new(exe), profile, || native)
    };
    assert_eq!(
        reach("x/VIctory-NVIDIA", "C:/t/victory.exe", false, true),
        CommitFix::VictoryNvidia
    );
    assert_eq!(
        reach("x/VIctory-LITE", "C:/t/victory.exe", false, false),
        CommitFix::Run
    );
    assert_eq!(
        reach("larpcity/larp", "C:/t/larp.exe", true, false),
        CommitFix::SeriesS
    );
    assert_eq!(
        reach("ReTerryDavis/ReVIctory", "C:/t/victory.exe", false, false),
        CommitFix::SeriesS
    );
    assert_eq!(
        reach("monte-alt/vesper", "C:/t/vesper.exe", false, false),
        CommitFix::SeriesS
    );
}

/// The switches a start sends, as the checks read them: the player's and the fixes' lines,
/// and, on a start through `victory play` (`native`), the memory saver's that only that start
/// sends, so advice already in effect is not offered and advice that is not still is.
pub(crate) fn check_switches(l: &Launch, native: bool) -> String {
    let mut text = l.extra.clone();
    if native {
        for (key, value) in native_memory_switches(l.graphics.memory) {
            text.push_str(&format!("\n{key}={value}"));
        }
    }
    text
}

#[test]
pub(crate) fn advice_the_memory_saver_already_sends_is_not_offered() {
    let mut launch = test_launch(std::env::temp_dir());
    launch.graphics.memory = MemorySaver::Light;
    let manifest = crate::known_problems::shipped().unwrap();
    let hardware = crate::known_problems::Hardware {
        gpus: vec![(Some("nvidia"), "NVIDIA GeForce RTX 4060".into())],
        ram_gb: Some(16.0),
        os_build: None,
        windows: true,
    };
    let offered = |switches: &str| {
        crate::known_problems::advice_for(&manifest, "owner_VIctory-NVIDIA", &hardware, switches)
            .iter()
            .any(|entry| entry.id == "victory-nvidia-commit-pipeline-workers")
    };
    // Through `victory play` the saver sends it: not offered.
    assert!(!offered(&check_switches(&launch, true)));
    // Through `run` (no native play, or a launch argument it does not take) it is not sent.
    assert!(offered(&check_switches(&launch, false)));
    launch.graphics.memory = MemorySaver::Normal;
    assert!(offered(&check_switches(&launch, true)));
    // A program that is not there has no native play.
    assert!(!starts_native(
        &std::env::temp_dir().join("no-such-victory.exe"),
        &launch
    ));
}

#[test]
pub(crate) fn the_players_value_wins_over_the_memory_saver_also_when_it_is_the_presets() {
    let root = std::env::temp_dir().join(format!("romevi-nvidia-preset-{}", std::process::id()));
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::write(
        root.join("scripts/play-foxhound.ps1"),
        "$settings = @{
VICTORY_PIPELINE_WORKERS = '4'
}",
    )
    .unwrap();
    let mut launch = test_launch(root.clone());
    launch.foxhound_preset = true;
    launch.graphics.memory = MemorySaver::Light;
    launch.extra = "VICTORY_PIPELINE_WORKERS=4".into();
    let command = native_nvidia_command(
        &root.join("victory.exe"),
        &root,
        &test_project(),
        &launch,
        &[],
    );
    let args: Vec<_> = command
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert!(
        !args.iter().any(|a| a == "VICTORY_PIPELINE_WORKERS=2"),
        "{args:?}"
    );
    let _ = std::fs::remove_dir_all(root);
}

/// The Streamline folder a build's own `play` is given: its `nvidia-sdk` copy, else the player's
/// checked download in `fetched`.
pub(crate) fn native_streamline_dir(root: &Path, fetched: &Path) -> Option<PathBuf> {
    let own = root.join("nvidia-sdk/Streamline/bin/x64");
    if own.join("sl.interposer.dll").is_file() {
        return Some(own);
    }
    let base = crate::streamline::needed(false, false);
    crate::streamline::missing(fetched, &base)
        .is_none()
        .then(|| fetched.to_path_buf())
}

#[test]
pub(crate) fn an_auto_dlss_preset_is_sent_as_the_default_model() {
    // #195: miranda refuses VICTORY_DLSS_PRESET=auto ("not one of default, e, f, j, k, l, m").
    let root = std::env::temp_dir().join(format!("romevi-dlss-preset-{}", std::process::id()));
    let mut launch = test_launch(root.clone());
    launch.extra = "VICTORY_DLSS_PRESET=auto\nVICTORY_AMBIENT=0.6".into();
    let p = test_project();
    let help = "--series-s --res --dlss --set --no-framegen-ready";
    let (args, _) = native_nvidia_args(&launch, help).unwrap();
    let command = native_nvidia_command(&root.join("victory.exe"), &root, &p, &launch, &args);
    let command_args: Vec<_> = command
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    assert!(command_args
        .iter()
        .any(|a| a == "VICTORY_DLSS_PRESET=default"));
    assert!(!command_args.iter().any(|a| a == "VICTORY_DLSS_PRESET=auto"));
    let mut run = Command::new("victory");
    victory_env(&mut run, &p, &launch);
    let preset = run
        .get_envs()
        .find(|(key, _)| *key == "VICTORY_DLSS_PRESET")
        .and_then(|(_, value)| value)
        .map(|value| value.to_string_lossy().into_owned());
    assert_eq!(preset.as_deref(), Some("default"));
    // A model letter is left as it is.
    launch.extra = "VICTORY_DLSS_PRESET=k".into();
    let mut run = Command::new("victory");
    victory_env(&mut run, &p, &launch);
    assert!(run
        .get_envs()
        .any(|(key, value)| key == "VICTORY_DLSS_PRESET" && value.is_some_and(|v| v == "k")));
}

#[test]
pub(crate) fn a_cache_inside_the_game_folder_is_not_given_to_the_build() {
    // #244: the workspace inside the game folder; the build refuses such a cache.
    let inside = project_cache("owner/test");
    let game = inside.parent().unwrap().parent().unwrap().to_path_buf();
    let cache = run_cache("owner/test", &game);
    assert!(!cache.starts_with(&game), "{}", cache.display());
    let elsewhere = PathBuf::from("Z:/nowhere/game");
    assert_eq!(
        run_cache("owner/test", &elsewhere),
        project_cache("owner/test")
    );
}

#[test]
pub(crate) fn native_play_is_given_the_players_nvidia_files_when_the_build_has_none() {
    let root = std::env::temp_dir().join(format!("romevi-native-sl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let build = root.join("build");
    let fetched = root.join("streamline");
    std::fs::create_dir_all(&build).unwrap();
    // Nothing anywhere: nothing is given.
    assert_eq!(native_streamline_dir(&build, &fetched), None);
    // The player's checked download.
    std::fs::create_dir_all(&fetched).unwrap();
    for file in crate::streamline::needed(false, false) {
        std::fs::write(fetched.join(file), file).unwrap();
    }
    assert_eq!(
        native_streamline_dir(&build, &fetched),
        None,
        "not checked yet"
    );
    crate::streamline::record_for_tests(&fetched, &crate::streamline::needed(false, false));
    assert_eq!(
        native_streamline_dir(&build, &fetched),
        Some(fetched.clone())
    );
    // The build's own copy wins.
    let own = build.join("nvidia-sdk/Streamline/bin/x64");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("sl.interposer.dll"), b"x").unwrap();
    assert_eq!(native_streamline_dir(&build, &fetched), Some(own));
    let _ = std::fs::remove_dir_all(&root);
}

pub(crate) fn native_nvidia_command(
    exe: &Path,
    root: &Path,
    p: &Project,
    l: &Launch,
    args: &[String],
) -> Command {
    let baseline = if l.foxhound_preset {
        std::fs::read_to_string(root.join("scripts/play-foxhound.ps1"))
            .ok()
            .and_then(|script| script_preset::parse(&script).ok())
            .map(|(switches, _)| switches)
            .unwrap_or_default()
    } else {
        String::new()
    };
    let defaults: std::collections::BTreeMap<_, _> = baseline
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect();
    let mut command = Command::new(exe);
    command
        .current_dir(root)
        .stdin(Stdio::null())
        .arg("play")
        .arg(l.game_dir.join(EXE_NAME));
    let mut switches = std::collections::BTreeMap::new();
    // Every switch the player's lines name, also one left out below for equalling the preset's.
    let mut named = std::collections::BTreeSet::new();
    switches.insert("VICTORY_FULLSCREEN", if l.fullscreen { "1" } else { "0" });
    for (key, value) in l.extra.lines().filter_map(|line| line.split_once('=')) {
        let (key, value) = (key.trim(), value.trim());
        if key.starts_with("VICTORY_")
            && !matches!(
                key,
                "VICTORY_GAME_DIR" | "VICTORY_CACHE_DIR" | "VICTORY_DATA_DIR"
            )
            && !key.starts_with("VICTORY_MENU_")
        {
            named.insert(key);
            let value = if key == "VICTORY_DLSS_PRESET" {
                start_fixes::dlss_preset(value).unwrap_or(value)
            } else {
                value
            };
            if defaults.get(key).copied() == Some(value) {
                switches.remove(key);
            } else {
                switches.insert(key, value);
            }
        }
    }
    // The memory saver's own switches are mostly KLBF Lab's, which this build does not read.
    // These are the ones it does read for the same need; a player's own value wins.
    for (key, value) in native_memory_switches(l.graphics.memory) {
        if !named.contains(key) {
            switches.insert(key, value);
        }
    }
    if !named.contains("VICTORY_NATIVE_SIZE") {
        if let Some(size) = native_size_for_screen(screen_for_native_size()) {
            switches.insert("VICTORY_NATIVE_SIZE", size);
        }
    }
    // `victory play` puts `--set` over what the F1 menu saved, so a switch the player
    // chose in F1 would be undone at every start: those are left to the menu.
    let saved = victory_menu_file()
        .and_then(|file| std::fs::read_to_string(file).ok())
        .unwrap_or_default();
    without_f1_saved(&mut switches, &saved);
    // A DLSS model the menu of another build saved as `auto`, which this one refuses (#195).
    let saved_auto = f1_menu_switches(&saved)
        .iter()
        .rev()
        .find(|(name, _)| name == "VICTORY_DLSS_PRESET")
        .is_some_and(|(_, value)| start_fixes::dlss_preset(value).is_some());
    if saved_auto && !named.contains("VICTORY_DLSS_PRESET") {
        switches.insert("VICTORY_DLSS_PRESET", "default");
    }
    command
        .env("VICTORY_GAME_DIR", &l.game_dir)
        .env("VICTORY_DATA_DIR", project_data(&p.repo))
        .env("VICTORY_CACHE_DIR", run_cache(&p.repo, &l.game_dir));
    // NVIDIA's files: the build's own copy, else the ones the player got with "Get NVIDIA's
    // files" (checked as NVIDIA's). Without either the build says frame generation is off.
    if std::env::var_os("VICTORY_STREAMLINE_DIR").is_none() {
        if let Some(dir) = native_streamline_dir(root, &crate::streamline::default_dir()) {
            command.env("VICTORY_STREAMLINE_DIR", dir);
        }
    }
    for (key, value) in switches {
        command.arg("--set").arg(format!("{key}={value}"));
    }
    command.args(args);
    command
}

#[test]
pub(crate) fn native_nvidia_play_keeps_f1_defaults_and_passes_profile_overrides() {
    let root = std::env::temp_dir().join(format!("romevi-nvidia-play-{}", std::process::id()));
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    let script = root.join("scripts/play-foxhound.ps1");
    std::fs::write(&script, "$settings = @{\nVICTORY_DLSS = 'quality'\n}").unwrap();
    let mut launch = test_launch(root.clone());
    launch.foxhound_preset = true;
    launch.extra = "VICTORY_DLSS=quality\nVICTORY_AMBIENT=0.6".into();
    let help = "--series-s --res --dlss --set --no-framegen-ready";
    assert!(has_native_play(help) && !has_native_play("--series-s --res"));
    let (args, _) = native_nvidia_args(&launch, help).unwrap();
    let command = native_nvidia_command(
        &root.join("victory.exe"),
        &root,
        &test_project(),
        &launch,
        &args,
    );
    let command_args: Vec<_> = command
        .get_args()
        .map(|arg| arg.to_string_lossy())
        .collect();
    assert_eq!(command_args[0], "play");
    assert!(command_args.iter().any(|arg| arg == "--series-s"));
    assert!(command_args.iter().any(|arg| arg == "VICTORY_AMBIENT=0.6"));
    assert!(!command_args
        .iter()
        .any(|arg| arg.starts_with("VICTORY_DLSS=")));
    launch.args = vec!["--strict".into()];
    assert!(native_nvidia_args(&launch, help)
        .unwrap_err()
        .contains("--strict"));
    // `run`'s console flag is said the `play` way, and no output refuses `play`.
    launch.series_s = false;
    launch.args = vec!["--console".into(), "series-s".into()];
    for output in [
        OutputResolution::P720,
        OutputResolution::P936,
        OutputResolution::Screen,
    ] {
        launch.output = output;
        let (args, notes) = native_nvidia_args(&launch, help).unwrap();
        assert_eq!(args, ["--series-s"]);
        assert_eq!(notes.len(), 1, "{output:?}");
    }
    launch.args = vec!["--console=series-x".into(), "--dlss".into(), "dlaa".into()];
    launch.output = OutputResolution::P1080;
    let (args, notes) = native_nvidia_args(&launch, help).unwrap();
    assert_eq!(args, ["--res", "1080to1440", "--dlss", "dlaa"]);
    assert!(notes.is_empty());
    std::fs::remove_file(script).unwrap();
    std::fs::remove_dir(root.join("scripts")).unwrap();
    std::fs::remove_dir(root).unwrap();
}

/// The program of a project that is not started the VIctory way: its archive's program, else
/// the one its Rust build made.
pub(crate) fn standalone_program(p: &Project) -> Result<PathBuf, String> {
    if let Some(exe) = p.archive_program() {
        return Ok(exe);
    }
    let exe = rust_install(&p.repo)
        .and_then(|install| install.executable)
        .ok_or("This Rust workspace has no runnable binary.")?;
    Ok(target_dir(&p.repo).join(exe))
}

/// The harness run's watch, once the job reached the game's own start ("Playing"): the fixes,
/// shader steps and warm-up before it are not what the scenario judges.
pub(crate) fn harness_of(j: &Job) -> Option<Arc<crate::harness::Live>> {
    j.dev
        .harness
        .clone()
        .filter(|_| j.state.stage == msg_str!("Playing"))
}

/// Developer mode's test harness (harness.rs): one start the way Run in console does it, with the
/// scenario's switches and arguments, watched by it. The verdict stays with the job; the end of
/// [`App::start`] writes it, scrubbed. Ok only when it passed.
pub(crate) fn harness_run(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
    scenario: &crate::harness::Scenario,
) -> Result<(), String> {
    use crate::harness;
    let fork = p.archive_program().is_some_and(|exe| is_victory_fork(&exe));
    let defaults: &[&str] = if !p.runs_standalone() || fork {
        harness::VICTORY_FAIL_MARKERS
    } else {
        &[]
    };
    let live = Arc::new(harness::Live::new(scenario.clone(), defaults)?);
    for (name, value) in &scenario.env {
        l.extra.push_str(&format!(
            "
{name}={value}"
        ));
    }
    l.args.extend(scenario.args.iter().cloned());
    let data = project_data(&p.repo);
    let crashes = harness::crash_sizes(&data);
    {
        let mut j = job.lock().unwrap();
        j.state.log.push(format!(
            "Test harness: scenario {} ({} s at most, up for {} s).",
            scenario.name, scenario.timeout_s, scenario.min_alive_s
        ));
        j.dev.harness = Some(live.clone());
    }
    let result = play(job, ctx, p, l, &saves::LaunchSave::Continue);
    let stopped = job.lock().unwrap().process.stopped;
    let commit = std::fs::read_to_string(built_file(&p.repo))
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty());
    let verdict = live.verdict(
        &p.repo,
        result.err(),
        stopped,
        harness::crash_growth(&data, &crashes),
        commit,
    );
    let outcome = verdict.result;
    let first = verdict.reasons.first().cloned();
    let mut j = job.lock().unwrap();
    j.state.log.push(format!(
        "Test harness: {} ({} s).",
        outcome.word().to_uppercase(),
        verdict.duration_s
    ));
    for reason in &verdict.reasons {
        j.state.log.push(format!("  {reason}"));
    }
    j.dev.harness = None;
    j.dev.harness_verdict = Some((verdict, None));
    match outcome {
        harness::Outcome::Pass => Ok(()),
        _ => Err(first.unwrap_or_else(|| "the test harness run did not pass".into())),
    }
}

/// Writes the job's harness verdict to `logs/harness/` and names the file in the log.
pub(crate) fn write_harness_verdict(job: &Arc<Mutex<Job>>, p: &Project, private: &[String]) {
    let mut j = job.lock().unwrap();
    let Some((verdict, file)) = j.dev.harness_verdict.as_mut() else {
        return;
    };
    let line = match crate::harness::write(&workspace(), &slug(&p.repo), verdict, private) {
        Ok(path) => {
            let line = format!("Test harness verdict: {}", path.display());
            *file = Some(path);
            line
        }
        Err(error) => format!("Test harness: the verdict could not be written: {error}"),
    };
    j.state.log.push(line);
}

/// How a standalone project starts: whether it is a VIctory fork shipped under another name,
/// and the `run` command of another program, when it has one.
pub(crate) fn standalone_start(p: &Project, l: &Launch) -> (bool, Option<start_fixes::RunCli>) {
    standalone_start_with(p, &l.program_args)
}

/// Whether Play of `p` asks which save to start from: a game build, and a standalone one
/// that is started the VIctory way, with the launcher's saves (a renamed fork, or a program
/// with VIctory's `run` command, such as larp; #413). `program_args` are the player's own
/// arguments for the program.
pub(crate) fn asks_for_save(p: &Project, program_args: &[String]) -> bool {
    if !p.runs_standalone() {
        return true;
    }
    let (fork, cli) = standalone_start_with(p, program_args);
    fork || cli == Some(start_fixes::RunCli::Victory)
}

pub(crate) fn standalone_start_with(
    p: &Project,
    program_args: &[String],
) -> (bool, Option<start_fixes::RunCli>) {
    // A Victory fork shipped under another name (RAZDA4A_XEN.exe) is played the Victory way,
    // not run bare: it exports the Agility symbols and has a `run` command.
    let fork = p.archive_program().is_some_and(|exe| is_victory_fork(&exe));
    // Another program the player gave no arguments of their own to: its `run` command, when it
    // has one, says how it starts a game. Run bare, such a program only prints its help and
    // ends with exit code 2 (a renamed fork such as Leonida or vesper; AnyXboxX's wrapper).
    let cli = if p.runs_standalone() && !fork && program_args.is_empty() {
        standalone_program(p)
            .ok()
            .map(|exe| crate::platform::program_for(&exe).0)
            .filter(|exe| {
                std::fs::read(exe).is_ok_and(|bytes| start_fixes::names_console_titles(&bytes))
            })
            .and_then(|exe| victory_help(&exe, "run"))
            .and_then(|help| start_fixes::run_cli(&help))
    } else {
        None
    };
    (fork, cli)
}

/// A standalone program that starts without the game folder: not a fork, and no `run`
/// command that is given the game (#285, #292: vesper was started with a game program that
/// the skipped game-files check would have found missing).
pub(crate) fn runs_without_game(p: &Project, l: &Launch) -> bool {
    p.runs_standalone() && standalone_start(p, l) == (false, None)
}

/// The framework's switch for strict handle checks in the sandbox that draws server pages
/// (Settings › Shaders and launch). `1` keeps them, as the sandbox has them; `0` turns them off,
/// for graphics drivers that crash the page host with them (some of NVIDIA's).
pub(crate) const PAGES_STRICT_HANDLES: &str = "ROMEVI_PAGES_STRICT_HANDLES";

/// [`PAGES_STRICT_HANDLES`]'s value for the player's choice.
pub(crate) fn pages_strict_handles_value(on: bool) -> &'static str {
    if on {
        "1"
    } else {
        "0"
    }
}

#[cfg(test)]
#[test]
pub(crate) fn pages_strict_handles_stay_on_unless_turned_off() {
    assert!(!Saved::default().pages_strict_handles_off);
    assert_eq!(pages_strict_handles_value(true), "1");
    assert_eq!(pages_strict_handles_value(false), "0");
    // Saved only when off: a settings file without it keeps them on.
    let saved: Saved = serde_json::from_str("{}").unwrap();
    assert!(!saved.pages_strict_handles_off);
    let json = serde_json::to_string(&saved).unwrap();
    assert!(!json.contains("pages_strict_handles_off"));
}

/// A ROME VI build's shaders prepared ahead by its package (`bin\prepare-shaders.ps1`, which runs
/// the game client's `prepare-shaders` with the same folders and launch options as a start),
/// and their pipelines too when the build says so. The game must not run (same cache). The outer
/// error is the player's Stop; the inner one the preparation's own failure.
pub(crate) fn prepare_channel_shaders(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &Launch,
) -> Result<Result<(), String>, String> {
    if !cfg!(windows) {
        return Err(msg_str!("The ROME VI game client runs on Windows only.").into());
    }
    let package = channel_package(&p.repo).ok_or(msg_str!(
        "This build's files are incomplete: press Fix and verify, or install it again."
    ))?;
    let features = crate::package_features::read(&package)
        .filter(|f| f.prepare_shaders)
        .ok_or(msg_str!(
            "This build cannot prepare its shaders ahead: update it to a newer version."
        ))?;
    if !l.game_dir.join("game_scarlett_master.exe").is_file() {
        return Err(msg_str!(
            "The game folder is not set, or the game is not in it: choose it in Settings › Game."
        )
        .into());
    }
    let script = features.file(
        &package,
        features.prepare_shaders_script.as_ref(),
        "bin/prepare-shaders.ps1",
    );
    if !script.is_file() {
        return Err(msg_str!(
            "This build's files are incomplete: press Fix and verify, or install it again."
        )
        .into());
    }
    // The package's scripts take the game's folder from here, as at a start.
    std::fs::write(
        package.join("game-dir.txt"),
        format!("{}\n", l.game_dir.display()),
    )
    .map_err(|error| msg!("Could not prepare the game client: {error}"))?;
    let mut command = Command::new("powershell.exe");
    command
        .current_dir(&package)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script);
    if l.prepare_pipelines {
        command.arg("-Pipelines");
    }
    if let Some(cache) = channel_cache(job, p, l, &package, Some(&features)) {
        command.env(CHANNEL_CACHE_VAR, cache);
    }
    hide_window(&mut command);
    stage(
        job,
        ctx,
        if l.prepare_pipelines {
            msg_str!("Preparing the game's shaders and pipelines (the first time can take long)")
        } else {
            msg_str!("Preparing the game's shaders (the first time takes minutes)")
        },
    );
    let began = std::time::Instant::now();
    let ran = run_stoppable(job, ctx, &mut command);
    shader_prep_took(job, began);
    ran
}

/// The variable that names a channel build's shader cache to its package's `launch.ps1`.
pub(crate) const CHANNEL_CACHE_VAR: &str = "ROMEVI_CACHE_DIR";

/// The shader and pipeline cache a channel build's package is given, where its features.json
/// says it takes one (`cache_from_launcher`): the launcher's folder for the channel
/// ([`run_cache`]: the channel's own folder in the shader cache folder, named as its other
/// folders are), one each for Dev, Custom, Alpha, Beta and Release, shared by every build the
/// channel installs, so an update keeps its pipelines (the runtime keys what it keeps, and
/// makes again what a new version cannot use). The first time, the cache the installed package
/// kept itself is moved there. None for a package that keeps its own (`<package>\cache`).
pub(crate) fn channel_cache(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
    package: &Path,
    features: Option<&crate::package_features::Features>,
) -> Option<PathBuf> {
    if !features.is_some_and(|f| f.cache_from_launcher) {
        return None;
    }
    let shared = run_cache(&p.repo, &l.game_dir);
    adopt_package_cache(&package.join("cache"), &shared, &|line| {
        job.lock().unwrap().state.log.push(line)
    });
    Some(shared)
}

/// Moves a package's own cache folder (`own`) to its channel's shared one when that is missing
/// or empty, so none of its shaders and pipelines are lost: a rename on the same drive, else a
/// copy and a delete. A shared folder that already holds something is kept as it is, and so is
/// the package's (an update removes it with the package). Whether it moved.
pub(crate) fn adopt_package_cache(own: &Path, shared: &Path, log: &dyn Fn(String)) -> bool {
    let holds = |dir: &Path| std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some());
    if !holds(own) || holds(shared) {
        return false;
    }
    // An empty shared folder goes, so the package's can be renamed into its place.
    let _ = std::fs::remove_dir(shared);
    match move_dir(own, shared, log) {
        Ok(()) => {
            log(format!(
                "Moved the build's shader cache from {} to {}, shared by the channel's builds.",
                own.display(),
                shared.display()
            ));
            true
        }
        Err(error) => {
            log(format!(
                "Could not move the build's shader cache from {} to {}: {error}",
                own.display(),
                shared.display()
            ));
            false
        }
    }
}

#[cfg(test)]
#[test]
pub(crate) fn a_packages_own_cache_moves_to_its_channels_once() {
    let root = std::env::temp_dir().join(format!("rv-channel-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (own, shared) = (
        root.join("package").join("cache"),
        root.join("shader-cache").join("dev"),
    );
    let log = |_: String| {};
    // Nothing kept by the package: nothing moves.
    assert!(!adopt_package_cache(&own, &shared, &log));
    std::fs::create_dir_all(own.join("pipelines")).unwrap();
    std::fs::write(own.join("pipelines").join("blob"), b"pipeline").unwrap();
    // An empty shared folder (made by an earlier start) takes the package's cache.
    std::fs::create_dir_all(&shared).unwrap();
    assert!(adopt_package_cache(&own, &shared, &log));
    assert_eq!(
        std::fs::read(shared.join("pipelines").join("blob")).unwrap(),
        b"pipeline"
    );
    assert!(!own.exists(), "moved, not copied");
    // A shared folder that holds a cache is never replaced, and the package's stays.
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("older"), b"x").unwrap();
    assert!(!adopt_package_cache(&own, &shared, &log));
    assert!(own.join("older").exists() && !shared.join("older").exists());
    std::fs::remove_dir_all(&root).unwrap();
}

/// A ROME VI package's list of its runtimes (`bin\runtimes.json`, or where its features.json
/// says), read; `None` for a package that lists none.
pub(crate) fn channel_runtimes(
    package: &Path,
) -> Option<(PathBuf, crate::romevi::client_runtimes::Manifest)> {
    let file = crate::package_features::read(package).map_or_else(
        || package.join("bin").join("runtimes.json"),
        |features| features.file(package, features.runtimes.as_ref(), "bin/runtimes.json"),
    );
    let manifest = crate::romevi::client_runtimes::read(&file)?;
    Some((package.join("bin"), manifest))
}

/// Where downloaded runtimes are kept, by their SHA-256, for every build.
pub(crate) fn client_runtimes_cache() -> PathBuf {
    workspace().join("cache").join("client-runtimes")
}

/// Repairs a ROME VI build's runtimes from their publishers (client_runtimes.rs): every required
/// one, or the component `name` (an optional one is installed so). The game must not run (its
/// files are in use).
pub(crate) fn runtimes_job(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    name: Option<&str>,
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Checking the game's runtimes"));
    let package = channel_package(&p.repo).ok_or(msg_str!(
        "This build's files are incomplete: press Fix and verify, or install it again."
    ))?;
    let (bin, manifest) = channel_runtimes(&package).ok_or(msg_str!(
        "This build does not list its runtimes. Fix and verify checks its files."
    ))?;
    let chosen: Vec<_> = manifest
        .runtimes
        .into_iter()
        .filter(|runtime| name.map_or(runtime.required, |name| runtime.name == name))
        .collect();
    if chosen.is_empty() {
        return Err(msg_str!("This build does not list that runtime.").into());
    }
    let say = |line: String| {
        job.lock().unwrap().state.log.push(line);
        ctx.request_repaint();
    };
    let downloading = || stage(job, ctx, msg_str!("Downloading the game's runtimes"));
    let laid = crate::romevi::client_runtimes::lay(
        &bin,
        &chosen,
        &client_runtimes_cache(),
        &crate::romevi::client_runtimes::Http::new(),
        &say,
        &downloading,
    )?;
    say(format!(
        "Runtimes: {} file(s) already right, {} put in place, {} download(s).",
        laid.kept, laid.copied, laid.downloaded
    ));
    Ok(())
}

/// Starts the installed build of `p`, warming its shaders first when the player asked for that.
/// Starts a channel's game client into the server Join chose: its package's `bin\launch.ps1`
/// with the game folder written beside it (`game-dir.txt`) and the private link to this
/// launcher in its environment (romevi::online::GameLink), which stays open, with the server's
/// lease, until the game ends. The client starts only from the launcher, and only into a server,
/// except Developer mode's "Launch single-player" ([`Launch::single_player`]): the same package,
/// options, settings, keys and shader cache, started as the plain game (`launch.ps1
/// -SinglePlayer`: no framework, no server, no online mode, the game's own saves), with a link
/// that is the launcher's session alone.
pub(crate) fn play_channel(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
) -> Result<(), String> {
    let server = if l.single_player {
        None
    } else {
        Some(l.server.clone().ok_or(msg_str!(
            "ROME VI plays online only: choose a server on the Servers page and press Join."
        ))?)
    };
    if !cfg!(windows) {
        return Err(msg_str!("The ROME VI game client runs on Windows only.").into());
    }
    let title = l.game_dir.join("game_scarlett_master.exe");
    if !title.is_file() {
        return Err(msg_str!(
            "The game folder is not set, or the game is not in it: choose it in Settings › Game."
        )
        .into());
    }
    // bin\larp-multiplayer.exe: the package's folder is the one above bin.
    let package = channel_package(&p.repo).ok_or(msg_str!(
        "This build's files are incomplete: press Fix and verify, or install it again."
    ))?;
    std::fs::write(
        package.join("game-dir.txt"),
        format!("{}\n", l.game_dir.display()),
    )
    .map_err(|error| msg!("Could not prepare the game client: {error}"))?;
    // What the last run applied is not this one's: the runtime writes its own once it starts.
    let _ = std::fs::remove_file(crate::larp_settings::status_file(
        &crate::larp_settings::package_file(&package),
    ));
    // The launch options (options.ini, launch_options.rs): the launcher's own keys for this
    // start, then the file as the game starts with it, so the build's Game settings can tell
    // a change made while it runs.
    let features = crate::package_features::read(&package);
    let options = crate::launch_options::path(&package);
    let options_text = std::fs::read_to_string(&options).unwrap_or_default();
    let for_start = crate::launch_options::for_start(&options_text, features.as_ref());
    if for_start != options_text {
        if let Err(error) = crate::larp_settings::write(&options, &for_start) {
            job.lock()
                .unwrap()
                .state
                .log
                .push(format!("Could not write options.ini: {error}"));
        }
    }
    let state = project_state(&p.repo);
    let _ = std::fs::create_dir_all(&state);
    let _ = std::fs::write(crate::launch_options::started_file(&state), &for_start);
    // The channel's shader cache, shared by its builds, where the package takes it.
    let cache = channel_cache(job, p, l, &package, features.as_ref());
    // The build's "Prepare before each Play": its package prepares the shaders first. A failure
    // is logged and Play goes on (the game prepares them while it plays); Stop stops Play.
    if l.prepare_shaders && features.as_ref().is_some_and(|f| f.prepare_shaders) {
        if let Err(error) = prepare_channel_shaders(job, ctx, p, l)? {
            job.lock().unwrap().state.log.push(format!(
                "Preparing the shaders failed ({error}); the game prepares them while it plays."
            ));
        }
    }
    if server.is_none() && !features.as_ref().is_some_and(|f| f.single_player) {
        return Err(msg_str!(
            "This build cannot start single player: update it to a newer version."
        )
        .into());
    }
    let link = match &server {
        Some(server) => crate::romevi::online::GameLink::start(
            &server.address,
            server.portal_id(),
            server.key.as_deref(),
        )?,
        None => crate::romevi::online::GameLink::single_player()?,
    };
    let mut command = Command::new("powershell.exe");
    command
        .current_dir(&package)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(package.join("bin").join("launch.ps1"))
        // The multiplayer program (bin\larp-multiplayer.exe) with the ROME VI client DLL, online;
        // the same program without it, as the plain game, for single player.
        .arg(if server.is_some() {
            "-Multiplayer"
        } else {
            "-SinglePlayer"
        });
    if l.series_s {
        command.arg("-SeriesS");
    }
    // The build's "Skip intro movies" (on unless turned off): launch.ps1 skips them by itself.
    if !l.graphics.runtime.skip_intro {
        command.arg("-Intro");
    }
    let env = match &server {
        Some(_) => link.env(),
        None => link.session_env(),
    };
    for (key, value) in env {
        command.env(key, value);
    }
    if let Some(cache) = &cache {
        command.env(CHANNEL_CACHE_VAR, cache);
    }
    if let Some(server) = &server {
        command.env("ROMEVI_GAME_MODE", "free-roam");
        command.env("ROMEVI_SERVER_WORLD", &server.world);
        command.env(
            PAGES_STRICT_HANDLES,
            pages_strict_handles_value(l.pages_strict_handles),
        );
    }
    hide_window(&mut command);
    job.lock().unwrap().state.log.push(match &server {
        Some(server) => format!("Joining {} ({}).", server.name, server.address),
        None => "Starting single player: the plain game, without the framework or a server.".into(),
    });
    stage(job, ctx, msg_str!("Playing"));
    job.lock().unwrap().process.stoppable = true;
    job.lock().unwrap().state.last_log.clear();
    // launch.ps1 sends the game's output to logs\play.log, not to the launcher: the file is
    // followed while the game runs, so its frame-rate readings and telemetry reach the session.
    // The last start's file goes first, so none of its lines count again.
    let play_log = package.join("logs").join("play.log");
    let _ = std::fs::remove_file(&play_log);
    let follower = PlayLogFollower::start(job, ctx, play_log);
    let result = run_with(job, ctx, &mut command, |pid| {
        record_play_spawn(job, p, pid);
        // Discord: the server rather than the build (the lease's answers keep it current); in
        // single player, the build, as record_play_spawn put it.
        if let Some(server) = &server {
            let since = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            crate::discord::on_server(
                server.portal_id(),
                &server.name,
                server.players,
                server.max_players,
                since,
            );
        }
        if let Err(error) = build_activity::BuildActivity::record_run(&target_dir(&p.repo)) {
            job.lock()
                .unwrap()
                .state
                .log
                .push(format!("Could not record the launch: {error}"));
        }
    });
    follower.finish();
    {
        let mut j = job.lock().unwrap();
        j.process.stoppable = false;
        j.process.pid = None;
        if link.lease_lost() {
            j.state
                .log
                .push("The server stopped answering the launcher, or ended this session.".into());
        }
    }
    // The game closes itself when it is not on the server, and says why first: that is what
    // the player sees, not its exit code.
    let offline = link.offline_reason();
    drop(link);
    match offline {
        Some(reason) => Err(msg!("Disconnected from the server: {reason}")),
        None => result,
    }
}

/// Follows a file a program writes its output to (a channel build's `logs\play.log`) while it
/// runs: each new line goes to the job's log (for Fix and the problem report) and, during a
/// Play, to its session (frame-rate readings, play_stats.rs) and telemetry, as a line of the
/// program's own output does (`run_with_output`).
pub(crate) struct PlayLogFollower {
    done: Arc<std::sync::atomic::AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

impl PlayLogFollower {
    /// How often the file is looked at.
    const EVERY: std::time::Duration = std::time::Duration::from_millis(500);

    fn start(job: &Arc<Mutex<Job>>, ctx: &Ctx, path: PathBuf) -> Self {
        use std::sync::atomic::{AtomicBool, Ordering};
        let done = Arc::new(AtomicBool::new(false));
        let thread = {
            let (job, ctx, done) = (job.clone(), ctx.clone(), done.clone());
            std::thread::spawn(move || {
                let mut tail = LogTail::default();
                loop {
                    // Once the program ended, one more read for its last lines.
                    let last = done.load(Ordering::Relaxed);
                    let lines = tail.read(&path, last);
                    if !lines.is_empty() {
                        let mut guard = job.lock().unwrap();
                        let j = &mut *guard;
                        for line in lines {
                            if let Some(session) = &j.play.session {
                                session.observe(&line);
                                if let Some(telemetry) = j.play.telemetry.as_mut() {
                                    telemetry.observe(&line);
                                }
                            }
                            j.state.log.push(line);
                        }
                        if j.state.log.len() > 4000 {
                            let extra = j.state.log.len() - 3000;
                            j.state.log.drain(..extra);
                            j.state.omitted_log_lines += extra;
                        }
                        drop(guard);
                        ctx.request_repaint();
                    }
                    if last {
                        break;
                    }
                    std::thread::sleep(Self::EVERY);
                }
            })
        };
        Self { done, thread }
    }

    /// The program ended: the file's last lines are read, then the following stops.
    fn finish(self) {
        self.done.store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = self.thread.join();
    }
}

/// The lines added to a file since it was last read. A file written anew (shorter than what was
/// read of it) is read from its start.
#[derive(Default)]
pub(crate) struct LogTail {
    at: u64,
    /// The start of a line not ended yet.
    partial: Vec<u8>,
}

impl LogTail {
    /// The most read at once, so a huge file does not hold the job's lock long.
    const MOST: u64 = 8 << 20;

    /// The whole lines added to `path` since the last read, without their line endings; with
    /// `last`, also a final line without one.
    fn read(&mut self, path: &Path, last: bool) -> Vec<String> {
        use std::io::{Read, Seek, SeekFrom};
        let mut lines = Vec::new();
        if let Ok(mut file) = std::fs::File::open(path) {
            let len = file.metadata().map_or(0, |m| m.len());
            if len < self.at {
                self.at = 0;
                self.partial.clear();
            }
            if len > self.at && file.seek(SeekFrom::Start(self.at)).is_ok() {
                let mut buf = Vec::new();
                let read = (&mut file)
                    .take((len - self.at).min(Self::MOST))
                    .read_to_end(&mut buf)
                    .unwrap_or(0);
                self.at += read as u64;
                self.partial.extend_from_slice(&buf[..read]);
            }
            while let Some(end) = self.partial.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = self.partial.drain(..=end).collect();
                let text = String::from_utf8_lossy(&line);
                lines.push(text.trim_end_matches(['\r', '\n']).to_owned());
            }
        }
        if last && !self.partial.is_empty() {
            let text = String::from_utf8_lossy(&self.partial).into_owned();
            self.partial.clear();
            lines.push(text.trim_end_matches('\r').to_owned());
        }
        lines
    }
}

#[cfg(test)]
#[test]
pub(crate) fn a_followed_log_gives_each_line_once_and_starts_over_when_written_anew() {
    let dir = std::env::temp_dir().join(format!("vil-log-tail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("play.log");
    let mut tail = LogTail::default();
    // No file yet: launch.ps1 has not made it.
    assert!(tail.read(&path, false).is_empty());
    std::fs::write(&path, "game: x\r\n25.0 fps, 40.1 ms/frame\npart").unwrap();
    assert_eq!(
        tail.read(&path, false),
        ["game: x", "25.0 fps, 40.1 ms/frame"]
    );
    // The line is finished later; nothing is read twice.
    let mut more = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap();
    std::io::Write::write_all(&mut more, b"ial line\n").unwrap();
    drop(more);
    assert_eq!(tail.read(&path, false), ["partial line"]);
    assert!(tail.read(&path, false).is_empty());
    // A new start writes the file anew; the last read takes a line without its ending.
    std::fs::write(&path, "new\nlast").unwrap();
    assert_eq!(tail.read(&path, false), ["new"]);
    assert_eq!(tail.read(&path, true), ["last"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(test)]
#[test]
pub(crate) fn a_channel_builds_game_settings_are_in_its_package() {
    // A channel build as installed: target\<slug>\from-release\app, the game's settings
    // in preferences\ (launch.ps1's ROMEVI_PREFERENCES_DIR), written by VODKA.
    let root = std::env::temp_dir().join(format!("vil-channel-pkg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let app = root.join(release::FOLDER).join("app");
    std::fs::create_dir_all(app.join("bin")).unwrap();
    let exe = app.join("bin").join("larp-multiplayer.exe");
    std::fs::write(&exe, b"MZ").unwrap();
    // Without launch.ps1 it is no channel package.
    assert_eq!(package_of(&exe), None);
    std::fs::write(app.join("bin").join("launch.ps1"), "").unwrap();
    let package = package_of(&exe).unwrap();
    assert_eq!(package, app);
    let file = crate::larp_settings::package_file(&package);
    assert_eq!(
        file,
        app.join("preferences")
            .join("7952987A")
            .join("settings.ini")
    );
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(
        &file,
        "[picture]\r\n\r\n; Frame generation. Pictures generated between the title's frames.\r\n\
; Values: default, off, 2x, 3x, 4x. Takes effect at once.\r\nframe_generation = 2x\r\n",
    )
    .unwrap();
    let view =
        crate::larp_settings::view(std::fs::read_to_string(&file).ok().as_deref(), false, false);
    assert!(view.exists && view.documented);
    assert_eq!(view.options.len(), 1);
    assert_eq!(view.options[0].value, "2x");
    // The data folder the launcher gives other larp builds is not where this one writes.
    assert!(!project_state("romevi://dev").starts_with(&app));
    std::fs::remove_dir_all(&root).unwrap();
}

pub(crate) fn play(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
    choice: &saves::LaunchSave,
) -> Result<(), String> {
    job.lock().unwrap().play.telemetry =
        Some(crate::telemetry::Observer::new(crate::telemetry::Context {
            slug: slug(&p.repo),
            gpu: l.gpu_vendor,
            switches: l.extra.clone(),
            agility: None,
        }));
    if p.is_channel() {
        return play_channel(job, ctx, p, l);
    }
    place_build_outputs(job, p);
    let (fork, standalone_cli) = standalone_start(p, l);
    let fork_run = standalone_cli == Some(start_fixes::RunCli::Victory);
    if fork_run {
        job.lock().unwrap().state.log.push(
            "This build has VIctory's run command: starting it with run and the game.".into(),
        );
    }
    if p.runs_standalone() && !fork && !fork_run {
        let raw = standalone_program(p)?;
        // A `.app` runs its own program; anything else is checked first.
        let (exe, dir) = crate::platform::program_for(&runnable(raw)?);
        prefer_main_gpu(job, p, l, &exe);
        let mut command = Command::new(&exe);
        if let Some(dir) = dir {
            command.current_dir(dir);
        }
        command.args(&l.program_args);
        if let Some(start_fixes::RunCli::GameDir { console, repo }) = standalone_cli {
            let root = repo_dir(&p.repo);
            let source = root
                .is_dir()
                .then(|| cargo_workspace(&root).unwrap_or(root));
            command.args(start_fixes::game_dir_args(
                console,
                repo,
                &l.game_dir,
                l.series_s,
                source.as_deref(),
            ));
            // Such a wrapper builds and starts VIctory itself: it gets the tools' PATH, and the
            // launcher's saves and cache folders.
            let tools = tools::cargo();
            for (key, value) in tools.get_envs() {
                if let Some(value) = value {
                    command.env(key, value);
                }
            }
            let data = project_data(&p.repo);
            let _ = std::fs::create_dir_all(&data);
            command
                .env("VICTORY_DATA_DIR", data)
                .env("VICTORY_CACHE_DIR", run_cache(&p.repo, &l.game_dir));
            job.lock().unwrap().state.log.push(
                "This build starts the game with run --game-dir: giving it the game folder.".into(),
            );
        }
        stage(job, ctx, msg_str!("Checking known problems"));
        run_fixes(job, ctx, p, l, false)?;
        prepare_pad_bridge(job, &exe);
        stage(job, ctx, msg_str!("Playing"));
        job.lock().unwrap().process.stoppable = true;
        job.lock().unwrap().state.last_log.clear();
        let _ = std::fs::remove_file(project_state(&p.repo).join("last-run.txt"));
        let (bar, started) = (l.ingame_bar, crate::ingame_bar::now_ms());
        let quit = l.quit_hotkey;
        let result = run_with(job, ctx, &mut command, |pid| {
            record_play_spawn(job, p, pid);
            follow_with_bar(job, p, bar, pid, started);
            follow_quit_hotkey(job, quit, pid);
            if let Err(error) = build_activity::BuildActivity::record_run(&target_dir(&p.repo)) {
                job.lock()
                    .unwrap()
                    .state
                    .log
                    .push(format!("Could not record the launch: {error}"));
            }
        });
        let stopped = {
            let mut j = job.lock().unwrap();
            j.process.stoppable = false;
            j.process.pid = None;
            j.process.stopped
        };
        // A program that runs on its own (an archive's LocalBuild.exe, #449) is read for known
        // problems too: its exit code may be the only sign, as for a lost graphics device.
        if let (Err(error), false) = (&result, stopped) {
            report_known_problems(job, p, l, error);
        }
        return result;
    }
    let (exe, _) = crate::platform::program_for(&runnable(project_exe(p)?)?);
    prefer_main_gpu(job, p, l, &exe);
    // A runtime with its own launch profile (larp): started as its own launch script does.
    let profile = crate::launch_profile::for_program(&exe);
    let version = installed_version(&p.repo);
    if profile.is_some() {
        follow_reshade(job, p);
    }
    if let Some(profile) = profile {
        if version.as_deref().is_some_and(|v| profile.is_broken(v)) {
            return Err(msg!(
                "This version of the build is known to be broken, so Play is stopped. Press Update to install a fixed one."
            ));
        }
        // Without its compiled replacement shaders the runtime stops at once with its own
        // "no replacement shaders" error (#375): say what is missing instead.
        // The author's package's, when the build made none (launch_profile.rs, OFFER_PREBUILT).
        if profile.replacements.is_some() {
            if let Err(error) = ensure_replacements(job, ctx, p, profile, &exe) {
                let others = replacement_places(&p.repo, profile);
                let looked: Vec<String> = others.iter().map(|d| d.display().to_string()).collect();
                job.lock().unwrap().state.log.push(format!(
                    "{}. Looked beside {}, two folders up, and at {}.",
                    error.reason(),
                    exe.display(),
                    looked.join(", ")
                ));
                return Err(error.explain());
            }
        }
    }
    // Quick known problems are repaired and checked before the game starts; one that cannot
    // be repaired stops the launch here, rather than starting a game that will fail. Heavy ones
    // (a tool install, a rebuild) are left to Fix and verify.
    stage(job, ctx, msg_str!("Checking known problems"));
    run_fixes(job, ctx, p, l, false)?;
    // A damaged or missing game program stops Play now, before minutes of shader work it would waste.
    if let Some(problem) = game_program_problem(&l.game_dir) {
        return Err(problem);
    }
    // larp's documented stops from an incomplete game copy, checked before its long first run.
    if profile.is_some_and(|profile| profile.id == "larp") {
        let (stop, notes) = larp_game_folder_problem(&l.game_dir);
        job.lock().unwrap().state.log.extend(notes);
        if let Some(stop) = stop {
            return Err(stop);
        }
    }
    let cache = run_cache(&p.repo, &l.game_dir);
    if cache != project_cache(&p.repo) {
        job.lock().unwrap().state.log.push(format!(
            "The launcher's folder is inside the game folder, where builds refuse a cache: this run's cache is {}. Choose an install folder outside the game folder (Settings) to keep everything in one place.",
            cache.display()
        ));
    }
    // After the fixes, which may have put the Agility SDK beside the program.
    let agility = diagnose::agility_in_use(&exe, &repo_dir(&p.repo));
    if let Some(telemetry) = job.lock().unwrap().play.telemetry.as_mut() {
        telemetry.agility(agility);
        // Measured from here: 0 when nothing needed preparing.
        telemetry.add_shader_prep(0.0);
    }
    // A profile's runtime makes its pipelines itself, on its first run.
    if l.warm_first && profile.is_none() {
        if let Err(e) = warm(job, ctx, p, l) {
            if job.lock().unwrap().process.stopped {
                return Err("stopped".into());
            }
            job.lock().unwrap().state.log.push(warm_up_failed_line(&e));
        }
    }
    prepare_ahead(job, ctx, p, l, &exe)?;
    prepare_pad_bridge(job, &exe);
    stage(job, ctx, msg_str!("Playing"));
    // The build's folder: its repo for a build made here, else the program's own folder.
    let root = repo_dir(&p.repo);
    let root = if root.is_dir() {
        cargo_workspace(&root).unwrap_or(root)
    } else {
        exe.parent().map_or(root, Path::to_path_buf)
    };
    // A build whose own `play` applies the F1 menu's saved choices is started through it: through
    // `run`, those choices would never apply, and its "save and restart" could not restart.
    let native = match victory_help(&exe, "play")
        .filter(|help| profile.is_none() && has_native_play(help))
    {
        None => None,
        Some(help) => match native_nvidia_args(l, &help) {
            Ok((args, notes)) => {
                job.lock().unwrap().state.log.extend(notes);
                Some(native_nvidia_command(&exe, &root, p, l, &args))
            }
            Err(reason) => {
                job.lock().unwrap().state.log.push(format!(
                    "Not starting through this build's own play, so the F1 menu's saved choices do not apply this time: {reason}. Remove it from Launch options to use them."
                ));
                None
            }
        },
    };
    // A build started through its own `play` applies the F1 menu's choices itself and restarts
    // itself for those that need it; it also drops every switch given as an environment
    // variable (play.rs's KEPT). The launcher's F1 watcher, which closes the game whenever the
    // menu's file changes, would close it at every F1 change, even one applied at once.
    let native_start = native.is_some();
    let project_data = project_data(&p.repo);
    let data = saves::prepare(&project_data, choice)
        .map_err(|error| format!("Could not prepare saves: {error}"))?;
    // The game's crash log (`<data>\<title id>\crashes.log`) names where it stopped, which its
    // output may not (larp writes it there only): what it gains is read for a failed run.
    let crash_sizes = crate::harness::crash_sizes(&data);
    let mut c = if let Some(profile) = profile {
        profile_command(
            job,
            profile,
            l,
            &exe,
            &replacement_places(&p.repo, profile),
            &cache,
            &data,
            version.as_deref(),
        )
    } else if let Some(command) = native {
        job.lock()
            .unwrap()
            .state
            .log
            .push("Using native NVIDIA Play for saved F1 settings.".into());
        command
    } else {
        let mut command = Command::new(&exe);
        command
            .arg("run")
            .arg(l.game_dir.join(EXE_NAME))
            .arg("--execute");
        let explicit_console = l
            .args
            .iter()
            .take_while(|arg| arg.as_str() != "--")
            .any(|arg| arg == "--console" || arg.starts_with("--console="));
        // A fork's own launch .bat runs it as Series S; the player's output choice still wins.
        let fork_series_s = fork && l.output == OutputResolution::Default;
        let series_s = l.series_s || fork_series_s;
        if !explicit_console && (series_s || l.output != OutputResolution::Default) {
            command.args(["--console", if series_s { "series-s" } else { "series-x" }]);
        }
        // The player's own: more `run` flags, and after `--` the game's.
        command.args(&l.args);
        victory_env(&mut command, p, l);
        command
    };
    if data != project_data && profile.is_none() {
        c.env("VICTORY_DATA_DIR", &data);
    }
    prepare_linux_runner(job, p, l, &exe, &root, &mut c)?;
    let fullscreen = l.fullscreen;
    let game_dir = l.game_dir.clone();
    let (bar, started) = (l.ingame_bar, crate::ingame_bar::now_ms());
    let quit = l.quit_hotkey;
    job.lock().unwrap().process.stoppable = true;
    job.lock().unwrap().state.last_log.clear();
    let _ = std::fs::remove_file(project_state(&p.repo).join("last-run.txt"));
    let spawned = |pid| {
        record_play_spawn(job, p, pid);
        if p.local_exe.is_none() {
            if let Err(error) = build_activity::BuildActivity::record_run(&target_dir(&p.repo)) {
                job.lock()
                    .unwrap()
                    .state
                    .log
                    .push(format!("Could not record the launch: {error}"));
            }
        }
        if fullscreen {
            fullscreen::keep_borderless(pid);
        }
        follow_with_bar(job, p, bar, pid, started);
        follow_quit_hotkey(job, quit, pid);
        // The game's own splash covers the start until its window is up.
        let job = job.clone();
        crate::splash::cover_start(&game_dir, pid, fullscreen, move || {
            job.lock().unwrap().process.pid == Some(pid)
        });
    };
    let result = if let Some(preset) = l.vicemods_preset.as_deref() {
        play_through_vice_mods(job, p, &exe, &c, preset, spawned)
    } else if profile.is_some() {
        // Not the F1 watcher: a profile's runtime has its own menu.
        run_with(job, ctx, &mut c, spawned)
    } else if native_start {
        let result = run_with(job, ctx, &mut c, spawned);
        // The build applied the F1 menu's choices itself: the session record reads them back,
        // from the file its `play` reads (`victory-settings.txt`), else Neptune's menu file.
        let menu = victory_menu_file()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .or_else(f1_menu_text);
        job.lock().unwrap().play.native_menu = Some(menu.unwrap_or_default());
        result
    } else {
        run_until_f1_restart(job, ctx, &mut c, l, spawned)
    };
    // The player's Stop is not a crash: nothing is reported for it.
    let stopped = {
        let mut j = job.lock().unwrap();
        j.process.stoppable = false;
        j.process.pid = None;
        j.process.stopped
    };
    if let (Err(error), false) = (&result, stopped) {
        let crashes = crate::harness::crash_growth(&data, &crash_sizes);
        if !crashes.is_empty() {
            let mut j = job.lock().unwrap();
            j.state.log.push("The game's crash log gained:".to_owned());
            j.state.log.extend(crashes);
        }
        report_known_problems(job, p, l, error);
    }
    result
}

/// Play with a Vice Mods VI preset: the launcher profile beside the program (the save and cache
/// folders and the player's larp options from `c`, the command a clean Play would run), then
/// `vicemods://play` with the build and the preset. The app switches to the preset, puts its
/// mods in place and starts the build through its loader. The launcher then finds the game by
/// its program and follows it as its own: the in-game bar, the quit keys, Stop, the update lock.
pub(crate) fn play_through_vice_mods(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    exe: &Path,
    c: &Command,
    preset: &str,
    spawned: impl FnOnce(u32),
) -> Result<(), String> {
    use crate::vicemods_bridge as bridge;
    let say = |line: String| job.lock().unwrap().state.log.push(line);
    if let Some(profile) = bridge::profile_from(c) {
        match bridge::write_profile(exe, &profile) {
            Ok(bridge::Written::At(path)) => {
                // Kept beside the build's state too, to put back after an update.
                let _ = std::fs::create_dir_all(project_state(&p.repo));
                let _ = std::fs::copy(&path, project_state(&p.repo).join(bridge::PROFILE_FILE));
                say(format!("Wrote the launcher profile {}.", path.display()));
            }
            Ok(bridge::Written::Refused(why)) => {
                // vm6's loader refuses a profile whose folders go through a reparse point.
                let _ = std::fs::remove_file(project_state(&p.repo).join(bridge::PROFILE_FILE));
                say(format!(
                    "No launcher profile: the launcher's save or cache folder is {}, which vm6's loader does not accept. Modded play keeps its own saves.",
                    match why {
                        bridge::OwnSaves::OneDrive => "in OneDrive",
                        bridge::OwnSaves::Link => "behind a junction or link",
                    }
                ));
            }
            Err(error) => say(format!("Could not write the launcher profile: {error}")),
        }
    }
    let link = bridge::play_link(&vicemods_build_id(&p.repo), Some(preset))?;
    say(format!(
        "Asking Vice Mods VI to start the build with preset {preset}: {link}"
    ));
    bridge::send(&link).map_err(|error| msg!("Could not reach Vice Mods VI: {error}"))?;
    // The app may ask the player first (the first time, or to sign in): up to five minutes.
    let started = Instant::now();
    let pid = loop {
        if job.lock().unwrap().process.stopped {
            return Err("stopped".into());
        }
        if let Some(pid) = crate::platform::pid_of_program(exe) {
            break pid;
        }
        // A build the app has not taken from the launcher's list (by its id) opens its Game
        // installs instead of the game: that is "not set up there yet", said at once.
        let waited = started.elapsed();
        if waited > std::time::Duration::from_secs(8) && waited.as_millis() % 4000 < 500 {
            let id = vicemods_build_id(&p.repo);
            let known = crate::vicemods_status::read().is_none_or(|s| s.linked(&id).is_some());
            if !known {
                return Err(msg!(
                    "Vice Mods VI hasn't set up {build} yet. Set it up there, then press Play again.",
                    build = p.name.clone()
                ));
            }
        }
        if started.elapsed() > std::time::Duration::from_secs(300) {
            return Err(msg!(
                "Vice Mods VI did not start the game. Open Vice Mods VI to see why, then press Play again."
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    };
    say(format!("Vice Mods VI started the game (process {pid})."));
    spawned(pid);
    while crate::platform::process_alive(pid) && !job.lock().unwrap().process.stopped {
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Ok(())
}

/// Copies the saves Vice Mods VI's larp loader keeps in the build's own folder
/// (`<program folder>\data`, until the loader takes the launcher profile) into the build's save
/// backups, where Restore offers them. Nothing for other builds or a folder with no save.
pub(crate) fn keep_modded_saves(job: &Arc<Mutex<Job>>, p: &Project) {
    let Ok(exe) = project_exe(p) else {
        return;
    };
    if p.local_exe.is_some() || crate::vicemods_bridge::runtime_of(&p.repo, &exe) != "cnf-larp" {
        return;
    }
    let Some(data) = exe.parent().map(|dir| dir.join("data")) else {
        return;
    };
    let root = save_import::backup_root(&p.repo);
    let line = match saves::backup_from(&root, &data, "modded", None) {
        Ok(Some(id)) => format!(
            "Copied the modded saves in {} to the save backups ({id}).",
            data.display()
        ),
        Ok(None) => return,
        Err(error) => format!(
            "Could not copy the modded saves in {}: {error}",
            data.display()
        ),
    };
    job.lock().unwrap().state.log.push(line);
}

/// Puts the build's launcher profile back beside its program after an install or update
/// replaced the folder (the copy kept at the last modded Play). Nothing when there is none.
pub(crate) fn restore_launcher_profile(p: &Project) {
    let kept = project_state(&p.repo).join(crate::vicemods_bridge::PROFILE_FILE);
    if let (true, Ok(exe)) = (kept.is_file(), project_exe(p)) {
        if let Some(dir) = crate::vicemods_bridge::profile_root(&exe) {
            let _ = std::fs::copy(&kept, dir.join(crate::vicemods_bridge::PROFILE_FILE));
        }
    }
}

/// Plays a Windows build on Linux through Proton or Wine (#401): the project's Wine settings
/// (its env preset for this card, else the launcher's defaults; env_preset.rs) under what the
/// launcher and the player already set, the discrete card on a laptop with two, and
/// Microsoft's d3dcompiler_47.dll beside the program when the settings load only that copy.
/// Nothing for any other program or system.
pub(crate) fn prepare_linux_runner(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
    exe: &Path,
    root: &Path,
    c: &mut Command,
) -> Result<(), String> {
    let Some(runner) = crate::runner::for_program(exe).filter(|runner| runner.is_linux()) else {
        return Ok(());
    };
    let repo = repo_dir(&p.repo);
    let roots: Vec<&Path> = if repo == root {
        vec![root]
    } else {
        vec![root, &repo]
    };
    let (mut vars, preset) = crate::env_preset::for_build(&roots, l.vram_gb);
    let vendors: Vec<Option<&str>> = l.hardware.gpus.iter().map(|(vendor, _)| *vendor).collect();
    vars.extend(
        crate::env_preset::offload(&vendors)
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string())),
    );
    let mut lines = vec![match &preset {
        Some(preset) => format!("Wine settings from the project's {}.", preset.display()),
        None => "The project has no Linux env preset: using the launcher's Wine defaults.".into(),
    }];
    crate::env_preset::fill(c, &vars, |key| std::env::var_os(key).is_some());
    // The overrides the launcher set (the preset's or its defaults), else the player's own.
    let ours = c
        .get_envs()
        .find(|(key, _)| *key == "WINEDLLOVERRIDES")
        .and_then(|(_, value)| value)
        .map(|value| value.to_string_lossy().into_owned());
    let overrides = ours
        .clone()
        .or_else(|| std::env::var("WINEDLLOVERRIDES").ok())
        .unwrap_or_default();
    if crate::proton::needs_own_d3dcompiler(&overrides) {
        let others = std::env::var_os("HOME")
            .map(|home| crate::proton::other_system32s(Path::new(&home)))
            .unwrap_or_default();
        match crate::proton::place_d3dcompiler(
            exe,
            runner.prefix().as_deref(),
            &l.game_dir,
            &others,
        ) {
            Ok(Some(line)) => lines.push(line),
            Ok(None) => {}
            // No copy of Microsoft's on this PC (#407): with the launcher's own settings, play
            // with Wine's compiler rather than not at all, and say where Microsoft's goes.
            Err(folder) if ours.is_some() => {
                c.env(
                    "WINEDLLOVERRIDES",
                    crate::proton::allow_wines_d3dcompiler(&overrides),
                );
                lines.push(format!(
                    "Microsoft's d3dcompiler_47.dll was not found on this PC, so Wine's own is used. With it the world can draw black while menus show. To get Microsoft's, run `winetricks -q d3dcompiler_47` (it goes into ~/.wine, where the launcher finds it), or put your own copy in {}, then press Play again.",
                    folder.display()
                ));
            }
            Err(folder) => {
                job.lock().unwrap().state.log.extend(lines);
                let folder = folder.display();
                return Err(msg!(
                    "This build needs Microsoft's d3dcompiler_47.dll to run through Proton, and it was not found. Put your own copy of d3dcompiler_47.dll in {folder}, then press Play again."
                ));
            }
        }
    }
    // The first start through the runner: Proton makes its prefix, and the shaders are
    // translated while the game loads.
    let started = project_state(&p.repo).join("runner-started");
    if !started.exists() {
        lines.push(FIRST_RUNNER_START.to_owned());
        let _ = std::fs::create_dir_all(project_state(&p.repo))
            .and_then(|_| std::fs::write(&started, b""));
    }
    job.lock().unwrap().state.log.extend(lines);
    Ok(())
}

/// Said in the Play log the first time a Windows build starts through Proton or Wine.
pub(crate) const FIRST_RUNNER_START: &str = msg_str!("First start through Proton: the shaders are translated while the game loads, so this launch can take several minutes. Later launches reuse them.");

/// The in-game bar over the game just started (ingame_bar.rs), when the player turned it on.
/// `started`: when Play started it, kept across the F1 menu's restarts.
pub(crate) fn follow_with_bar(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    on: bool,
    pid: u32,
    started: u64,
) {
    if !on {
        return;
    }
    let built = std::fs::read_to_string(built_file(&p.repo)).ok();
    let build = crate::ingame_bar::build_label(built.as_deref());
    let job = job.clone();
    crate::ingame_bar::follow(pid, p.name.clone(), build, started, move || {
        job.lock().unwrap().process.pid == Some(pid)
    });
}

/// The quit hotkey (quit_hotkey.rs) for the game just started: pressed in its window, it
/// closes the game as Stop does. Watched until the game ends or an F1 restart starts another.
pub(crate) fn follow_quit_hotkey(
    job: &Arc<Mutex<Job>>,
    keys: crate::quit_hotkey::Setting,
    pid: u32,
) {
    crate::quit_hotkey::set_current(keys);
    let (running, log, stop) = (job.clone(), job.clone(), job.clone());
    crate::quit_hotkey::follow(
        pid,
        move || {
            let j = running.lock().unwrap();
            j.process.pid == Some(pid) && !j.process.stopped
        },
        move |line| log.lock().unwrap().state.log.push(line),
        move |combo| {
            stop.lock()
                .unwrap()
                .state
                .log
                .push(format!("Closed with the quit hotkey ({combo})."));
            crate::ingame_bar::mark_stopping();
            actions::stop_play(&stop);
        },
    );
}

/// Puts the PS4/PS5 controller bridge beside the program about to start when the player
/// turned it on (pad_bridge.rs), every Play, so a project's update cannot lose it.
pub(crate) fn prepare_pad_bridge(job: &Arc<Mutex<Job>>, exe: &Path) {
    if let Some(line) = crate::pad_bridge::prepare(exe, &workspace()) {
        job.lock().unwrap().state.log.push(line);
    }
}

/// After the game stopped badly, names the known problems in its output and keeps those
/// lines for the next start, even across a launcher restart. Nothing is restarted: a fix
/// that can be repaired runs before the next Play.
pub(crate) fn report_known_problems(job: &Arc<Mutex<Job>>, p: &Project, l: &Launch, ended: &str) {
    let mut j = job.lock().unwrap();
    let mut lines = known_problem_lines(&j);
    // How the game ended, as its exit code can be the only sign of the cause: a game that
    // lost its graphics device may exit with 0x887a0005 without printing it (#400).
    lines.push(ended.to_string());
    let data = project_state(&p.repo);
    let kept = std::fs::create_dir_all(&data)
        .and_then(|_| std::fs::write(data.join("last-run.txt"), lines.join("\n")));
    if let Err(error) = kept {
        j.state
            .log
            .push(format!("Could not keep the last output: {error}"));
    }
    let context = diagnose::LogContext {
        script_switches: l.script_switches,
        agility_in_place: project_exe(p)
            .is_ok_and(|exe| diagnose::agility_ready(&exe, &repo_dir(&p.repo))),
        commit_fix: commit_fix_reach(p, l),
        larp: project_exe(p).is_ok_and(|exe| {
            crate::launch_profile::for_program(&exe).is_some_and(|pr| pr.id == "larp")
        }),
        nvidia: l
            .hardware
            .gpus
            .iter()
            .any(|(vendor, _)| *vendor == Some("nvidia")),
    };
    for finding in diagnose::from_log_in(&lines, context) {
        j.state.log.push(found_in_output_line(&finding));
    }
}

/// The log's line for a known problem found after the game stopped. Only a quick fix is
/// "repaired automatically before the next Play": a heavy one (the driver page) is left out of
/// the fixes Play runs, so only Fix and verify does it (#448).
pub(crate) fn found_in_output_line(finding: &diagnose::Finding) -> String {
    let action = match (finding.fix, finding.heavy) {
        (Some(_), false) => " It is repaired automatically before the next Play.",
        (Some(_), true) => " Fix and verify does this; Play does not.",
        (None, _) => "",
    };
    format!(
        "Found in the game's output: {} {}{action}",
        finding.title, finding.detail
    )
}

#[test]
pub(crate) fn only_a_quick_fix_is_repaired_before_the_next_play() {
    // #448: larp's lost device; telemetry said "fixes none", and the driver page, a heavy fix
    // that Play never runs, was said to be repaired automatically.
    let lines = [
        r#"ERROR: "<private>\target\larpcity_larp\release\larp.exe" ended with exit code: 0x887a0005"#,
    ];
    let context = diagnose::LogContext {
        commit_fix: diagnose::CommitFix::SeriesS,
        larp: true,
        ..diagnose::LogContext::default()
    };
    let said: Vec<String> = diagnose::from_log_in(&lines, context)
        .iter()
        .map(found_in_output_line)
        .collect();
    let driver = said
        .iter()
        .find(|line| line.contains("driver may be behind"))
        .expect("the driver page");
    assert!(!driver.contains("repaired automatically"), "{driver}");
    assert!(driver.contains("Fix and verify"), "{driver}");
    let device = said
        .iter()
        .find(|line| line.contains("stopped responding"))
        .expect("the device");
    assert!(device.contains("repaired automatically"), "{device}");
    assert!(!device.contains("lowers the render scale"), "{device}");
    // A program started bare: nothing reaches it, so nothing is repaired.
    let bare = diagnose::LogContext {
        commit_fix: diagnose::CommitFix::Nothing,
        ..diagnose::LogContext::default()
    };
    let device = diagnose::from_log_in(&lines, bare)
        .iter()
        .map(found_in_output_line)
        .find(|line| line.contains("stopped responding"))
        .unwrap();
    assert!(!device.contains("repaired automatically"), "{device}");
}

/// The output read for known problems after the game stopped: the lines that named one
/// earlier in the session (telemetry keeps them), then the last 400. A cause that scrolled
/// out of the last lines still decides the advice and the fix, as it does the session's
/// telemetry (#328: Windows' commit ran short long before the end, and only the card's
/// memory fix was offered).
pub(crate) fn known_problem_lines(j: &Job) -> Vec<String> {
    let tail: Vec<String> = j.state.log.iter().rev().take(400).rev().cloned().collect();
    let mut lines: Vec<String> = j
        .play
        .telemetry
        .as_ref()
        .map(|telemetry| {
            telemetry
                .kept()
                .iter()
                .filter(|line| !tail.contains(line))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    lines.extend(tail);
    lines
}

#[cfg(test)]
#[test]
pub(crate) fn the_whole_sessions_known_problems_decide_the_advice() {
    // #328: Windows' commit ran short early; the end shows only a refusal and the lost device.
    let early = "WARN victory_gpu::memguard: allocation found 112 MB left to commit (RAM and page file) size=268435456".to_string();
    let mut job = Job {
        play: crate::play::PlaySession {
            telemetry: Some(crate::telemetry::Observer::new(
                crate::telemetry::Context::default(),
            )),
            ..Default::default()
        },
        ..Default::default()
    };
    let mut log = vec![early.clone()];
    log.extend((0..500).map(|n| format!("INFO title: streaming {n}")));
    log.push(r#"WARN victory_gpu::pipeline::refused: host pipeline failed (logged once per key) key="37e19ccb4f889f63" stage="compute" hr=0x8007000e lacks="" reason="compute 0x8007000e""#.into());
    log.push("ERROR victory_gpu::device: DXGI_ERROR_DEVICE_REMOVED 0x887A0005".into());
    for line in &log {
        job.play.telemetry.as_mut().unwrap().observe(line);
    }
    job.state.log = log;
    let lines = known_problem_lines(&job);
    assert_eq!(lines.len(), 401, "the kept early line, then the last 400");
    assert_eq!(lines[0], early);
    let found = diagnose::from_log(&lines);
    assert!(found
        .iter()
        .any(|f| f.fix == Some(diagnose::FIX_COMMIT_MEMORY)));
    assert!(!found
        .iter()
        .any(|f| f.fix == Some(diagnose::FIX_GRAPHICS_MEMORY)));
    // The last lines alone offered the card's memory fix.
    assert!(diagnose::from_log(&lines[1..])
        .iter()
        .any(|f| f.fix == Some(diagnose::FIX_GRAPHICS_MEMORY)));
}

/// Runs `c`, its output lines into the job's log.
pub(crate) fn run(job: &Arc<Mutex<Job>>, ctx: &Ctx, c: &mut Command) -> Result<(), String> {
    run_with(job, ctx, c, |_| {})
}

/// [`run`], and the lines it added to the job's log (for reading why it failed).
pub(crate) fn run_logged(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    c: &mut Command,
) -> (Result<(), String>, Vec<String>) {
    let total = |j: &Job| j.state.omitted_log_lines + j.state.log.len();
    let before = total(&job.lock().unwrap());
    let result = run(job, ctx, c);
    let j = job.lock().unwrap();
    let added = total(&j).saturating_sub(before).min(j.state.log.len());
    let lines = j.state.log[j.state.log.len() - added..].to_vec();
    (result, lines)
}

/// [`run`], telling `spawned` the process id once it started.
pub(crate) fn run_with(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    c: &mut Command,
    spawned: impl FnOnce(u32),
) -> Result<(), String> {
    run_with_output(job, ctx, c, spawned, Some)
}

/// The preset's name as a session record (and so a shared payload) keeps it: a preset from the
/// repo's own scripts by its name; one the player named is "custom", so nothing they typed can
/// reach a public issue.
pub(crate) fn recorded_preset(presets: &[LaunchPreset], name: &str) -> String {
    let from_repo = presets
        .iter()
        .any(|saved| saved.name == name && saved.repo_script.is_some());
    if from_repo {
        name.to_owned()
    } else {
        "custom".to_owned()
    }
}

pub(crate) fn memory_saver_name(memory: MemorySaver) -> &'static str {
    match memory {
        MemorySaver::Normal => "normal",
        MemorySaver::Light => "light",
        MemorySaver::VeryLight => "very-light",
    }
}

/// The PC part of a session record, from what the launcher detected.
pub(crate) fn record_pc(
    system: Option<&crate::system::SystemInfo>,
) -> crate::session_record::SessionRecord {
    use crate::system::Vendor;
    let gpu = system.and_then(|s| crate::system::main_gpu(&s.gpus));
    crate::session_record::SessionRecord {
        os: std::env::consts::OS.to_owned(),
        osb: system.and_then(|s| s.os_version.clone()),
        gpu: gpu.map(|g| g.name.clone()),
        gvend: crate::bench::vendor_word(gpu.map_or(Vendor::Other, |g| g.vendor)).to_owned(),
        drv: system.zip(gpu).and_then(|(s, g)| s.driver_of(&g.name)),
        vram: gpu.and_then(|g| g.vram_gb).map(|gb| gb.round() as u32),
        ram: system.and_then(|s| s.ram_gb).map(|gb| gb.round() as u32),
        cpu: system.and_then(|s| s.cpu.clone()),
        ..Default::default()
    }
}

/// Ends the Play's session, if the game started: its record is kept with the project's last
/// ones, and returned.
pub(crate) fn finish_session(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
    system: Option<&crate::system::SystemInfo>,
    preset: Option<&str>,
) -> Option<crate::session_record::SessionRecord> {
    let mut j = job.lock().unwrap();
    let session = j.play.session.take()?;
    let mut cfg = crate::session_record::launch_cfg(&crate::session_record::LaunchFacts {
        envs: &j.play.launch_env,
        args: &j.play.launch_args,
        native_menu: j.play.native_menu.as_deref(),
        metalfx: l.metalfx.is_some(),
        preset,
        memory_saver: Some(memory_saver_name(l.graphics.memory)),
    });
    // A channel build is set up in its own settings file, not by switches.
    if p.is_channel() {
        let settings = channel_package(&p.repo).and_then(|package| {
            std::fs::read_to_string(crate::larp_settings::package_file(&package)).ok()
        });
        channel_cfg(&mut cfg, settings.as_deref(), l.series_s);
    }
    let run = j
        .process
        .through_runner
        .then(crate::runner::current)
        .flatten()
        .map(|runner| runner.kind_word().to_owned());
    let (tel, diag) = j
        .play
        .telemetry
        .take()
        .map(|telemetry| telemetry.finish())
        .unzip();
    let finish = crate::play_stats::Finish {
        stopped_by_player: j.process.stopped,
        through_runner: j.process.through_runner,
        record: crate::session_record::SessionRecord {
            b: build_identity(p),
            bv: build_version(p),
            run,
            cfg,
            tel,
            diag,
            ..record_pc(system)
        },
    };
    drop(j);
    let record = session.finish(finish);
    if let (Some(tel), Some(diag)) = (&record.tel, &record.diag) {
        job.lock()
            .unwrap()
            .state
            .log
            .push(crate::telemetry::Observer::summary(tel, diag));
    }
    Some(record)
}

/// A channel build's launch configuration, from its settings file (larp_settings.rs) and the
/// console it started as: frame generation, and the upscaler with its mode where the file names
/// them (`default` is the runtime's choice, which is not known here).
pub(crate) fn channel_cfg(
    cfg: &mut crate::session_record::LaunchCfg,
    settings: Option<&str>,
    series_s: bool,
) {
    cfg.ss = Some(series_s);
    let Some(text) = settings else {
        return;
    };
    let value = |key| crate::larp_settings::current(text, key).to_ascii_lowercase();
    cfg.fg = match value("frame_generation").as_str() {
        "off" | "default" => Some(false),
        fg if fg.ends_with('x') => Some(true),
        _ => None,
    };
    let mode = match value("upscaler_mode").as_str() {
        "native" => Some("native"),
        "ultra quality" => Some("uq"),
        "quality" => Some("q"),
        "balanced" => Some("b"),
        "performance" => Some("p"),
        "ultra performance" => Some("up"),
        _ => None,
    };
    cfg.up = match (value("upscaler").as_str(), mode) {
        ("off", _) => Some("off".into()),
        ("dlss", Some("native")) => Some("dlaa".into()),
        (up @ ("dlss" | "fsr" | "xess"), Some(mode)) => Some(format!("{up}-{mode}")),
        _ => None,
    };
}

#[cfg(test)]
#[test]
pub(crate) fn a_channel_session_names_its_frame_generation_and_upscaler() {
    let mut cfg = crate::session_record::LaunchCfg::default();
    channel_cfg(&mut cfg, None, true);
    assert_eq!(
        (cfg.ss, cfg.fg, cfg.up.as_deref()),
        (Some(true), None, None)
    );
    let file = "[picture]\nupscaler = dlss\nupscaler_mode = balanced\nframe_generation = 2x\n";
    channel_cfg(&mut cfg, Some(file), false);
    assert_eq!(
        (cfg.ss, cfg.fg, cfg.up.as_deref()),
        (Some(false), Some(true), Some("dlss-b"))
    );
    // Left at default, the upscaler is the runtime's choice: not known.
    channel_cfg(
        &mut cfg,
        Some("[picture]\nframe_generation = default\n"),
        true,
    );
    assert_eq!((cfg.fg, cfg.up.as_deref()), (Some(false), None));
}

/// A finished session: kept on this PC with every other (bench.rs `keep`), and for a channel
/// build, sent to the portal's benchmark when the player shares sessions and is signed in. The
/// sending runs apart, so the job ends at once.
pub(crate) fn keep_and_share(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    record: crate::session_record::SessionRecord,
    sharing: bool,
    private: &[String],
) {
    let key = project_key(&p.repo);
    let channel = crate::romevi::channels::of(&p.repo);
    let (job, private) = (job.clone(), private.to_vec());
    std::thread::spawn(move || {
        let outcome = match channel {
            None => crate::bench::Shared::NotChannel,
            Some(_) if !sharing => crate::bench::Shared::Off,
            Some(channel) => crate::bench::share_record(&record, channel, &private),
        };
        if let Some(line) = outcome.log_line() {
            job.lock().unwrap().state.log.push(line);
        }
        let kept = crate::bench::Kept {
            key,
            record,
            shared: outcome,
        };
        if let Err(error) = crate::bench::keep(&workspace().join("bench"), &kept) {
            job.lock()
                .unwrap()
                .state
                .log
                .push(format!("Could not keep the session's numbers: {error}"));
        }
    });
}

pub(crate) fn record_play_spawn(job: &Arc<Mutex<Job>>, p: &Project, pid: u32) {
    let mut job = job.lock().unwrap();
    crate::job::process::started(&mut *job, pid);
    // One Play is one session: a start after the F1 menu's restart adds to it.
    if job.play.begin(|| project_key(&p.repo)) {
        // Discord names only a listed project: a custom one may be a private repository.
        let since = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        crate::discord::playing((!p.custom).then_some(p.name.as_str()), since);
    }
}

/// A developer run: the exact command (after the runner's wrap) as a script, and a live log.
pub(crate) fn begin_dev_run(job: &Arc<Mutex<Job>>, c: &Command) {
    let dev_run = {
        let j = job.lock().unwrap();
        j.dev
            .dev_run
            .then(|| (j.state.repo.clone(), j.process.through_runner))
    };
    let Some((Some(repo), through_runner)) = dev_run else {
        return;
    };
    let private = crate::report::private_text(&workspace(), Vec::new());
    let files = crate::dev_run::begin(&workspace(), &slug(&repo), c, through_runner, &private);
    let mut j = job.lock().unwrap();
    match files {
        Ok(files) => {
            j.state.log.push(format!(
                "Developer run: the output goes to {} as it comes; the command is saved as {} (and {}).",
                files.log.display(),
                files.script.display(),
                files.record.display()
            ));
            if let Some(harness) = harness_of(&j) {
                harness.files(&files.log, &files.script);
            }
            j.dev.dev_live = Some(files.live);
        }
        Err(error) => j.state.log.push(format!(
            "Developer run: its files could not be written: {error}"
        )),
    }
}

/// A test harness run: the game's start is watched, and stopped when its scenario says. The
/// flag ends the watch.
pub(crate) fn watch_harness(
    job: &Arc<Mutex<Job>>,
    live: Arc<crate::harness::Live>,
    pid: u32,
) -> (
    Arc<std::sync::atomic::AtomicBool>,
    std::thread::JoinHandle<()>,
) {
    use std::sync::atomic::{AtomicBool, Ordering};
    live.spawned();
    let done = Arc::new(AtomicBool::new(false));
    let job = job.clone();
    let thread = {
        let done = done.clone();
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                if let Some(stop) = live.should_stop() {
                    job.lock().unwrap().state.log.push(format!(
                        "Test harness: stopping the program ({}).",
                        match stop {
                            crate::harness::Stop::Timeout => "its time is up",
                            crate::harness::Stop::PassMarker => "a pass marker was seen",
                            crate::harness::Stop::FailMarker => "a fail marker was seen",
                        }
                    ));
                    crate::platform::stop_program(pid);
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        })
    };
    (done, thread)
}

/// Runs `c` as the job's program (job/process.rs: spawn, read, wait), with what the areas add:
/// a Mac runner, a developer run's files, git's lock note, a test harness, the Play's session,
/// and the Windows-only hint of a failed build.
pub(crate) fn run_with_output(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    c: &mut Command,
    spawned: impl FnOnce(u32),
    filter: impl Fn(String) -> Option<String> + Send + Sync + 'static,
) -> Result<(), String> {
    use crate::job::process::{self, Reader};
    if let Some(runner) = crate::runner::adapt(c) {
        let mut j = job.lock().unwrap();
        j.process.through_runner = true;
        j.state.log.push(format!(
            "Starting the Windows program through {}.",
            runner.describe()
        ));
    }
    begin_dev_run(job, c);
    let mut child = match process::spawn(c) {
        Ok(child) => child,
        // A program that asks for administrator rights (FurrVI's launcher, issue #267).
        Err(error) if crate::platform::needs_elevation(&error) => {
            return run_elevated(job, c, spawned);
        }
        Err(e) => return Err(format!("could not start {:?}: {e}", c.get_program())),
    };
    // A git run is noted while it works, so a Stop or the launcher's exit can end it with the
    // programs it starts, and its folder's locks are not taken for left behind (git_locks.rs).
    let _git_run = process::is_git(c).then(|| {
        let repo = job.lock().unwrap().state.repo.clone();
        crate::git_locks::started(c.get_current_dir(), repo.as_deref(), child.id())
    });
    spawned(child.id());
    let harness = harness_of(&job.lock().unwrap());
    let harness_watch = harness
        .clone()
        .map(|live| watch_harness(job, live, child.id()));
    // What this start of a Play was given, for its session record.
    job.lock().unwrap().play.spawned(c);
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let filter: Arc<dyn Fn(String) -> Option<String> + Send + Sync> = Arc::new(filter);
    let live = job.lock().unwrap().dev.dev_live.clone();
    let reader = |keep| {
        let (live, harness) = (live.clone(), harness.clone());
        Reader {
            // The developer run's file gets every line, before the filter.
            raw: Box::new(move |line: &str| {
                if let Some(live) = &live {
                    crate::dev_run::append(live, line);
                }
                if let Some(harness) = &harness {
                    harness.line(line);
                }
            }),
            keep,
            seen: Box::new(|j: &mut Job, line: &str| j.play.observe(line)),
        }
    };
    let a = out.map(|o| process::read(job, ctx, Box::new(o), reader(Some(filter.clone()))));
    let b = err.map(|e| process::read(job, ctx, Box::new(e), reader(None)));
    // A Play's game: its memory is sampled. Not through a Mac runner, whose process is not the
    // game's.
    let sample = {
        let j = job.lock().unwrap();
        (j.play.session.is_some() || harness.is_some()) && !j.process.through_runner
    };
    let (status, peak) = process::wait(&mut child, sample);
    {
        let mut j = job.lock().unwrap();
        let by_launcher = std::mem::take(&mut j.process.ended_by_launcher);
        j.play
            .ended(status.as_ref().ok().copied(), by_launcher, peak);
    }
    if let Some((done, thread)) = harness_watch {
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = thread.join();
    }
    if let (Some(harness), Ok(status)) = (&harness, &status) {
        harness.ended(crate::harness::Exit::of(status), peak);
    }
    for t in [a, b].into_iter().flatten() {
        let _ = t.join();
    }
    // The session stays with the job until the Play ends (a restart adds to it): see finish_session.
    let mut j = job.lock().unwrap();
    if let Some(summary) = j.play.summary() {
        j.state.log.push(summary);
    }
    drop(j);
    let status = status?;
    if status.success() {
        return Ok(());
    }
    // A build that fails because the project uses Windows-only libraries says so in the
    // log, where the player reads why it failed.
    let mut j = job.lock().unwrap();
    let recent: Vec<String> = j.state.log.iter().rev().take(400).cloned().collect();
    if let Some(hint) = windows_only_hint(&recent, cfg!(windows)) {
        j.state.log.push(hint.to_string());
    }
    drop(j);
    Err(format!("{:?} ended with {status}", c.get_program()))
}

/// Starts `c`'s program as administrator, after Windows asks the player (it refused a plain
/// start with "requires elevation"), and waits for it. Its output does not reach the log.
pub(crate) fn run_elevated(
    job: &Arc<Mutex<Job>>,
    c: &Command,
    spawned: impl FnOnce(u32),
) -> Result<(), String> {
    let name = Path::new(c.get_program())
        .file_name()
        .unwrap_or(c.get_program())
        .to_string_lossy()
        .into_owned();
    job.lock().unwrap().state.log.push(format!(
        "{name} asks for administrator rights: starting it through Windows' administrator prompt. Its output is not shown here."
    ));
    let status = crate::platform::run_elevated(c, spawned)
        .map_err(|error| format!("could not start {name} as administrator: {error}"))?
        .ok_or_else(|| {
            msg!("{name} needs administrator rights, and Windows' prompt was answered No, so it was not started. Press Play again and choose Yes to start it.")
        })?;
    {
        let mut j = job.lock().unwrap();
        let by_launcher = std::mem::take(&mut j.process.ended_by_launcher);
        j.play.ended(Some(status), by_launcher, Default::default());
        if let Some(summary) = j.play.summary() {
            j.state.log.push(summary);
        }
    }
    if status.success() {
        Ok(())
    } else {
        Err(format!("{name} ended with {status}"))
    }
}

impl App {
    /// Installs what is missing (winget on Windows, rustup elsewhere), then looks again.
    fn start_tools(&mut self, ctx: &Ctx) {
        if self.builds.running() > 0 {
            return;
        }
        let job = self.job.clone();
        {
            let mut j = job.lock().unwrap();
            if j.state.running {
                return;
            }
            *j = Job {
                state: crate::job::JobState {
                    running: true,
                    stage: if cfg!(windows) {
                        msg_str!("Installing tools (Windows will ask for permission)")
                    } else {
                        msg_str!("Setting up the missing tools")
                    }
                    .into(),
                    ..Default::default()
                },
                ..Default::default()
            };
        }
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = install_missing_tools(&job, &ctx);
            let now = tools::detect();
            let mut j = job.lock().unwrap();
            j.state.running = false;
            match result {
                Ok(()) if now.ready() => {
                    j.state.stage = msg_str!("Tools installed: ready to install projects").into()
                }
                Ok(()) => {
                    j.state.failed = true;
                    j.state.stage = msg!(
                        "Still missing: {tools}. A restart of Windows can help.",
                        tools = now.missing().join(", ")
                    );
                }
                Err(e) => {
                    j.state.failed = true;
                    j.state.stage = msg_str!("Tools not installed (see the log)").into();
                    j.state.log.push(format!("ERROR: {e}"));
                }
            }
            ctx.request_repaint();
        });
    }

    /// A new install folder: asks first if projects are installed in the old one.
    fn choose_install_dir(&mut self, new: PathBuf) {
        let old = workspace();
        if new == old {
            return;
        }
        if has_projects(&old) {
            self.pending_move = Some((old, new));
        } else {
            self.apply_install_dir(&new);
        }
    }

    fn apply_install_dir(&mut self, new: &Path) {
        self.saved.install_dir = if new == default_workspace() {
            String::new()
        } else {
            new.display().to_string()
        };
        set_install_dir(&self.saved.install_dir);
        // What is installed where is looked at again.
        self.repos.lock().unwrap().clear();
        self.last_auto_check = None;
    }

    /// Moves every installed project from `old` to `new`, then uses `new`.
    fn start_move(&mut self, ctx: &Ctx, old: PathBuf, new: PathBuf) {
        if self.builds.running() > 0 {
            return;
        }
        let job = self.job.clone();
        {
            let mut j = job.lock().unwrap();
            if j.state.running {
                return;
            }
            *j = Job {
                state: crate::job::JobState {
                    running: true,
                    stage: msg_str!("Moving installed projects").into(),
                    ..Default::default()
                },
                ..Default::default()
            };
        }
        let (ctx, repos) = (ctx.clone(), self.repos.clone());
        std::thread::spawn(move || {
            let log = |line: String| {
                job.lock().unwrap().state.log.push(line);
                ctx.request_repaint();
            };
            let mut result = Ok(());
            for part in PROJECT_PARTS {
                log(format!("moving {}", old.join(part).display()));
                if let Err(e) = move_dir(&old.join(part), &new.join(part), &log) {
                    result = Err(format!("could not move {}: {e}", old.join(part).display()));
                    break;
                }
            }
            let mut j = job.lock().unwrap();
            j.state.running = false;
            match result {
                Ok(()) => j.state.stage = msg_str!("Moved: projects are in the new folder").into(),
                Err(e) => {
                    j.state.failed = true;
                    j.state.stage = msg_str!("Failed").into();
                    j.state.log.push(format!("ERROR: {e}"));
                }
            }
            repos.lock().unwrap().clear();
            ctx.request_repaint();
        });
    }

    /// At start and every 15 minutes: every installed project is checked for
    /// a newer version online (no download; `git ls-remote`).
    pub(crate) fn auto_check(&mut self, ctx: &Ctx) {
        let listed = self.projects.lock().unwrap().is_some();
        let due = match self.last_auto_check {
            None => listed || self.started.elapsed().as_secs_f64() > 10.0,
            Some(at) => at.elapsed().as_secs_f64() > AUTO_CHECK_SECS,
        };
        if !due {
            return;
        }
        self.last_auto_check = Some(Instant::now());
        for p in self.all_projects() {
            if p.is_git() && project_installed(&p.repo) {
                self.check_repo(ctx, &p);
            }
        }
    }
}

#[test]
pub(crate) fn a_launcher_goes_by_its_own_name_without_what_the_release_adds() {
    assert_eq!(launcher_name("VesperLauncher.exe"), "VesperLauncher");
    assert_eq!(launcher_name("XSEmuLauncher-windows.zip"), "XSEmuLauncher");
    assert_eq!(launcher_name("XSEmuLauncher.exe"), "XSEmuLauncher");
    // A name whose first part is not the launcher keeps every part.
    assert_eq!(
        launcher_name("Open-Scarlett_Launcher.exe"),
        "Open-Scarlett_Launcher"
    );
}
