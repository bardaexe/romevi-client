// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Applying findings: the known problems of a session, the advice they decide, and running the
//! fixes.

use crate::app::job::Job;
use crate::app::run::stage;
use crate::core::dirs::project_data;
use crate::core::dirs::project_state;
use crate::core::dirs::repo_dir;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::fix::diagnose;
use crate::fix::fixers::cache::clear_shader_cache;
use crate::fix::fixers::cache::fix_cache;
use crate::fix::fixers::cache::fix_image_cache;
use crate::fix::fixers::cache::run_cache;
use crate::fix::fixers::disk::fix_disk;
use crate::fix::fixers::disk::free_bytes;
use crate::fix::fixers::game_files::fix_game_files;
use crate::fix::fixers::graphics::fix_commit;
use crate::fix::fixers::graphics::fix_graphics;
use crate::fix::fixers::graphics::fix_graphics_device;
use crate::fix::fixers::graphics::fix_repo_switch;
use crate::fix::fixers::permissions::fix_exec_bit;
use crate::fix::fixers::permissions::fix_permissions;
use crate::fix::fixers::permissions::fix_quarantine;
use crate::fix::fixers::tools::fix_build;
use crate::fix::fixers::tools::fix_tools;
use crate::gamefiles::check::game_files_ok;
use crate::gamefiles::search::drive_connected;
use crate::play::env::check_switches;
use crate::play::native_nvidia::commit_fix_reach;
use crate::play::native_nvidia::starts_native;
use crate::play::plan::project_exe;
use crate::play::plan::Launch;
use crate::play::standalone::runs_without_game;
use crate::projects::Project;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;

/// The game's last output lines read for known problems after it stopped.
const KNOWN_PROBLEM_TAIL_LINES: usize = 400;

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
    project: &Project,
    launch: &mut Launch,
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
            &repo_dir(&project.repo),
            &workspace().join("cache").join("agility"),
            &logger,
        ),
        diagnose::FIX_GAME_FILES => fix_game_files(launch, &logger).inspect(|_| {
            // The window moves the game folder setting to the folder found.
            job.lock()
                .unwrap()
                .set_fixed_game_dir(Some(launch.game_dir.display().to_string()));
        }),
        diagnose::FIX_TOOLS => fix_tools(job, ctx),
        diagnose::FIX_BUILD => fix_build(job, ctx, project, launch),
        diagnose::FIX_CACHE => fix_cache(project, job, &launch.game_dir),
        diagnose::FIX_CLEAR_SHADER_CACHE => clear_shader_cache(project),
        diagnose::FIX_IMAGE_CACHE => {
            fix_image_cache(&run_cache(&project.repo, &launch.game_dir), job)
        }
        diagnose::FIX_PERMISSIONS => fix_permissions(project, &launch.game_dir),
        diagnose::FIX_DISK => fix_disk(project, job, &launch.game_dir),
        diagnose::FIX_GRAPHICS_MEMORY => fix_graphics(job, project, launch, true),
        diagnose::FIX_COMMIT_MEMORY => fix_commit(job, project, launch),
        diagnose::FIX_GRAPHICS_DEVICE => {
            let larp =
                crate::play::profile::for_program(exe).is_some_and(|profile| profile.id == "larp");
            fix_graphics_device(job, project, launch, larp)
        }
        diagnose::FIX_DRIVER_PAGE => open_driver_page(launch.gpu_vendor),
        diagnose::FIX_REPO_SWITCH => fix_repo_switch(job, project, launch, finding.data.as_deref()),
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

