// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Starting a job: the job it uses, what it is told about the launch, and its own thread,
//! which runs the kind's function and then writes its stage, its log and what is installed.

use crate::app::channel_crashes::ChannelCrashes;
use crate::app::jobs::ProjectBuilds;
use crate::app::App;
use crate::app::Job;
use crate::app::Kind;
use crate::build::install::install;
use crate::build::uninstall::rollback;
use crate::build::uninstall::uninstall;
use crate::core::dirs::project_state;
use crate::core::dirs::target_dir;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::core::text::project_key;
use crate::core::text::slug;
use crate::core::text::split_args;
use crate::dev::harness_run::harness_run;
use crate::dev::harness_run::write_harness_verdict;
use crate::dev::DevJob;
use crate::fix::findings::fix_known_problems;
use crate::fix::fixers::cache::clear_shader_cache_job;
use crate::fix::fixers::cache::shader_heap_job;
use crate::play::channel::lay_build_runtimes;
use crate::play::channel::prepare_channel_shaders;
use crate::play::own::open_own_launcher;
use crate::play::plan::Launch;
use crate::play::record::finish_session;
use crate::play::record::keep_and_share;
use crate::play::record::recorded_preset;
use crate::play::reshade::follow_reshade;
use crate::play::run::play;
use crate::play::second_start::wait_for_running_game;
use crate::play::vicemods::keep_modded_saves;
use crate::play::vicemods::restore_launcher_profile;
use crate::play::warm::warm;
use crate::projects::installed::project_installed;
use crate::projects::installed::repo_state;
use crate::projects::installed::RepoState;
use crate::projects::Project;
use crate::saves;
use std::collections::HashMap;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Instant;

/// How many of the last job's log lines a new job of the same project keeps.
const KEPT_LOG_LINES: usize = 800;
impl App {
    pub(crate) fn start(&mut self, ctx: &Ctx, project: Project, kind: Kind) {
        let Some(job) = self.claim_job(&project, &kind) else {
            return;
        };
        let found_exe = self.found_program_of(&project).map(PathBuf::from);
        let updating =
            kind == Kind::Install && (project_installed(&project.repo) || found_exe.is_some());
        let skip_save_io =
            (updating || kind == Kind::Rollback) && !self.settings.saved.save_protection;
        self.reset_job(&job, &project, &kind, skip_save_io);
        // A channel build whose game settings nobody has chosen yet: set up for this PC first.
        if matches!(kind, Kind::Play(_)) {
            if let Some(line) = self.auto_configure(&project) {
                job.lock().unwrap().state.log.push(line);
            }
        }
        let mut launch = self.launch_for(&project, &kind, found_exe);
        let context = self.job_context(ctx, &project);
        std::thread::spawn(move || run_job(&job, &project, &kind, updating, &mut launch, context));
    }

    /// The job a start uses: the project's own for an install, the shared one for the rest;
    /// None while another job holds it.
    fn claim_job(&mut self, project: &Project, kind: &Kind) -> Option<Arc<Mutex<Job>>> {
        if self.jobs.job.lock().unwrap().state.running {
            return None;
        }
        self.jobs.next_generation += 1;
        let job = if *kind == Kind::Install {
            self.jobs
                .builds
                .start(&project.repo, self.jobs.next_generation)?
        } else {
            if self.jobs.builds.running() > 0 {
                return None;
            }
            self.jobs
                .builds
                .0
                .remove(&ProjectBuilds::key(&project.repo));
            self.jobs.job.clone()
        };
        Some(job)
    }

