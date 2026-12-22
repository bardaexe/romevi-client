// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A ROME VI channel build's Play: its shaders and cache, its runtimes, and its session's
//! settings.

use crate::app::job::Job;
use crate::app::run::run_stoppable;
use crate::app::run::run_with;
use crate::app::run::stage;
use crate::core::dirs::move_dir;
use crate::core::dirs::project_state;
use crate::core::dirs::target_dir;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::fix::fixers::cache::run_cache;
use crate::online::asset_download::Prepared;
use crate::online::join::GameLink;
use crate::platform::hide_window;
use crate::play::follow::PlayLogFollower;
use crate::play::online_play::{OnlinePlaying, SWITCH_IN_PLACE_ENV};
use crate::play::plan::Launch;
use crate::play::record::record_play_spawn;
use crate::play::standalone::pages_strict_handles_value;
use crate::play::standalone::PAGES_STRICT_HANDLES;
use crate::play::start_record::{self, Watch};
use crate::play::warm::shader_prep_took;
use crate::play::OnlineServer;
use crate::projects::installed::channel_package;
use crate::projects::Project;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;
/// A ROME VI build's shaders prepared ahead by its package (`bin\prepare-shaders.ps1`, which runs
/// the game client's `prepare-shaders` with the same folders and launch options as a start),
/// and their pipelines too when the build says so. The game must not run (same cache). The outer
/// error is the player's Stop; the inner one the preparation's own failure.
pub(crate) fn prepare_channel_shaders(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    launch: &Launch,
) -> Result<Result<(), String>, String> {
    if !cfg!(windows) {
        return Err(msg_str!("The ROME VI game client runs on Windows only.").into());
    }
    let package = channel_package(&project.repo).ok_or(msg_str!(
        "This build's files are incomplete: press Fix and verify, or install it again."
    ))?;
    let features = crate::game_settings::package_features::read(&package)
        .filter(|f| f.prepare_shaders)
        .ok_or(msg_str!(
            "This build cannot prepare its shaders ahead: update it to a newer version."
        ))?;
    if !launch.game_dir.join("game_scarlett_master.exe").is_file() {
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
    let told = crate::play::release_check::told(project, &package);
    job.lock().unwrap().state.log.push(told);
    // The package's scripts take the game's folder from here, as at a start.
    std::fs::write(
        package.join("game-dir.txt"),
        format!("{}\n", launch.game_dir.display()),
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
    if launch.prepare_pipelines {
        command.arg("-Pipelines");
    }
    if let Some(cache) = channel_cache(job, project, launch, &package, Some(&features)) {
        command.env(CHANNEL_CACHE_VAR, cache);
    }
    hide_window(&mut command);
    stage(
        job,
        ctx,
        if launch.prepare_pipelines {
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
/// folders are), one each for Dev, Custom and Release, shared by every build the
/// channel installs, so an update keeps its pipelines (the runtime keys what it keeps, and
/// makes again what a new version cannot use). The first time, the cache the installed package
/// kept itself is moved there. None for a package that keeps its own (`<package>\cache`).
pub(crate) fn channel_cache(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    launch: &Launch,
    package: &Path,
    features: Option<&crate::game_settings::package_features::Features>,
) -> Option<PathBuf> {
    if !features.is_some_and(|f| f.cache_from_launcher) {
        return None;
    }
    let shared = run_cache(&project.repo, &launch.game_dir);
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
    let holds =
        |dir: &Path| std::fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_some());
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

/// A ROME VI package's list of its runtimes (`bin\runtimes.json`, or where its features.json
/// says), read; `None` for a package that lists none.
pub(crate) fn channel_runtimes(
    package: &Path,
) -> Option<(PathBuf, crate::online::client_runtimes::Manifest)> {
    let file = crate::game_settings::package_features::read(package).map_or_else(
        || package.join("bin").join("runtimes.json"),
        |features| features.file(package, features.runtimes.as_ref(), "bin/runtimes.json"),
    );
    let manifest = crate::online::client_runtimes::read(&file)?;
    Some((package.join("bin"), manifest))
}

/// Where downloaded runtimes are kept, by their SHA-256, for every build.
pub(crate) fn client_runtimes_cache() -> PathBuf {
    workspace().join("cache").join("client-runtimes")
}

/// Lays every runtime a ROME VI build's package lists (client_runtimes.rs), required and
/// optional alike, once its files are in place: an install, an update, Fix and verify, a
/// restore. Nothing to do for another build, a channel build not installed, or a package that
/// lists none (an older build).
pub(crate) fn lay_build_runtimes(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
) -> Result<(), String> {
    match channel_package(&project.repo).filter(|_| project.is_channel()) {
        Some(package) => lay_package_runtimes(job, ctx, &package),
        None => Ok(()),
    }
}

/// Lays the runtimes `package` lists in its `bin\`: files already right are left alone, the
/// rest come from the cache shared by every build or from their publishers, each checked
/// against the SHA-256 the package pins. A runtime that cannot be downloaded, or is not the
/// pinned file, fails: the game does not run without them. The game must not run (its files
/// are in use).
fn lay_package_runtimes(job: &Arc<Mutex<Job>>, ctx: &Ctx, package: &Path) -> Result<(), String> {
    let Some((bin, manifest)) = channel_runtimes(package) else {
        return Ok(());
    };
    stage(job, ctx, msg_str!("Checking the game's runtimes"));
    let say = |line: String| {
        job.lock().unwrap().state.log.push(line);
        ctx.request_repaint();
    };
    let downloading = || stage(job, ctx, msg_str!("Downloading the game's runtimes"));
    let laid = crate::online::client_runtimes::lay(
        &bin,
        &manifest.runtimes,
        &client_runtimes_cache(),
        &crate::online::client_runtimes::Http::new(),
        &say,
        &downloading,
    )
    .map_err(|error| {
        msg!(
            "The game's runtimes are not in place, and the game does not run without them: {error}"
        )
    })?;
    say(format!(
        "Runtimes: {} file(s) already right, {} put in place, {} download(s).",
        laid.kept, laid.copied, laid.downloaded
    ));
    Ok(())
}

/// Starts the installed build of `project`, warming its shaders first when the player asked for that.
/// Starts a channel's game client into the server Join chose: its package's `bin\launch.ps1`
/// with the game folder written beside it (`game-dir.txt`) and the private link to this
/// launcher in its environment (online::join::GameLink), which stays open, with the server's
/// lease, until the game ends. The client starts only from the launcher, and only into a server,
/// except Developer mode's "Launch single-player" ([`Launch::single_player`]): the same package,
/// options, settings, keys and shader cache, started as the plain game (`launch.ps1
/// -SinglePlayer`: no framework, no server, no online mode, the game's own saves), with a link
/// that is the launcher's session alone.
pub(crate) fn play_channel(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    launch: &mut Launch,
) -> Result<(), String> {
    let server = if launch.single_player {
        None
    } else {
        Some(launch.server.clone().ok_or(msg_str!(
            "ROME VI plays online only: choose a server on the Servers page and press Join."
        ))?)
    };
    if !cfg!(windows) {
        return Err(msg_str!("The ROME VI game client runs on Windows only.").into());
    }
    let package = channel_package_for_start(project, launch)?;
    // A build installed before its runtimes came with it, or one whose files changed, gets
    // them now.
    lay_package_runtimes(job, ctx, &package)?;
    let told = crate::play::release_check::told(project, &package);
    job.lock().unwrap().state.log.push(told);
    let features = write_start_options(job, project, &package);
    // The channel's shader cache, shared by its builds, where the package takes it.
    let cache = channel_cache(job, project, launch, &package, features.as_ref());
    // The build's "Prepare before each Play": its package prepares the shaders first. A failure
    // is logged and Play goes on (the game prepares them while it plays); Stop stops Play.
    if launch.prepare_shaders && features.as_ref().is_some_and(|f| f.prepare_shaders) {
        if let Err(error) = prepare_channel_shaders(job, ctx, project, launch)? {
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
    let (link, assets) = start_link(job, ctx, &package, server.as_ref(), launch)?;
    let mut command = channel_command(&package, server.as_ref(), launch, &link, cache.as_deref());
    command.envs(assets.env);
    let state = project_state(&project.repo);
    let say = &mut |line: String| job.lock().unwrap().state.log.push(line);
    let record = start_record::begin(&state, &mut command, say);
    let (reached, mut watch) = (link.reached(), None);
    playing(job, ctx, server.as_ref(), &link);
    // launch.ps1 sends the game's output to logs\play.log, not to the launcher: the file is
    // followed while the game runs, so its frame-rate readings and telemetry reach the session.
    // The last start's file goes first, so none of its lines count again.
    let play_log = package.join("logs").join("play.log");
    let _ = std::fs::remove_file(&play_log);
    let follower = PlayLogFollower::start(job, ctx, play_log);
    let result = run_with(job, ctx, &mut command, |pid| {
        record_play_spawn(job, project, pid);
        watch = Some(Watch::of_game(
            record,
            &state,
            server.is_none(),
            &reached,
            pid,
        ));
        // Discord: the server rather than the build (the lease's answers keep it current); in
        // single player, the build, as record_play_spawn put it.
        if let Some(server) = &server {
            let since = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since_epoch| since_epoch.as_secs());
            crate::integrations::discord::on_server(
                server.portal_id(),
                &server.name,
                server.players,
                server.max_players,
                since,
            );
        }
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
    follower.finish();
    let switching = after_run(job, &link);
    // The game closes itself when it is not on the server, and says why first: that is what
    // the player sees, not its exit code.
    let offline = link.offline_reason();
    drop(link);
    start_record::finish(watch, job, offline.is_some());
    match offline {
        // The launcher closed it to start it into another server: no disconnection to tell.
        _ if switching => Ok(()),
        Some(reason) => Err(crate::online::build_protocol::explain_offline(&reason)
            .unwrap_or_else(|| msg!("Disconnected from the server: {reason}"))),
        None => result,
    }
}

/// The game is about to start: the log says where, the job plays (and can be stopped), and an
/// online game's server and link are kept with the job for a switch.
fn playing(job: &Arc<Mutex<Job>>, ctx: &Ctx, server: Option<&OnlineServer>, link: &GameLink) {
    job.lock().unwrap().state.log.push(match server {
        Some(server) => format!("Joining {} ({}).", server.name, server.address),
        None => "Starting single player: the plain game, without the framework or a server.".into(),
    });
    stage(job, ctx, msg_str!("Playing"));
    let mut locked = job.lock().unwrap();
    locked.process.stoppable = true;
    locked.state.last_log.clear();
    locked.play.online = server.map(|server| OnlinePlaying::new(server.clone(), link.control()));
}

/// The game ended: the job no longer plays, and the log says when the server ended the lease.
/// Whether the launcher closed the game to switch servers by restart.
fn after_run(job: &Arc<Mutex<Job>>, link: &GameLink) -> bool {
    let mut locked_job = job.lock().unwrap();
    locked_job.process.stoppable = false;
    locked_job.process.pid = None;
    locked_job.play.online = None;
    let switching = locked_job.play.join_after_exit.is_some();
    if link.lease_lost() && !switching {
        let message = "The server stopped answering the launcher, or ended this session.";
        locked_job.state.log.push(message.into());
    }
    switching
}

/// The channel build's package folder, made ready for a start: the game must be in the game
/// folder, which is written beside the package (`game-dir.txt`); the last run's settings status
/// is removed, as it was not this run's.
fn channel_package_for_start(project: &Project, launch: &Launch) -> Result<PathBuf, String> {
    let title = launch.game_dir.join("game_scarlett_master.exe");
    if !title.is_file() {
        return Err(msg_str!(
            "The game folder is not set, or the game is not in it: choose it in Settings › Game."
        )
        .into());
    }
    // bin\larp-multiplayer.exe: the package's folder is the one above bin.
    let package = channel_package(&project.repo).ok_or(msg_str!(
        "This build's files are incomplete: press Fix and verify, or install it again."
    ))?;
    std::fs::write(
        package.join("game-dir.txt"),
        format!("{}\n", launch.game_dir.display()),
    )
    .map_err(|error| msg!("Could not prepare the game client: {error}"))?;
    // What the last run applied is not this one's: the runtime writes its own once it starts.
    let _ = std::fs::remove_file(crate::game_settings::larp::status_file(
        &crate::game_settings::larp::package_file(&package),
    ));
    Ok(package)
}

/// Writes the launch options (options.ini) for this start: the launcher's own keys, then the
/// file as the game starts with it, so the build's Game settings can tell a change made while
/// it runs. Returns the package's features.
fn write_start_options(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    package: &Path,
) -> Option<crate::game_settings::package_features::Features> {
    // The launch options (options.ini, launch_options.rs): the launcher's own keys for this
    // start, then the file as the game starts with it, so the build's Game settings can tell
    // a change made while it runs.
    let features = crate::game_settings::package_features::read(package);
    let options = crate::play::options::path(package);
    let options_text = std::fs::read_to_string(&options).unwrap_or_default();
    let for_start = crate::play::options::for_start(&options_text, features.as_ref());
    if for_start != options_text {
        if let Err(error) = crate::game_settings::larp::write(&options, &for_start) {
            job.lock()
                .unwrap()
                .state
                .log
                .push(format!("Could not write options.ini: {error}"));
        }
    }
    let state = project_state(&project.repo);
    let _ = std::fs::create_dir_all(&state);
    let _ = std::fs::write(crate::play::options::started_file(&state), &for_start);
    features
}

/// The package's `bin\launch.ps1` for this start: online into `server`, or single player
/// without one, with the link's environment, the shared shader cache and the build's options.
/// The game's home in a channel package (where launch.ps1 points `ROMEVI_HOME`): its streamed
/// assets' cache is there.
const PACKAGE_HOME: [&str; 2] = ["framework", "home"];

/// The game's home in `package` ([`PACKAGE_HOME`]).
pub(crate) fn package_home(package: &Path) -> PathBuf {
    PACKAGE_HOME
        .iter()
        .fold(package.to_path_buf(), |path, part| path.join(part))
}

/// The game's link to the launcher: on a server, only after the launcher's own join worked
/// ([`crate::online::preflight`]: the portal's ticket, the protocol, the server's answer) and
/// its streamed assets came down (what the game starts with besides); in single player, the
/// launcher's session alone. A join that cannot work is the start's error: no game starts.
fn start_link(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    package: &Path,
    server: Option<&OnlineServer>,
    launch: &Launch,
) -> Result<(GameLink, Prepared), String> {
    use crate::job::progress::Phase;
    let Some(server) = server else {
        return Ok((GameLink::single_player()?, Prepared::default()));
    };
    stage(job, ctx, msg_str!("Checking the server"));
    let protocol = crate::online::build_protocol::of_package(package);
    job.lock().unwrap().state.log.push(match &protocol {
        Some(protocol) => format!("Game client: session protocol {protocol}."),
        None => "Game client: its session protocol is not marked (an older build).".into(),
    });
    let home = package_home(package);
    let target = crate::online::preflight::Target {
        address: &server.address,
        server_id: server.portal_id(),
        key: server.key.as_deref(),
        punch: server.punch.as_deref(),
        protocol: protocol.as_deref(),
    };
    let allowed = crate::online::preflight::Assets {
        choice: launch.online.server_assets,
        cache_gb: launch.online.asset_cache_gb,
    };
    let mut downloading = false;
    let mut progress = |done: u64, total: u64| {
        if !downloading {
            downloading = true;
            stage(job, ctx, msg_str!("Downloading the server's assets"));
        }
        if job
            .lock()
            .unwrap()
            .state
            .progress
            .count(Phase::Receiving, done, total)
        {
            ctx.request_repaint();
        }
    };
    crate::online::preflight::before_start(&target, &home, allowed, &mut progress, |assets| {
        job.lock()
            .unwrap()
            .state
            .log
            .extend(assets.log.iter().cloned());
        Ok((server.game_link()?, assets))
    })
}

fn channel_command(
    package: &Path,
    server: Option<&OnlineServer>,
    launch: &Launch,
    link: &crate::online::join::GameLink,
    cache: Option<&Path>,
) -> Command {
    let mut command = Command::new("powershell.exe");
    command
        .current_dir(package)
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
    if launch.series_s {
        command.arg("-SeriesS");
    }
    // The build's "Skip intro movies" (on unless turned off): launch.ps1 skips them by itself.
    if !launch.graphics.runtime.skip_intro {
        command.arg("-Intro");
    }
    let env = match server {
        Some(_) => link.env(),
        None => link.session_env(),
    };
    for (key, value) in env {
        command.env(key, value);
    }
    if let Some(cache) = cache {
        command.env(CHANNEL_CACHE_VAR, cache);
    }
    if let Some(server) = server {
        command.env("ROMEVI_GAME_MODE", "free-roam");
        command.env("ROMEVI_SERVER_WORLD", &server.world);
        command.env(
            PAGES_STRICT_HANDLES,
            pages_strict_handles_value(launch.online.pages_strict_handles),
        );
        if launch.online.switch_in_place {
            command.env(SWITCH_IN_PLACE_ENV, "1");
        }
    }
    hide_window(&mut command);
    command
}

/// A channel build's launch configuration, from its settings file (larp_settings.rs) and the
/// console it started as: frame generation, and the upscaler with its mode where the file names
/// them (`default` is the runtime's choice, which is not known here).
pub(crate) fn channel_cfg(
    cfg: &mut crate::bench::session_record::LaunchCfg,
    settings: Option<&str>,
    series_s: bool,
) {
    cfg.ss = Some(series_s);
    let Some(text) = settings else {
        return;
    };
    let value = |key| crate::game_settings::larp::current(text, key).to_ascii_lowercase();
    cfg.fg = match value("frame_generation").as_str() {
        "off" | "default" => Some(false),
        multiplier if multiplier.ends_with('x') => Some(true),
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
mod tests {
    use super::*;
    use crate::projects::installed::package_of;

    #[test]
    fn a_packages_own_cache_moves_to_its_channels_once() {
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

    #[test]
    fn a_channel_builds_game_settings_are_in_its_package() {
        // A channel build as installed: target\<slug>\from-release\app, the game's settings
        // in preferences\ (launch.ps1's ROMEVI_PREFERENCES_DIR), written by VODKA.
        let root = std::env::temp_dir().join(format!("vil-channel-pkg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let app = root.join(crate::build::release::FOLDER).join("app");
        std::fs::create_dir_all(app.join("bin")).unwrap();
        let exe = app.join("bin").join("larp-multiplayer.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        // Without launch.ps1 it is no channel package.
        assert_eq!(package_of(&exe), None);
        std::fs::write(app.join("bin").join("launch.ps1"), "").unwrap();
        let package = package_of(&exe).unwrap();
        assert_eq!(package, app);
        let file = crate::game_settings::larp::package_file(&package);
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
        let view = crate::game_settings::larp::view(
            std::fs::read_to_string(&file).ok().as_deref(),
            false,
            false,
        );
        assert!(view.exists && view.documented);
        assert_eq!(view.options.len(), 1);
        assert_eq!(view.options[0].value, "2x");
        // The data folder the launcher gives other larp builds is not where this one writes.
        assert!(!project_state("romevi://dev").starts_with(&app));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_channel_session_names_its_frame_generation_and_upscaler() {
        let mut cfg = crate::bench::session_record::LaunchCfg::default();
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
}
