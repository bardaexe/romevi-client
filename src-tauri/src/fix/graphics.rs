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
    p: &Project,
    l: &mut Launch,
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
    l.extra = merge_switches(&l.extra, &pairs);
    let mut added = Vec::new();
    for (name, value) in &pairs {
        let wanted = format!("{name}={value}");
        if !l.extra.lines().any(|line| line.trim() == wanted) {
            return Err(format!("{wanted} did not stay in the launch switches."));
        }
        added.push(wanted);
    }
    {
        let mut job = job.lock().unwrap();
        match job.adjusted_switches_mut() {
            Some((repo, pending)) if repo == &p.repo => {
                for (name, value) in &pairs {
                    if let Some(slot) = pending.iter_mut().find(|(have, _)| have == name) {
                        slot.1 = value.clone();
                    } else {
                        pending.push((name.clone(), value.clone()));
                    }
                }
            }
            _ => job.set_adjusted_switches(Some((p.repo.clone(), pairs.clone()))),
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
    p: &Project,
    l: &mut Launch,
    memory: bool,
) -> Result<String, String> {
    let before = l.graphics;
    let mut g = before;
    if memory {
        g.render_scale = g.render_scale.min(0.25);
        if g.output.height().is_some_and(|height| height > 1080) {
            g.output = OutputResolution::P1080;
        }
        // The memory saver gives idle memory back sooner: what out-of-memory crashes need.
        g.memory = g.memory.max(MemorySaver::Light);
    } else {
        g.render_scale = (g.render_scale - 0.15).max(0.25);
    }
    g.fix_8gb = true;
    g.series_s = true;
    if g == before {
        return Ok(format!(
            "The settings were already safe (render scale {:.2}).",
            g.render_scale
        ));
    }
    if g.render_scale > before.render_scale || !g.fix_8gb || !g.series_s {
        return Err("The lowered settings did not pass the check.".into());
    }
    l.graphics = g;
    l.series_s = g.series_s;
    l.scale = g.render_scale;
    l.output = g.output;
    if !l.extra.contains("VICTORY_TEXTURE_DROP_MIPS") {
        l.extra
            .push_str("\nVICTORY_TEXTURE_DROP_MIPS=2\nVICTORY_NULL_COLOR=grey");
    }
    if g.memory != before.memory {
        // This run's switches were made from the old level: add the new one's (later lines win).
        l.extra.push_str(&g.memory.lines());
    }
    job.lock()
        .unwrap()
        .set_adjusted_graphics(Some((p.repo.clone(), g)));
    Ok(format!(
        "Render scale {:.2} -> {:.2}, Series S, texture fix on, output {:?}, memory saver {:?}; saved for the next Play.",
        before.render_scale, g.render_scale, g.output, g.memory
    ))
}

/// The graphics device was lost: [`fix_graphics`]'s lighter step, and on larp with a card of
/// 10 GB of video memory or less (`vram_gb` under 11, the launcher's 2500 MB step), larp's
/// Lower stream budget too. larp's guide for 0x887A0005: "AMD / Low VRAM: Use series-s.cmd,
/// lower stream_budget, delete Larp\cache" (larpcity/larp, docs/troubleshooting-and-crashes.md,
/// section 1); its profile takes neither the render scale nor the texture switches (#448).
pub(crate) fn fix_graphics_device(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &mut Launch,
    larp: bool,
) -> Result<String, String> {
    let done = fix_graphics(job, p, l, false)?;
    if !larp_stream_budget_helps(larp, l.vram_gb) || l.graphics.runtime.stream_budget {
        return Ok(done);
    }
    let mut g = l.graphics;
    g.runtime.stream_budget = true;
    l.graphics = g;
    job.lock()
        .unwrap()
        .set_adjusted_graphics(Some((p.repo.clone(), g)));
    Ok(format!(
        "{done} larp's Lower stream budget on; saved for the next Play."
    ))
}

/// Whether the device fix turns on larp's Lower stream budget: larp, and a card known to have
/// less than 11 GB of video memory.
pub(crate) fn larp_stream_budget_helps(larp: bool, vram_gb: Option<f64>) -> bool {
    larp && vram_gb.is_some_and(|gb| gb > 0.0 && gb < 11.0)
}

/// Windows' commit (RAM and page file) ran out: Series S and the memory saver, which ask
/// Windows for less. The render scale, output and texture fix stay: they are for the card's
/// memory, which had room. The page file is the player's to change (the finding says how).
pub(crate) fn fix_commit(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &mut Launch,
) -> Result<String, String> {
    let before = l.graphics;
    let mut g = before;
    g.series_s = true;
    g.memory = g.memory.max(MemorySaver::Light);
    if g == before {
        return Ok(format!(
            "The settings were already light (Series S, memory saver {:?}).",
            g.memory
        ));
    }
    l.graphics = g;
    l.series_s = g.series_s;
    if g.memory != before.memory {
        // This run's switches were made from the old level: add the new one's (later lines win).
        l.extra.push_str(&g.memory.lines());
    }
    job.lock()
        .unwrap()
        .set_adjusted_graphics(Some((p.repo.clone(), g)));
    Ok(format!(
        "Series S, memory saver {:?}; render scale {:.2} and output {:?} kept; saved for the next Play.",
        g.memory, g.render_scale, g.output
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn an_out_of_memory_fix_lowers_and_records_the_settings() {
        let job = Arc::new(Mutex::new(Job::default()));
        let p = test_project();
        let mut launch = test_launch(PathBuf::from("x"));
        launch.graphics.series_s = false;
        launch.graphics.fix_8gb = false;
        launch.graphics.render_scale = 0.75;
        launch.graphics.output = OutputResolution::P2160;
        launch.series_s = false;
        launch.scale = 0.75;
        launch.output = OutputResolution::P2160;

        fix_graphics(&job, &p, &mut launch, true).unwrap();
        assert_eq!(launch.graphics.render_scale, 0.25);
        assert!(launch.graphics.fix_8gb && launch.graphics.series_s);
        assert_eq!(launch.graphics.output, OutputResolution::P1080);
        assert!(launch.extra.contains("VICTORY_TEXTURE_DROP_MIPS"));
        let saved = job.lock().unwrap().take_adjusted_graphics();
        assert_eq!(saved.map(|(_, g)| g.render_scale), Some(0.25));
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
        assert!(larp_stream_budget_helps(true, Some(8.0)));
        assert!(larp_stream_budget_helps(true, Some(6.0)));
        assert!(!larp_stream_budget_helps(true, Some(12.0)));
        assert!(!larp_stream_budget_helps(true, None));
        assert!(!larp_stream_budget_helps(false, Some(8.0)));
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
        let g = launch.graphics;
        assert!(g.series_s && launch.series_s);
        assert_eq!(g.memory, MemorySaver::Light);
        assert_eq!(g.render_scale, 0.75);
        assert_eq!(g.output, OutputResolution::P1440);
        assert!(job.lock().unwrap().adjusted_graphics().is_some());
        // Run again: nothing more to change.
        assert!(fix_commit(&job, &test_project(), &mut launch)
            .unwrap()
            .contains("already"));
    }
}