    /// The job as it starts: running, with the last run's output kept beside it.
    fn reset_job(
        &mut self,
        job: &Arc<Mutex<Job>>,
        project: &Project,
        kind: &Kind,
        skip_save_io: bool,
    ) {
        let mut locked = job.lock().unwrap();
        let last: Vec<String> = if locked.state.log.is_empty()
            || locked.state.repo.as_deref() != Some(project.repo.as_str())
        {
            if skip_save_io {
                Vec::new()
            } else {
                // After a restart, the last run's output is read from where the crash saved it.
                std::fs::read_to_string(project_state(&project.repo).join("last-run.txt"))
                    .map(|text| text.lines().map(str::to_owned).collect())
                    .unwrap_or_default()
            }
        } else {
            locked
                .state
                .log
                .iter()
                .rev()
                .take(KEPT_LOG_LINES)
                .rev()
                .cloned()
                .collect()
        };
        *locked = Job {
            state: crate::job::JobState {
                running: true,
                generation: self.jobs.next_generation,
                stage: msg_str!("Starting").into(),
                repo: Some(project.repo.clone()),
                last_log: last,
                automatic: std::mem::take(&mut self.jobs.automatic),
                ..Default::default()
            },
            play: crate::play::PlaySession {
                play_stats: matches!(kind, Kind::Play(_))
                    .then(|| self.settings.saved.play_stats.clone()),
                ..Default::default()
            },
            dev: DevJob {
                dev_run: matches!(kind, Kind::DevRun | Kind::Harness(_)),
                ..Default::default()
            },
            ..Default::default()
        };
    }

    /// What the job is told about the launch, from the settings and this PC.
    fn launch_for(&mut self, project: &Project, kind: &Kind, found_exe: Option<PathBuf>) -> Launch {
        let settings = self
            .settings
            .saved
            .project_launch
            .get(&project_key(&project.repo));
        let (args, extra) = self.settings.saved.launch_overrides(&project.repo);
        let graphics = self.settings.saved.graphics_for(&project.repo);
        let gpu_vendor = self.gpu_vendor();
        Launch {
            save_protection: self.settings.saved.save_protection,
            game_dir: PathBuf::from(&self.settings.saved.game_dir),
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
            script_switches: self.settings.saved.script_switches(&project.repo),
            keep_game_settings: self
                .settings
                .saved
                .project_launch
                .get(&project_key(&project.repo))
                .is_some_and(|launch| launch.keep_game_settings),
            prepare_shaders: settings.is_some_and(|settings| settings.prepare_shaders),
            prepare_pipelines: settings.is_some_and(|settings| settings.prepare_pipelines),
            fullscreen: graphics.fullscreen,
            warm_first: self.settings.saved.warm_before_play,
            pipelines: self.settings.saved.warm_pipelines,
            ingame_bar: self.settings.saved.ingame_bar,
            quit_hotkey: self.settings.saved.quit_hotkey,
            online: crate::play::plan::OnlinePlay {
                pages_strict_handles: !self.settings.saved.pages_strict_handles_off,
                server_assets: self.settings.saved.asset_choice(),
                asset_cache_gb: self.settings.saved.asset_cache_gb(),
                developer: self.settings.saved.developer(),
            },
            vicemods_preset: matches!(kind, Kind::Play(_))
                .then(|| self.vicemods_play_preset(project))
                .flatten(),
            args,
            program_args: settings
                .and_then(|settings| settings.args.as_deref())
                .map(split_args)
                .unwrap_or_default(),
            graphics,
            gpu_vendor,
            hardware: self.hardware(),
            vram_gb: self.settings.saved.spec_vram_gb.or_else(|| {
                self.services
                    .system
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|system| crate::integrations::system::main_gpu(&system.gpus))
                    .and_then(|gpu| gpu.vram_gb)
            }),
            fsr_dll: self.settings.saved.fsr_dll.as_ref().map(PathBuf::from),
            metalfx: {
                crate::play::runner::apply(&self.settings.saved.mac_runner);
                crate::play::runner::metalfx_dir()
            },
            log_history: self.settings.saved.developer() && self.settings.saved.keep_log_history,
            verbose: self.settings.saved.developer() && self.settings.saved.verbose_builds,
            diagnostics: self.settings.saved.developer() && self.settings.saved.diagnostics_builds,
            found_exe,
            server: if matches!(kind, Kind::Play(_)) {
                self.jobs.join.take()
            } else {
                None
            },
            single_player: matches!(kind, Kind::Play(_))
                && std::mem::take(&mut self.jobs.single_player)
                && self.settings.saved.developer(),
        }
    }

    /// What the job's thread needs from the launcher after the kind's work.
    fn job_context(&self, ctx: &Ctx, project: &Project) -> JobContext {
        let settings = self
            .settings
            .saved
            .project_launch
            .get(&project_key(&project.repo));
        let (ctx, repos) = (ctx.clone(), self.library.repos.clone());
        let installed_cache = self.library.installed_cache.clone();
        let system = self.services.system.lock().unwrap().clone();
        let sharing = (self.settings.saved.sharing_sessions(), self.private_text());
        let preset = settings
            .and_then(|settings| settings.selected_preset.as_deref())
            .map(|name| recorded_preset(&self.settings.saved.launch_presets, name));
        // What the saved log must not hold: the folders the player chose, and a local program's.
        let mut chosen = self.settings.saved.chosen_dirs();
        chosen.extend(
            project
                .local_exe
                .as_deref()
                .and_then(|exe| Path::new(exe).parent())
                .map(|dir| dir.to_string_lossy().into_owned()),
        );
        JobContext {
            ctx,
            repos,
            installed_cache,
            system,
            sharing,
            preset,
            chosen,
        }
    }
}

