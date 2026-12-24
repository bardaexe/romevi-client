// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixes of the graphics: a repo's switch, lower settings after a lost device, and the commit
//! fix.

use crate::app::job::Job;
#[cfg(test)]
use crate::play::plan::test_launch;
use crate::play::plan::Launch;
#[cfg(test)]
use crate::projects::model::test_project;
use crate::projects::Project;
use crate::settings::MemorySaver;
use crate::settings::OutputResolution;
use std::sync::Arc;
use std::sync::Mutex;

/// The lowest render scale the fixes set (a quarter of the output).
const MIN_RENDER_SCALE: f32 = 0.25;
/// How much a lost device's fix lowers the render scale by.
const RENDER_SCALE_STEP: f32 = 0.15;
/// The tallest output (in pixels) kept by the memory fix; a taller one becomes 1080p.
const MEMORY_FIX_MAX_HEIGHT: u32 = 1080;
/// Video memory (GB) under which larp's Lower stream budget helps a lost device.
const STREAM_BUDGET_BELOW_VRAM_GB: f64 = 11.0;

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
    project: &Project,
    launch: &mut Launch,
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
    launch.extra = merge_switches(&launch.extra, &pairs);
    let mut added = Vec::new();
    for (name, value) in &pairs {
        let wanted = format!("{name}={value}");
        if !launch.extra.lines().any(|line| line.trim() == wanted) {
            return Err(format!("{wanted} did not stay in the launch switches."));
        }
        added.push(wanted);
    }
    {
        let mut job = job.lock().unwrap();
        match job.adjusted_switches_mut() {
            Some((repo, pending)) if repo == &project.repo => {
                for (name, value) in &pairs {
                    if let Some(slot) = pending.iter_mut().find(|(have, _)| have == name) {
                        slot.1 = value.clone();
                    } else {
                        pending.push((name.clone(), value.clone()));
                    }
                }
            }
            _ => job.set_adjusted_switches(Some((project.repo.clone(), pairs.clone()))),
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
    project: &Project,
    launch: &mut Launch,
    memory: bool,
) -> Result<String, String> {
    let before = launch.graphics;
    let mut graphics = before;
    if memory {
        graphics.render_scale = graphics.render_scale.min(MIN_RENDER_SCALE);
        if graphics
            .output
            .height()
            .is_some_and(|height| height > MEMORY_FIX_MAX_HEIGHT)
        {
            graphics.output = OutputResolution::P1080;
        }
        // The memory saver gives idle memory back sooner: what out-of-memory crashes need.
        graphics.memory = graphics.memory.max(MemorySaver::Light);
    } else {
        graphics.render_scale = (graphics.render_scale - RENDER_SCALE_STEP).max(MIN_RENDER_SCALE);
    }
    graphics.fix_8gb = true;
    graphics.series_s = true;
    if graphics == before {
        return Ok(format!(
            "The settings were already safe (render scale {:.2}).",
            graphics.render_scale
        ));
    }
    if graphics.render_scale > before.render_scale || !graphics.fix_8gb || !graphics.series_s {
        return Err("The lowered settings did not pass the check.".into());
    }
    launch.graphics = graphics;
    launch.series_s = graphics.series_s;
    launch.scale = graphics.render_scale;
    launch.output = graphics.output;
    if !launch.extra.contains("VICTORY_TEXTURE_DROP_MIPS") {
        launch
            .extra
            .push_str("\nVICTORY_TEXTURE_DROP_MIPS=2\nVICTORY_NULL_COLOR=grey");
    }
    if graphics.memory != before.memory {
        // This run's switches were made from the old level: add the new one's (later lines win).
        launch.extra.push_str(&graphics.memory.lines());
    }
    job.lock()
        .unwrap()
        .set_adjusted_graphics(Some((project.repo.clone(), graphics)));
    Ok(format!(
        "Render scale {:.2} -> {:.2}, Series S, texture fix on, output {:?}, memory saver {:?}; saved for the next Play.",
        before.render_scale, graphics.render_scale, graphics.output, graphics.memory
    ))
}

/// The graphics device was lost: [`fix_graphics`]'s lighter step, and on larp with a card of
/// 10 GB of video memory or less (`vram_gb` under 11, the launcher's 2500 MB step), larp's
/// Lower stream budget too. larp's guide for 0x887A0005: "AMD / Low VRAM: Use series-s.cmd,
/// lower stream_budget, delete Larp\cache" (larpcity/larp, docs/troubleshooting-and-crashes.md,
/// section 1); its profile takes neither the render scale nor the texture switches (#448).
pub(crate) fn fix_graphics_device(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    launch: &mut Launch,
    launch_profile: bool,
) -> Result<String, String> {
    let done = fix_graphics(job, project, launch, false)?;
    if !lower_stream_budget_helps(launch_profile, launch.vram_gb)
        || launch.graphics.runtime.stream_budget
    {
        return Ok(done);
    }
    let mut graphics = launch.graphics;
    graphics.runtime.stream_budget = true;
    launch.graphics = graphics;
    job.lock()
        .unwrap()
        .set_adjusted_graphics(Some((project.repo.clone(), graphics)));
    Ok(format!(
        "{done} larp's Lower stream budget on; saved for the next Play."
    ))
}

/// Whether the device fix turns on larp's Lower stream budget: larp, and a card known to have
/// less than 11 GB of video memory.
pub(crate) fn lower_stream_budget_helps(launch_profile: bool, vram_gb: Option<f64>) -> bool {
    launch_profile && vram_gb.is_some_and(|vram| vram > 0.0 && vram < STREAM_BUDGET_BELOW_VRAM_GB)
}

/// Windows' commit (RAM and page file) ran out: Series S and the memory saver, which ask
/// Windows for less. The render scale, output and texture fix stay: they are for the card's
/// memory, which had room. The page file is the player's to change (the finding says how).
pub(crate) fn fix_commit(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    launch: &mut Launch,
) -> Result<String, String> {
    let before = launch.graphics;
    let mut graphics = before;
    graphics.series_s = true;
    graphics.memory = graphics.memory.max(MemorySaver::Light);
    if graphics == before {
        return Ok(format!(
            "The settings were already light (Series S, memory saver {:?}).",
            graphics.memory
        ));
    }
    launch.graphics = graphics;
    launch.series_s = graphics.series_s;
    if graphics.memory != before.memory {
        // This run's switches were made from the old level: add the new one's (later lines win).
        launch.extra.push_str(&graphics.memory.lines());
    }
    job.lock()
        .unwrap()
        .set_adjusted_graphics(Some((project.repo.clone(), graphics)));
    Ok(format!(
        "Series S, memory saver {:?}; render scale {:.2} and output {:?} kept; saved for the next Play.",
        graphics.memory, graphics.render_scale, graphics.output
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn an_out_of_memory_fix_lowers_and_records_the_settings() {
        let job = Arc::new(Mutex::new(Job::default()));
        let project = test_project();
        let mut launch = test_launch(PathBuf::from("x"));
        launch.graphics.series_s = false;
        launch.graphics.fix_8gb = false;
        launch.graphics.render_scale = 0.75;
        launch.graphics.output = OutputResolution::P2160;
        launch.series_s = false;
        launch.scale = 0.75;
        launch.output = OutputResolution::P2160;

        fix_graphics(&job, &project, &mut launch, true).unwrap();
        assert_eq!(launch.graphics.render_scale, 0.25);
        assert!(launch.graphics.fix_8gb && launch.graphics.series_s);
        assert_eq!(launch.graphics.output, OutputResolution::P1080);
        assert!(launch.extra.contains("VICTORY_TEXTURE_DROP_MIPS"));
        let saved = job.lock().unwrap().take_adjusted_graphics();
        assert_eq!(saved.map(|(_, graphics)| graphics.render_scale), Some(0.25));
    }

    #[test]
    fn a_repo_switch_replaces_a_players_value_and_keeps_other_lines() {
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
    fn the_device_fix_lowers_larps_stream_budget_on_a_small_card() {
        assert!(lower_stream_budget_helps(true, Some(8.0)));
        assert!(lower_stream_budget_helps(true, Some(6.0)));
        assert!(!lower_stream_budget_helps(true, Some(12.0)));
        assert!(!lower_stream_budget_helps(true, None));
        assert!(!lower_stream_budget_helps(false, Some(8.0)));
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

    #[test]
    fn the_commit_fix_keeps_the_picture_and_lightens_memory() {
        let job = Arc::new(Mutex::new(Job::default()));
        let mut launch = test_launch(std::env::temp_dir());
        launch.series_s = false;
        launch.graphics.series_s = false;
        launch.graphics.render_scale = 0.75;
        launch.graphics.output = OutputResolution::P1440;
        launch.graphics.memory = MemorySaver::Normal;
        let done = fix_commit(&job, &test_project(), &mut launch).unwrap();
        assert!(done.contains("Series S"), "{done}");
        let graphics = launch.graphics;
        assert!(graphics.series_s && launch.series_s);
        assert_eq!(graphics.memory, MemorySaver::Light);
        assert_eq!(graphics.render_scale, 0.75);
        assert_eq!(graphics.output, OutputResolution::P1440);
        assert!(job.lock().unwrap().adjusted_graphics().is_some());
        // Run again: nothing more to change.
        assert!(fix_commit(&job, &test_project(), &mut launch)
            .unwrap()
            .contains("already"));
    }
}
