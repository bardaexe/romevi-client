// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The session record of a Play: the PC it ran on, the preset it used, how it ended, and what is
//! kept and shared.

use crate::app::Job;
use crate::core::dirs::workspace;
use crate::core::text::project_key;
use crate::play::channel::channel_cfg;
use crate::play::plan::Launch;
use crate::projects::installed::build_identity;
use crate::projects::installed::build_version;
use crate::projects::installed::channel_package;
use crate::projects::Project;
use crate::settings::LaunchPreset;
use crate::settings::MemorySaver;
use std::sync::Arc;
use std::sync::Mutex;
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
    system: Option<&crate::integrations::system::SystemInfo>,
) -> crate::bench::session_record::SessionRecord {
    use crate::integrations::system::Vendor;
    let gpu = system.and_then(|info| crate::integrations::system::main_gpu(&info.gpus));
    crate::bench::session_record::SessionRecord {
        os: std::env::consts::OS.to_owned(),
        osb: system.and_then(|info| info.os_version.clone()),
        gpu: gpu.map(|card| card.name.clone()),
        gvend: crate::bench::vendor_word(gpu.map_or(Vendor::Other, |card| card.vendor)).to_owned(),
        drv: system
            .zip(gpu)
            .and_then(|(info, card)| info.driver_of(&card.name)),
        vram: gpu
            .and_then(|card| card.vram_gb)
            .map(|vram_gb| vram_gb.round() as u32),
        ram: system
            .and_then(|info| info.ram_gb)
            .map(|ram_gb| ram_gb.round() as u32),
        cpu: system.and_then(|info| info.cpu.clone()),
        ..Default::default()
    }
}

/// Ends the Play's session, if the game started: its record is kept with the project's last
/// ones, and returned.
pub(crate) fn finish_session(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    launch: &Launch,
    system: Option<&crate::integrations::system::SystemInfo>,
    preset: Option<&str>,
) -> Option<crate::bench::session_record::SessionRecord> {
    let mut locked_job = job.lock().unwrap();
    let session = locked_job.play.session.take()?;
    let mut cfg =
        crate::bench::session_record::launch_cfg(&crate::bench::session_record::LaunchFacts {
            envs: &locked_job.play.launch_env,
            args: &locked_job.play.launch_args,
            native_menu: locked_job.play.native_menu.as_deref(),
            metalfx: launch.metalfx.is_some(),
            preset,
            memory_saver: Some(memory_saver_name(launch.graphics.memory)),
        });
    // A channel build is set up in its own settings file, not by switches.
    if project.is_channel() {
        let settings = channel_package(&project.repo).and_then(|package| {
            std::fs::read_to_string(crate::game_settings::larp::package_file(&package)).ok()
        });
        channel_cfg(&mut cfg, settings.as_deref(), launch.series_s);
    }
    let run = locked_job
        .process
        .through_runner
        .then(crate::play::runner::current)
        .flatten()
        .map(|runner| runner.kind_word().to_owned());
    let (tel, diag) = locked_job
        .play
        .telemetry
        .take()
        .map(|telemetry| telemetry.finish())
        .unzip();
    let finish = crate::bench::play_stats::Finish {
        stopped_by_player: locked_job.process.stopped,
        through_runner: locked_job.process.through_runner,
        record: crate::bench::session_record::SessionRecord {
            b: build_identity(project),
            bv: build_version(project),
            run,
            cfg,
            tel,
            diag,
            ..record_pc(system)
        },
    };
    drop(locked_job);
    let record = session.finish(finish);
    if let (Some(tel), Some(diag)) = (&record.tel, &record.diag) {
        job.lock()
            .unwrap()
            .state
            .log
            .push(crate::bench::telemetry::Observer::summary(tel, diag));
    }
    Some(record)
}

/// A finished session: kept on this PC with every other (bench.rs `keep`), and for a channel
/// build, sent to the portal's benchmark when the player shares sessions and is signed in. The
/// sending runs apart, so the job ends at once.
pub(crate) fn keep_and_share(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    record: crate::bench::session_record::SessionRecord,
    sharing: bool,
    private: &[String],
) {
    let key = project_key(&project.repo);
    let channel = crate::online::channels::of(&project.repo);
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

pub(crate) fn record_play_spawn(job: &Arc<Mutex<Job>>, project: &Project, pid: u32) {
    let mut job = job.lock().unwrap();
    crate::job::process::started(&mut *job, pid);
    // One Play is one session: a start after the F1 menu's restart adds to it.
    if job.play.begin(|| project_key(&project.repo)) {
        // Discord names only a listed project: a custom one may be a private repository.
        let since = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since_epoch| since_epoch.as_secs());
        crate::integrations::discord::playing(
            (!project.custom).then_some(project.name.as_str()),
            since,
        );
    }
}