/// What the job's thread needs from the launcher after the kind's work.
struct JobContext {
    ctx: Ctx,
    repos: Arc<Mutex<HashMap<String, RepoState>>>,
    installed_cache: Arc<Mutex<HashMap<String, (Instant, bool)>>>,
    /// The player's PC, for a played session's record.
    system: Option<crate::integrations::system::SystemInfo>,
    /// Whether sessions are shared, and what a shared record must not hold.
    sharing: (bool, Vec<String>),
    /// The launch preset the session used.
    preset: Option<String>,
    /// The folders the saved log must not hold.
    chosen: Vec<String>,
}

/// The job's own thread: the kind's function, then the stage it ends on, its log on disk and
/// what is installed now.
fn run_job(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    kind: &Kind,
    updating: bool,
    launch: &mut Launch,
    context: JobContext,
) {
    // An update, a rollback or a removal replaces the build's folder, where Vice Mods VI's
    // larp loader keeps its saves: they go to the save backups first.
    if (*kind == Kind::Install && updating) || matches!(kind, Kind::Uninstall | Kind::Rollback) {
        keep_modded_saves(job, project);
    }
    let hooks = crate::app::run::download_hooks(job, &context.ctx, *kind == Kind::Install);
    let (result, runtimes) = crate::net::transfer::hooked(hooks, || {
        let result = run_kind(job, project, kind, updating, launch, &context);
        // A ROME VI build's runtimes come with it: laid once its files are in place.
        let runtimes = match result {
            Ok(()) if lays_runtimes(kind) && !job.lock().unwrap().process.stopped => {
                lay_build_runtimes(job, &context.ctx, project)
            }
            _ => Ok(()),
        };
        (result, runtimes)
    });
    // The kinds that start the game (record_play_spawn): Discord is told it ended.
    if matches!(kind, Kind::Play(_) | Kind::DevRun | Kind::Harness(_)) {
        crate::integrations::discord::stopped_playing();
    }
    let runtimes_missing = runtimes.is_err();
    finish_stage(job, project, kind, updating, result.and(runtimes));
    if runtimes_missing {
        runtimes_failed(job);
    }
    write_job_log(job, project, kind, launch, context.chosen.clone());
    refresh_installs(project, kind, &context);
    let automatic_and_away = {
        let mut locked = job.lock().unwrap();
        locked.state.running = false;
        locked.state.automatic && locked.state.away
    };
    context.ctx.request_repaint();
    if automatic_and_away {
        crate::app::auto_check::wait_for_the_portal();
        job.lock().unwrap().state.back = true;
    }
}

/// One function per kind of job.
fn run_kind(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    kind: &Kind,
    updating: bool,
    launch: &mut Launch,
    context: &JobContext,
) -> Result<(), String> {
    let ctx = &context.ctx;
    match kind {
        Kind::Install => install(job, ctx, project, updating, launch)
            .inspect(|()| follow_reshade(job, project))
            .inspect(|()| restore_launcher_profile(project)),
        Kind::Play(choice) => play_and_record(job, project, launch, choice, context),
        Kind::Uninstall => uninstall(job, ctx, project),
        Kind::Warm => warm(job, ctx, project, launch),
        Kind::PrepareShaders => prepare_channel_shaders(job, ctx, project, launch).and_then(|r| r),
        Kind::Fix => fix_known_problems(job, ctx, project, launch),
        Kind::ClearCache => clear_shader_cache_job(job, ctx, project, launch),
        Kind::Rollback => rollback(job, ctx, project, launch.save_protection)
            .inspect(|()| follow_reshade(job, project))
            .inspect(|()| restore_launcher_profile(project)),
        // No finish_session: a developer run is not a played session.
        Kind::DevRun => play(job, ctx, project, launch, &saves::LaunchSave::Continue),
        Kind::Harness(scenario) => harness_run(job, ctx, project, launch, scenario),
        Kind::OwnLauncher => open_own_launcher(job, ctx, project),
        Kind::ShaderHeap => shader_heap_job(job, ctx, project, launch),
    }
}

