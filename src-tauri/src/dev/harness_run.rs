// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Developer mode's test harness: one start the way Run in console does it, watched by its
//! scenario, and its verdict.

use crate::app::Job;
use crate::core::dirs::project_data;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::core::text::slug;
use crate::play::plan::Launch;
use crate::play::run::play;
use crate::play::victory::is_victory_fork;
use crate::projects::installed::built_file;
use crate::projects::Project;
use crate::saves;
use std::sync::Arc;
use std::sync::Mutex;
/// The harness run's watch, once the job reached the game's own start ("Playing"): the fixes,
/// shader steps and warm-up before it are not what the scenario judges.
pub(crate) fn harness_of(j: &Job) -> Option<Arc<crate::dev::harness::Live>> {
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
    scenario: &crate::dev::harness::Scenario,
) -> Result<(), String> {
    let fork = p.archive_program().is_some_and(|exe| is_victory_fork(&exe));
    let defaults: &[&str] = if !p.runs_standalone() || fork {
        crate::dev::harness::VICTORY_FAIL_MARKERS
    } else {
        &[]
    };
    let live = Arc::new(crate::dev::harness::Live::new(scenario.clone(), defaults)?);
    for (name, value) in &scenario.env {
        l.extra.push_str(&format!(
            "
{name}={value}"
        ));
    }
    l.args.extend(scenario.args.iter().cloned());
    let data = project_data(&p.repo);
    let crashes = crate::dev::harness::crash_sizes(&data);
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
        crate::dev::harness::crash_growth(&data, &crashes),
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
        crate::dev::harness::Outcome::Pass => Ok(()),
        _ => Err(first.unwrap_or_else(|| "the test harness run did not pass".into())),
    }
}

/// Writes the job's harness verdict to `logs/harness/` and names the file in the log.
pub(crate) fn write_harness_verdict(job: &Arc<Mutex<Job>>, p: &Project, private: &[String]) {
    let mut j = job.lock().unwrap();
    let Some((verdict, file)) = j.dev.harness_verdict.as_mut() else {
        return;
    };
    let line = match crate::dev::harness::write(&workspace(), &slug(&p.repo), verdict, private) {
        Ok(path) => {
            let line = format!("Test harness verdict: {}", path.display());
            *file = Some(path);
            line
        }
        Err(error) => format!("Test harness: the verdict could not be written: {error}"),
    };
    j.state.log.push(line);
}
