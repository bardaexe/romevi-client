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
    cache_root, default_workspace, has_projects, move_dir, project_data, project_state, repo_dir,
    set_cache_dir, set_install_dir, set_saves_dir, shared_saves, target_dir, workspace,
    PROJECT_PARTS,
};
use crate::core::notify::Ctx;
#[allow(unused_imports)]
pub(crate) use crate::fix::{
    cache::*, disk::*, findings::*, game_files::*, graphics::*, permissions::*, tools::*,
};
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
use crate::settings::{GraphicsSettings, LaunchPreset, OfflineFolder, ProjectLaunch, Saved};
use crate::{
    build_activity, build_zip, core::brand, previous, release, saves, script_preset, tools, updater,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub(crate) mod actions;
mod autoplay;
pub(crate) use autoplay::plain_start;
mod bulk;
#[cfg(all(test, windows))]
mod bulk_tests;
mod find_actions;
#[cfg(all(test, windows))]
mod parallel_install_tests;
pub(crate) mod presets;
mod reported;
mod reshade_actions;
pub(crate) mod save_import;
pub(crate) mod start_fixes;
mod version_pick;
mod vicemods_actions;
mod view;

use crate::play::channel::prepare_channel_shaders;
use crate::play::channel::runtimes_job;
use crate::play::own::open_own_launcher;
pub(crate) use crate::play::plan::project_exe;
pub(crate) use crate::play::plan::Launch;
use crate::play::run::finish_session;
use crate::play::run::keep_and_share;
use crate::play::run::play;
use crate::play::run::recorded_preset;
use crate::play::vicemods::keep_modded_saves;
use crate::play::vicemods::restore_launcher_profile;
pub(crate) use crate::play::warm::is_victory_fork;
use crate::play::warm::warm;
pub(crate) use actions::{Action, Outcome, SaveChoice};
pub(crate) use view::{LogView, Snapshot};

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

#[cfg(test)]
mod tests {
    use crate::core::text::split_args;
    use crate::play::env::f1_menu_switches;

    #[test]
    fn f1_menu_lines_are_the_switches_that_apply_at_the_next_play() {
        let text = "VICTORY_DLSS=1\nVICTORY_DLSS_MODE=quality\nnot a switch\nvictory_lower=1\nVICTORY_FRAMEGEN_X=2\n";
        assert_eq!(
            f1_menu_switches(text),
            vec![
                ("VICTORY_DLSS".to_string(), "1".to_string()),
                ("VICTORY_DLSS_MODE".to_string(), "quality".to_string()),
                ("VICTORY_FRAMEGEN_X".to_string(), "2".to_string()),
            ]
        );
    }

    #[test]
    fn rtx_generation_reads_the_card_name_as_neptune_does() {
        use crate::play::env::rtx_generation;
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 4060"), 40);
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 5090"), 50);
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 3050 Ti"), 30);
        assert_eq!(rtx_generation("NVIDIA GeForce GTX 1080"), 0);
        assert_eq!(rtx_generation("RTX 4060x"), 0);
        assert_eq!(rtx_generation("AMD Radeon RX 7900 XT"), 0);
    }

    #[test]
    fn streamline_switches_are_set_only_where_neptune_would_set_them() {
        use crate::play::switches::streamline_switches;
        let rtx40 = [(Some("nvidia"), "NVIDIA GeForce RTX 4060".to_string())];
        let menu = |text: &str| f1_menu_switches(text);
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
        use crate::play::switches::streamline_switches;
        let apple = [(Some("apple"), "Apple M5 (Unified Memory)".to_string())];
        let menu = |text: &str| f1_menu_switches(text);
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

/// Runs `command` as a step the player may stop. The outer error is the player's Stop (Play ends
/// there); the inner one is the step's own failure.
pub(crate) fn run_stoppable(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    command: &mut Command,
) -> Result<Result<(), String>, String> {
    crate::job::process::stoppable(job, |noted| run_with(job, ctx, command, noted))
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
