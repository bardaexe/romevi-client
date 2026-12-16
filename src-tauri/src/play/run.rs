// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Play: the start of a project's game, the Linux runner, and the session it records.

use crate::app::job::Job;
use crate::app::run::run_with;
use crate::app::run::stage;
use crate::build::output::cargo_workspace;
use crate::build::output::place_build_outputs;
use crate::build_activity::{self};
use crate::core::dirs::project_cache;
use crate::core::dirs::project_data;
use crate::core::dirs::project_state;
use crate::core::dirs::repo_dir;
use crate::core::dirs::target_dir;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::core::text::project_key;
use crate::core::text::slug;
use crate::diagnose;
use crate::fix::cache::run_cache;
use crate::fix::findings::report_known_problems;
use crate::fix::findings::run_fixes;
use crate::fix::start_fixes;
use crate::fullscreen;
use crate::gamefiles::check::game_program_problem;
use crate::gamefiles::check::larp_game_folder_problem;
use crate::gamefiles::EXE_NAME;
use crate::play::channel::channel_cfg;
use crate::play::channel::play_channel;
use crate::play::env::f1_menu_text;
use crate::play::env::victory_env;
use crate::play::follow::follow_quit_hotkey;
use crate::play::follow::follow_with_bar;
use crate::play::follow::prepare_pad_bridge;
use crate::play::follow::run_until_f1_restart;
use crate::play::native_nvidia::has_native_play;
use crate::play::native_nvidia::native_nvidia_args;
use crate::play::native_nvidia::native_nvidia_command;
use crate::play::native_nvidia::victory_menu_file;
use crate::play::plan::project_exe;
use crate::play::plan::runnable;
#[cfg(test)]
use crate::play::plan::test_launch;
use crate::play::plan::Launch;
use crate::play::reshade::follow_reshade;
use crate::play::standalone::standalone_program;
use crate::play::standalone::standalone_start;
use crate::play::vicemods::play_through_vice_mods;
use crate::play::warm::ensure_replacements;
use crate::play::warm::installed_version;
use crate::play::warm::prefer_main_gpu;
use crate::play::warm::prepare_ahead;
use crate::play::warm::profile_command;
use crate::play::warm::replacement_places;
use crate::play::warm::victory_help;
use crate::play::warm::warm;
use crate::play::warm::warm_up_failed_line;
use crate::projects::installed::build_identity;
use crate::projects::installed::build_version;
use crate::projects::installed::channel_package;
#[cfg(test)]
use crate::projects::model::test_project;
use crate::projects::Project;
use crate::saves;
use crate::settings::LaunchPreset;
use crate::settings::MemorySaver;
use crate::settings::OutputResolution;
use crate::tools;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::install::install;
    use crate::build::uninstall::rollback;
    use crate::core::dirs::set_install_dir;
    use std::path::PathBuf;

    #[test]
    fn build_changes_only_read_the_active_save_when_enabled() {
        // Install and shared save folders are process-wide settings.
        const CHILD: &str = "ROMEVI_TEST_SAVE_PROTECTION";
        if std::env::var_os(CHILD).is_none() {
            let root =
                std::env::temp_dir().join(format!("romevi-save-opt-in-{}", std::process::id()));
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
                result.status.success()
                    && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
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
}