/// Checks `project` for every known problem, runs each fix that `all` allows and checks the result.
pub(crate) fn run_fixes(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    launch: &mut Launch,
    all: bool,
) -> Result<(), String> {
    let exe = project_exe(project)?;
    let workspace_dir = workspace();
    let data = project_data(&project.repo);
    let cache = run_cache(&project.repo, &launch.game_dir);
    let last_log = job.lock().unwrap().state.last_log.clone();
    let check = diagnose::Check {
        exe: &exe,
        game_dir: &launch.game_dir,
        repo_dir: &repo_dir(&project.repo),
        data: &data,
        cache: &cache,
        last_log: &last_log,
        switches: &check_switches(launch, starts_native(&exe, launch)),
        installed: true,
        game_ok: game_files_ok(&launch.game_dir),
        unplugged: !drive_connected(&launch.game_dir),
        slow: all,
        free_bytes: all.then(|| free_bytes(&workspace_dir)).flatten(),
        gpu: launch.gpu_vendor,
        hardware: Some(&launch.hardware),
        commit_fix: if last_log.is_empty() {
            diagnose::CommitFix::default()
        } else {
            commit_fix_reach(project, launch)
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
    let without_game = runs_without_game(project, launch);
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
            || (project.runs_standalone()
                && finding.fix == Some(diagnose::FIX_AGILITY)
                && !diagnose::exe_names_agility(&exe))
        {
            continue;
        }
        tried += 1;
        match apply_finding(job, ctx, project, launch, &exe, finding) {
            Ok(Some(done)) => {
                let mut locked_job = job.lock().unwrap();
                locked_job
                    .state
                    .log
                    .push(format!("Fixed and checked: {done}"));
                if let (Some(telemetry), Some(id)) =
                    (locked_job.play.telemetry.as_mut(), finding.fix)
                {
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
    project: &Project,
    launch: &mut Launch,
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Checking every known problem"));
    if project_exe(project).is_err() {
        let done = fix_build(job, ctx, project, launch)?;
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Fixed and checked: {done}"));
    }
    run_fixes(job, ctx, project, launch, true)
}

/// After the game stopped badly, names the known problems in its output and keeps those
/// lines for the next start, even across a launcher restart. Nothing is restarted: a fix
/// that can be repaired runs before the next Play.
pub(crate) fn report_known_problems(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    launch: &Launch,
    ended: &str,
) {
    let mut locked_job = job.lock().unwrap();
    let mut lines = known_problem_lines(&locked_job);
    // How the game ended, as its exit code can be the only sign of the cause: a game that
    // lost its graphics device may exit with 0x887a0005 without printing it (#400).
    lines.push(ended.to_string());
    let data = project_state(&project.repo);
    let kept = std::fs::create_dir_all(&data)
        .and_then(|_| std::fs::write(data.join("last-run.txt"), lines.join("\n")));
    if let Err(error) = kept {
        locked_job
            .state
            .log
            .push(format!("Could not keep the last output: {error}"));
    }
    let context = diagnose::LogContext {
        script_switches: launch.script_switches,
        agility_in_place: project_exe(project)
            .is_ok_and(|exe| diagnose::agility_ready(&exe, &repo_dir(&project.repo))),
        commit_fix: commit_fix_reach(project, launch),
        larp: project_exe(project).is_ok_and(|exe| {
            crate::play::profile::for_program(&exe).is_some_and(|profile| profile.id == "larp")
        }),
        nvidia: launch
            .hardware
            .gpus
            .iter()
            .any(|(vendor, _)| *vendor == Some("nvidia")),
    };
    for finding in diagnose::from_log_in(&lines, context) {
        locked_job.state.log.push(found_in_output_line(&finding));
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

/// The output read for known problems after the game stopped: the lines that named one
/// earlier in the session (telemetry keeps them), then the last 400. A cause that scrolled
/// out of the last lines still decides the advice and the fix, as it does the session's
/// telemetry (#328: Windows' commit ran short long before the end, and only the card's
/// memory fix was offered).
pub(crate) fn known_problem_lines(job: &Job) -> Vec<String> {
    let tail: Vec<String> = job
        .state
        .log
        .iter()
        .rev()
        .take(KNOWN_PROBLEM_TAIL_LINES)
        .rev()
        .cloned()
        .collect();
    let mut lines: Vec<String> = job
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
mod tests {
    use super::*;

    #[test]
    fn only_a_quick_fix_is_repaired_before_the_next_play() {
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

    #[test]
    fn the_whole_sessions_known_problems_decide_the_advice() {
        // #328: Windows' commit ran short early; the end shows only a refusal and the lost device.
        let early = "WARN victory_gpu::memguard: allocation found 112 MB left to commit (RAM and page file) size=268435456".to_string();
        let mut job = Job {
            play: crate::play::PlaySession {
                telemetry: Some(crate::bench::telemetry::Observer::new(
                    crate::bench::telemetry::Context::default(),
                )),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut log = vec![early.clone()];
        log.extend((0..500).map(|number| format!("INFO title: streaming {number}")));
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
}