/// The jobs after which a ROME VI build's runtimes are laid: those that put its files in place
/// (Play lays them itself before the game starts).
fn lays_runtimes(kind: &Kind) -> bool {
    matches!(kind, Kind::Install | Kind::Fix | Kind::Rollback)
}

/// The stage a job ends on when the build's files are in place but its runtimes are not: the
/// error is in the log already.
fn runtimes_failed(job: &Arc<Mutex<Job>>) {
    let mut locked = job.lock().unwrap();
    if !locked.process.stopped {
        locked.state.stage =
            msg_str!("The game's runtimes could not be installed (see the log)").into();
    }
}

/// Play, then the session's record, kept and shared as the player chose.
fn play_and_record(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    launch: &mut Launch,
    choice: &saves::LaunchSave,
    context: &JobContext,
) -> Result<(), String> {
    let crashes = ChannelCrashes::before(project);
    // One game at a time: Play waits while one already runs (and never ends it).
    let result = wait_for_running_game(job, &context.ctx, project)
        .and_then(|()| play(job, &context.ctx, project, launch, choice));
    if let (Err(_), Some(crashes)) = (&result, &crashes) {
        crashes.report(job);
    }
    if let Some(record) = finish_session(
        job,
        project,
        launch,
        context.system.as_ref(),
        context.preset.as_deref(),
    ) {
        keep_and_share(job, project, record, context.sharing.0, &context.sharing.1);
    }
    result
}

/// The stage the job ends on, and its error in the log.
fn finish_stage(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    kind: &Kind,
    updating: bool,
    result: Result<(), String>,
) {
    let mut locked = job.lock().unwrap();
    locked.process.pid = None;
    locked.process.stoppable = false;
    match result {
        _ if locked.process.stopped => locked.state.stage = msg_str!("Stopped").into(),
        Ok(()) => {
            if *kind == Kind::Uninstall && project.archive_exe.is_some() {
                locked.set_removed_archive(Some(project.repo.clone()));
            }
            locked.state.stage = done_stage(kind, updating, project);
        }
        Err(error) => {
            locked.state.failed = true;
            locked.state.stage = if locked.state.automatic && locked.state.away {
                msg_str!("There is no connection: the update goes on by itself when it is back. The installed version plays as before.").into()
            } else {
                failed_stage(kind, updating, &error)
            };
            locked.state.log.push(format!("ERROR: {error}"));
        }
    }
}

/// The stage a job that worked ends on.
fn done_stage(kind: &Kind, updating: bool, project: &Project) -> String {
    match kind {
        Kind::Install if updating => msg_str!("Updated: ready to play").into(),
        Kind::Install => msg_str!("Installed: ready to play").into(),
        Kind::Play(_) => {
            if project.runs_standalone() {
                msg_str!("Program closed").into()
            } else {
                msg_str!("Game closed").into()
            }
        }
        Kind::Uninstall => {
            let kept = crate::build::source::player_files::aside_of(&project.repo);
            if project.is_channel() && kept.is_dir() {
                msg!(
                    "Uninstalled. Your saves are kept in {path}",
                    path = kept.display()
                )
            } else {
                msg_str!("Uninstalled").into()
            }
        }
        Kind::Warm => msg_str!("Shaders warmed up: ready to play").into(),
        Kind::PrepareShaders => msg_str!("Shaders prepared: ready to play").into(),
        Kind::Fix => msg_str!("Checked: everything a known fix covers is in place").into(),
        Kind::Rollback => msg_str!("Restored the previous build: ready to play").into(),
        Kind::ClearCache => msg_str!("Shader cache cleared").into(),
        Kind::DevRun => msg_str!("Developer run ended").into(),
        Kind::Harness(_) => msg_str!("Test harness: passed").into(),
        Kind::OwnLauncher => msg_str!("The project's own launcher is open").into(),
        Kind::ShaderHeap => msg_str!("NVIDIA shader heap set").into(),
    }
}

