// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The warm-up before Play: shaders and pipelines prepared ahead, the build's help and
//! replacements, and the cache it fills.

use crate::app::job::Job;
use crate::app::run::run_stoppable;
use crate::app::run::run_with;
use crate::app::run::stage;
use crate::build::output::cargo_workspace;
use crate::build::output::place_build_outputs;
use crate::core::dirs::repo_dir;
use crate::core::dirs::target_dir;
use crate::core::notify::Ctx;
use crate::fix::cache::run_cache;
use crate::gamefiles::EXE_NAME;
use crate::platform::hide_window;
use crate::play::env::victory_env;
use crate::play::plan::project_exe;
use crate::play::plan::runnable;
use crate::play::plan::Launch;
use crate::projects::installed::built_file;
use crate::projects::Project;
use crate::release;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::Mutex;
/// The game files `victory translate --cache` reads shaders from (those that exist are passed).
pub(crate) const WARM_FILES: &[&str] = &[
    "shaders.rpf",
    EXE_NAME,
    "XboxBvhBuilder.dll",
    "amd_fidelityfx_upscaler_xbox.dll",
];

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
    pub(crate) fn explain(&self) -> String {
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
mod tests {
    use super::*;

    #[test]
    fn pipeline_warm_up_creates_the_configured_cache_on_first_use() {
        let root =
            std::env::temp_dir().join(format!("romevi-pipeline-cache-{}", std::process::id()));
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

    #[test]
    fn a_failed_warm_up_is_logged_with_one_full_stop() {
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

    #[test]
    fn pipelines_are_made_ahead_only_after_runs_wrote_new_ones() {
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
}
