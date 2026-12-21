// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Play: the start of a project's game, the Linux runner, and the session it records.

use crate::app::job::Job;
use crate::app::run::run_with;
use crate::app::run::stage;
use crate::build::output::cargo_workspace;
use crate::build::output::place_build_outputs;
use crate::core::dirs::project_cache;
use crate::core::dirs::project_data;
use crate::core::dirs::project_state;
use crate::core::dirs::repo_dir;
use crate::core::dirs::target_dir;
use crate::core::notify::Ctx;
use crate::core::text::slug;
use crate::fix::diagnose;
use crate::fix::diagnose::is_stall_line;
use crate::fix::findings::report_known_problems;
use crate::fix::findings::run_fixes;
use crate::fix::fixers::cache::run_cache;
use crate::fix::start_fixes;
use crate::gamefiles::check::game_program_problem;
use crate::gamefiles::check::larp_game_folder_problem;
use crate::gamefiles::EXE_NAME;
use crate::play::channel::play_channel;
use crate::play::env::f1_menu_text;
use crate::play::env::victory_env;
use crate::play::follow::follow_quit_hotkey;
use crate::play::follow::follow_with_bar;
use crate::play::follow::prepare_pad_bridge;
use crate::play::follow::run_until_f1_restart;
use crate::play::linux_runner::prepare_linux_runner;
use crate::play::native_nvidia::has_native_play;
use crate::play::native_nvidia::native_nvidia_args;
use crate::play::native_nvidia::native_nvidia_command;
use crate::play::native_nvidia::victory_menu_file;
use crate::play::plan::project_exe;
use crate::play::plan::runnable;
use crate::play::plan::Launch;
use crate::play::record::record_play_spawn;
use crate::play::reshade::follow_reshade;
use crate::play::standalone::standalone_program;
use crate::play::standalone::standalone_start;
use crate::play::vicemods::play_through_vice_mods;
use crate::play::victory::victory_help;
use crate::play::warm::ensure_replacements;
use crate::play::warm::installed_version;
use crate::play::warm::prefer_main_gpu;
use crate::play::warm::prepare_ahead;
use crate::play::warm::profile_command;
use crate::play::warm::replacement_places;
use crate::play::warm::warm;
use crate::play::warm::warm_up_failed_line;
use crate::projects::Project;
use crate::saves;
use crate::settings::OutputResolution;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;
/// Plays `project`: a channel's build, a program that runs on its own, or the game through the
/// build (a launch profile's runtime, the build's own `play`, or VIctory's `run`).
pub(crate) fn play(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    launch: &mut Launch,
    choice: &saves::LaunchSave,
) -> Result<(), String> {
    job.lock().unwrap().play.telemetry = Some(crate::bench::telemetry::Observer::new(
        crate::bench::telemetry::Context {
            slug: slug(&project.repo),
            gpu: launch.gpu_vendor,
            switches: launch.extra.clone(),
            agility: None,
        },
    ));
    if project.is_channel() {
        return play_channel(job, ctx, project, launch);
    }
    place_build_outputs(job, project);
    let (fork, standalone_cli) = standalone_start(project, launch);
    let fork_run = standalone_cli == Some(start_fixes::RunCli::Victory);
    if fork_run {
        job.lock().unwrap().state.log.push(
            "This build has VIctory's run command: starting it with run and the game.".into(),
        );
    }
    if project.runs_standalone() && !fork && !fork_run {
        return play_standalone(job, ctx, project, launch, standalone_cli);
    }
    let (exe, _) = crate::platform::program_for(&runnable(project_exe(project)?)?);
    prefer_main_gpu(job, project, launch, &exe);
    // A runtime with its own launch profile (larp): started as its own launch script does.
    let profile = crate::play::profile::for_program(&exe);
    let version = installed_version(&project.repo);
    if profile.is_some() {
        follow_reshade(job, project);
    }
    if let Some(profile) = profile {
        check_profile(job, ctx, project, profile, &exe, version.as_deref())?;
    }
    let cache = check_before_start(job, ctx, project, launch, profile, &exe)?;
    prepare_ahead(job, ctx, project, launch, &exe)?;
    prepare_pad_bridge(job, &exe);
    stage(job, ctx, msg_str!("Playing"));
    // The build's folder: its repo for a build made here, else the program's own folder.
    let root = repo_dir(&project.repo);
    let root = if root.is_dir() {
        cargo_workspace(&root).unwrap_or(root)
    } else {
        exe.parent().map_or(root, Path::to_path_buf)
    };
    // A build whose own `play` applies the F1 menu's saved choices is started through it: through
    // `run`, those choices would never apply, and its "save and restart" could not restart.
    let native = native_play(job, project, launch, &exe, &root, profile.is_none());
    // A build started through its own `play` applies the F1 menu's choices itself and restarts
    // itself for those that need it; it also drops every switch given as an environment
    // variable (play.rs's KEPT). The launcher's F1 watcher, which closes the game whenever the
    // menu's file changes, would close it at every F1 change, even one applied at once.
    let native_start = native.is_some();
    let project_data = project_data(&project.repo);
    let data = saves::prepare(&project_data, choice)
        .map_err(|error| format!("Could not prepare saves: {error}"))?;
    // The game's crash log (`<data>\<title id>\crashes.log`) names where it stopped, which its
    // output may not (larp writes it there only): what it gains is read for a failed run.
    let crash_sizes = crate::dev::harness::crash_sizes(&data);
    let mut command = if let Some(profile) = profile {
        profile_command(
            job,
            profile,
            launch,
            &exe,
            &replacement_places(&project.repo, profile),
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
        run_command(project, launch, &exe, fork)
    };
    if data != project_data && profile.is_none() {
        command.env("VICTORY_DATA_DIR", &data);
    }
    prepare_linux_runner(job, project, launch, &exe, &root, &mut command)?;
    let fullscreen = launch.fullscreen;
    let game_dir = launch.game_dir.clone();
    let (bar, started) = (launch.ingame_bar, crate::window::ingame_bar::now_ms());
    let quit = launch.quit_hotkey;
    play_starts(job, project);
    let spawned = |pid| {
        record_play_spawn(job, project, pid);
        if project.local_exe.is_none() {
            if let Err(error) = crate::projects::build_activity::BuildActivity::record_run(
                &target_dir(&project.repo),
            ) {
                job.lock()
                    .unwrap()
                    .state
                    .log
                    .push(format!("Could not record the launch: {error}"));
            }
        }
        if fullscreen {
            crate::play::fullscreen::keep_borderless(pid);
        }
        follow_with_bar(job, project, bar, pid, started);
        follow_quit_hotkey(job, quit, pid);
        // The game's own splash covers the start until its window is up.
        let job = job.clone();
        crate::window::splash::cover_start(&game_dir, pid, fullscreen, move || {
            job.lock().unwrap().process.pid == Some(pid)
        });
    };
    let result = if let Some(preset) = launch.vicemods_preset.as_deref() {
        play_through_vice_mods(job, project, &exe, &command, preset, spawned)
    } else if profile.is_some() {
        // Not the F1 watcher: a profile's runtime has its own menu.
        run_with(job, ctx, &mut command, spawned)
    } else if native_start {
        let result = run_with(job, ctx, &mut command, spawned);
        // The build applied the F1 menu's choices itself: the session record reads them back,
        // from the file its `play` reads (`victory-settings.txt`), else Neptune's menu file.
        let menu = victory_menu_file()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .or_else(f1_menu_text);
        job.lock().unwrap().play.native_menu = Some(menu.unwrap_or_default());
        result
    } else {
        run_until_f1_restart(job, ctx, &mut command, launch, spawned)
    };
    // The player's Stop is not a crash: nothing is reported for it.
    let stopped = play_ended(job);
    if let (Err(error), false) = (&result, stopped) {
        let crashes = crate::dev::harness::crash_growth_keeping(&data, &crash_sizes, is_stall_line);
        if !crashes.is_empty() {
            let mut locked_job = job.lock().unwrap();
            let log = &mut locked_job.state.log;
            log.push("The game's crash log gained:".to_owned());
            log.extend(crashes);
        }
        report_known_problems(job, project, launch, error);
    }
    result
}

/// Plays a program that runs on its own (not the game through VIctory's `run`): a wrapper that
/// takes the game folder (`standalone_cli`) gets it, with the tools' PATH and the launcher's
/// saves and cache folders.
fn play_standalone(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    launch: &mut Launch,
    standalone_cli: Option<start_fixes::RunCli>,
) -> Result<(), String> {
    let raw = standalone_program(project)?;
    // A `.app` runs its own program; anything else is checked first.
    let (exe, dir) = crate::platform::program_for(&runnable(raw)?);
    prefer_main_gpu(job, project, launch, &exe);
    let mut command = Command::new(&exe);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    command.args(&launch.program_args);
    if let Some(start_fixes::RunCli::GameDir { console, repo }) = standalone_cli {
        let root = repo_dir(&project.repo);
        let source = root
            .is_dir()
            .then(|| cargo_workspace(&root).unwrap_or(root));
        command.args(start_fixes::game_dir_args(
            console,
            repo,
            &launch.game_dir,
            launch.series_s,
            source.as_deref(),
        ));
        // Such a wrapper builds and starts VIctory itself: it gets the tools' PATH, and the
        // launcher's saves and cache folders.
        let tools = crate::build::tools::cargo();
        for (key, value) in tools.get_envs() {
            if let Some(value) = value {
                command.env(key, value);
            }
        }
        let data = project_data(&project.repo);
        let _ = std::fs::create_dir_all(&data);
        command.env("VICTORY_DATA_DIR", data).env(
            "VICTORY_CACHE_DIR",
            run_cache(&project.repo, &launch.game_dir),
        );
        job.lock().unwrap().state.log.push(
            "This build starts the game with run --game-dir: giving it the game folder.".into(),
        );
    }
    stage(job, ctx, msg_str!("Checking known problems"));
    run_fixes(job, ctx, project, launch, false)?;
    prepare_pad_bridge(job, &exe);
    stage(job, ctx, msg_str!("Playing"));
    play_starts(job, project);
    let (bar, started) = (launch.ingame_bar, crate::window::ingame_bar::now_ms());
    let quit = launch.quit_hotkey;
    let result = run_with(job, ctx, &mut command, |pid| {
        record_play_spawn(job, project, pid);
        follow_with_bar(job, project, bar, pid, started);
        follow_quit_hotkey(job, quit, pid);
        if let Err(error) =
            crate::projects::build_activity::BuildActivity::record_run(&target_dir(&project.repo))
        {
            job.lock()
                .unwrap()
                .state
                .log
                .push(format!("Could not record the launch: {error}"));
        }
    });
    let stopped = play_ended(job);
    // A program that runs on its own (an archive's LocalBuild.exe, #449) is read for known
    // problems too: its exit code may be the only sign, as for a lost graphics device.
    if let (Err(error), false) = (&result, stopped) {
        report_known_problems(job, project, launch, error);
    }
    result
}

/// A runtime with a launch profile: a version known to be broken stops Play, and so do missing
/// compiled replacement shaders (the author's package's are fetched when the build made none).
fn check_profile(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    profile: &'static crate::play::profile::Profile,
    exe: &Path,
    version: Option<&str>,
) -> Result<(), String> {
    if version.is_some_and(|version| profile.is_broken(version)) {
        return Err(msg!(
            "This version of the build is known to be broken, so Play is stopped. Press Update to install a fixed one."
        ));
    }
    // Without its compiled replacement shaders the runtime stops at once with its own
    // "no replacement shaders" error (#375): say what is missing instead.
    // The author's package's, when the build made none (launch_profile.rs, OFFER_PREBUILT).
    if profile.replacements.is_some() {
        if let Err(error) = ensure_replacements(job, ctx, project, profile, exe) {
            let others = replacement_places(&project.repo, profile);
            let looked: Vec<String> = others
                .iter()
                .map(|place| place.display().to_string())
                .collect();
            job.lock().unwrap().state.log.push(format!(
                "{}. Looked beside {}, two folders up, and at {}.",
                error.reason(),
                exe.display(),
                looked.join(", ")
            ));
            return Err(error.explain());
        }
    }
    Ok(())
}

/// What is checked and prepared before the game starts: the quick known problems (repaired,
/// or Play stops), the game program, larp's game folder, the cache folder, the Agility files
/// for the session record, and the warm-up. Returns this run's cache folder.
fn check_before_start(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    launch: &mut Launch,
    profile: Option<&'static crate::play::profile::Profile>,
    exe: &Path,
) -> Result<PathBuf, String> {
    // Quick known problems are repaired and checked before the game starts; one that cannot
    // be repaired stops the launch here, rather than starting a game that will fail. Heavy ones
    // (a tool install, a rebuild) are left to Fix and verify.
    stage(job, ctx, msg_str!("Checking known problems"));
    run_fixes(job, ctx, project, launch, false)?;
    // A damaged or missing game program stops Play now, before minutes of shader work it would waste.
    if let Some(problem) = game_program_problem(&launch.game_dir) {
        return Err(problem);
    }
    // larp's documented stops from an incomplete game copy, checked before its long first run.
    if profile.is_some_and(|profile| profile.id == "larp") {
        let (stop, notes) = larp_game_folder_problem(&launch.game_dir);
        job.lock().unwrap().state.log.extend(notes);
        if let Some(stop) = stop {
            return Err(stop);
        }
    }
    let cache = run_cache(&project.repo, &launch.game_dir);
    if cache != project_cache(&project.repo) {
        job.lock().unwrap().state.log.push(format!(
            "The launcher's folder is inside the game folder, where builds refuse a cache: this run's cache is {}. Choose an install folder outside the game folder (Settings) to keep everything in one place.",
            cache.display()
        ));
    }
    // After the fixes, which may have put the Agility SDK beside the program.
    let agility = diagnose::agility_in_use(exe, &repo_dir(&project.repo));
    if let Some(telemetry) = job.lock().unwrap().play.telemetry.as_mut() {
        telemetry.agility(agility);
        // Measured from here: 0 when nothing needed preparing.
        telemetry.add_shader_prep(0.0);
    }
    // A profile's runtime makes its pipelines itself, on its first run.
    if launch.warm_first && profile.is_none() {
        if let Err(error) = warm(job, ctx, project, launch) {
            if job.lock().unwrap().process.stopped {
                return Err("stopped".into());
            }
            job.lock()
                .unwrap()
                .state
                .log
                .push(warm_up_failed_line(&error));
        }
    }
    Ok(cache)
}

/// The build's own `play`, when it has one and applies the F1 menu's saved choices (not for a
/// runtime with a launch profile): its command, or None to start through `run`.
fn native_play(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    launch: &Launch,
    exe: &Path,
    root: &Path,
    no_profile: bool,
) -> Option<Command> {
    match victory_help(exe, "play").filter(|help| no_profile && has_native_play(help)) {
        None => None,
        Some(help) => match native_nvidia_args(launch, &help) {
            Ok((args, notes)) => {
                job.lock().unwrap().state.log.extend(notes);
                Some(native_nvidia_command(exe, root, project, launch, &args))
            }
            Err(reason) => {
                job.lock().unwrap().state.log.push(format!(
                    "Not starting through this build's own play, so the F1 menu's saved choices do not apply this time: {reason}. Remove it from Launch options to use them."
                ));
                None
            }
        },
    }
}

/// The game started through VIctory's `run`, with the console the player chose (a fork's own
/// launch file runs it as Series S), the player's own arguments, and the build's switches.
fn run_command(project: &Project, launch: &Launch, exe: &Path, fork: bool) -> Command {
    let mut command = Command::new(exe);
    command
        .arg("run")
        .arg(launch.game_dir.join(EXE_NAME))
        .arg("--execute");
    let explicit_console = launch
        .args
        .iter()
        .take_while(|arg| arg.as_str() != "--")
        .any(|arg| arg == "--console" || arg.starts_with("--console="));
    // A fork's own launch .bat runs it as Series S; the player's output choice still wins.
    let fork_series_s = fork && launch.output == OutputResolution::Default;
    let series_s = launch.series_s || fork_series_s;
    if !explicit_console && (series_s || launch.output != OutputResolution::Default) {
        command.args(["--console", if series_s { "series-s" } else { "series-x" }]);
    }
    // The player's own: more `run` flags, and after `--` the game's.
    command.args(&launch.args);
    victory_env(&mut command, project, launch);
    command
}

/// The game is about to start: the player may stop it, and the last run's output is cleared.
fn play_starts(job: &Arc<Mutex<Job>>, project: &Project) {
    job.lock().unwrap().process.stoppable = true;
    job.lock().unwrap().state.last_log.clear();
    let _ = std::fs::remove_file(project_state(&project.repo).join("last-run.txt"));
}

/// The game's process ended: it can no longer be stopped. True when the player stopped it,
/// which is not a crash.
fn play_ended(job: &Arc<Mutex<Job>>) -> bool {
    let mut locked_job = job.lock().unwrap();
    locked_job.process.stoppable = false;
    locked_job.process.pid = None;
    locked_job.process.stopped
}

/// Said in the Play log the first time a Windows build starts through Proton or Wine.
pub(crate) const FIRST_RUNNER_START: &str = msg_str!("First start through Proton: the shaders are translated while the game loads, so this launch can take several minutes. Later launches reuse them.");

#[cfg(test)]
mod tests {}