/// The stage a job that failed with `error` ends on. A start says why right there: a server that does not
/// answer is nothing to look up in a log.
fn failed_stage(kind: &Kind, updating: bool, error: &str) -> String {
    match kind {
        Kind::Play(_) if !error.trim().is_empty() => {
            error.trim().lines().next().unwrap_or_default().to_owned()
        }
        Kind::Install if updating => {
            msg_str!("Update failed: the old version is still installed (see the log)").into()
        }
        Kind::Install => msg_str!("Install failed (see the log)").into(),
        Kind::Warm => msg_str!("Warm-up failed (see the log)").into(),
        Kind::PrepareShaders => msg_str!("Preparing the shaders failed (see the log)").into(),
        Kind::Fix => msg_str!("Fix and verify failed (see the log)").into(),
        Kind::Rollback => msg_str!("Restore failed (see the log)").into(),
        Kind::DevRun => msg_str!("Developer run failed (see the log)").into(),
        Kind::Harness(_) => msg_str!("Test harness: did not pass (see the verdict)").into(),
        Kind::ClearCache => msg_str!("Clearing the shader cache failed (see the log)").into(),
        Kind::OwnLauncher => {
            msg_str!("The project's own launcher could not be opened (see the log)").into()
        }
        Kind::ShaderHeap => msg_str!("Setting the NVIDIA shader heap failed (see the log)").into(),
        _ => msg_str!("Failed").into(),
    }
}

/// The job's output on disk, scrubbed, for `log <repo>` after the window closes.
fn write_job_log(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    kind: &Kind,
    launch: &Launch,
    mut chosen: Vec<String>,
) {
    // The output stays on disk for `log <repo>` after the window closes (logs\<slug>.log).
    let final_stage = job.lock().unwrap().state.stage.clone();
    // The game folder the job used, which a fixer may have moved from the saved one.
    chosen.push(launch.game_dir.to_string_lossy().into_owned());
    let private = crate::fix::report::private_text(&workspace(), chosen);
    // The verdict's file goes in the log too.
    if matches!(kind, Kind::Harness(_)) {
        write_harness_verdict(job, project, &private);
    }
    let output = job.lock().unwrap().state.log.clone();
    crate::job::log::write(
        &workspace(),
        &slug(&project.repo),
        &final_stage,
        &output,
        &private,
        matches!(kind, Kind::Play(_)),
        launch.log_history,
    );
}

/// What is installed, looked at again after a job that changes it.
fn refresh_installs(project: &Project, kind: &Kind, context: &JobContext) {
    if matches!(
        kind,
        Kind::Install | Kind::Uninstall | Kind::Rollback | Kind::OwnLauncher
    ) {
        let state = repo_state(project);
        context
            .repos
            .lock()
            .unwrap()
            .insert(project.repo.clone(), state);
        // The window's short-lived answer from disk is stale now: an uninstall can finish
        // within the two seconds it is kept.
        context
            .installed_cache
            .lock()
            .unwrap()
            .remove(&project.repo);
    } else if matches!(kind, Kind::Play(_)) && project.local_exe.is_none() {
        if let Some(state) = context.repos.lock().unwrap().get_mut(&project.repo) {
            state.activity =
                crate::projects::build_activity::BuildActivity::read(&target_dir(&project.repo));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_that_failed_says_why_and_other_jobs_name_the_log() {
        let silent = "Could not reach the server at 192.0.2.1:46060 (timed out).\nmore";
        let play = Kind::Play(crate::saves::LaunchSave::Continue);
        let said = failed_stage(&play, false, silent);
        assert_eq!(said, silent.lines().next().unwrap());
        assert_eq!(failed_stage(&play, false, " "), "Failed");
        assert!(failed_stage(&Kind::Fix, false, silent).contains("log"));
    }
}
