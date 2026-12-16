// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Streamline switches of a start: DLSS, frame generation and the upscaler, and the NVIDIA
//! files they need.

use crate::launcher::Job;
use crate::play::env::extra_sets;
use crate::play::env::f1_menu_switches;
use crate::play::env::rtx_generation;
#[cfg(test)]
use crate::play::plan::test_launch;
use crate::play::plan::Launch;
#[cfg(test)]
use crate::projects::model::test_project;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;
/// The DLSS and frame-generation switches for one run, set the way Neptune's own launcher sets them:
/// the F1 menu's saved choice, only on NVIDIA RTX cards, with NVIDIA's files in `dir`. The player's own
/// Launch options that name these switches win (nothing is set then). Returns the switches and, for the
/// run's log, why any were left off.
pub(crate) fn streamline_switches(
    menu: &[(String, String)],
    extra: &str,
    gpus: &[(Option<&str>, String)],
    windows: bool,
    series_s: bool,
    metalfx: bool,
    dir: &Path,
) -> (Vec<(String, String)>, Vec<String>) {
    let mut notes = Vec::new();
    let names_own = ["VICTORY_STREAMLINE_DIR", "VICTORY_DLSS", "VICTORY_FRAMEGEN"]
        .iter()
        .any(|name| {
            extra
                .lines()
                .any(|line| line.split_once('=').is_some_and(|(k, _)| k.trim() == *name))
        });
    if names_own {
        return (Vec::new(), notes);
    }
    let value = |name: &str| {
        menu.iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    };
    let dlss = value("VICTORY_DLSS") == Some("1");
    let mut frames: u32 = if value("VICTORY_FRAMEGEN") == Some("1") {
        value("VICTORY_FRAMEGEN_X")
            .and_then(|x| x.trim().parse::<u32>().ok())
            .filter(|x| *x >= 2)
            .map_or(1, |x| (x - 1).min(5))
    } else {
        0
    };
    if !dlss && frames == 0 {
        return (Vec::new(), notes);
    }
    let gen = gpus
        .iter()
        .filter(|(vendor, _)| *vendor == Some("nvidia"))
        .map(|(_, name)| rtx_generation(name))
        .max()
        .unwrap_or(0);
    let mut why: Option<String> = None;
    if metalfx {
        // A Mac through a runner: its D3DMetal runs DLSS upscaling on MetalFX, on any Apple GPU.
        if frames > 0 {
            notes.push("frame generation does not run through MetalFX: off".into());
            frames = 0;
        }
        if !dlss {
            why = Some("nothing left to turn on".into());
        }
    } else if !windows {
        why = Some("NVIDIA's files are checked on Windows only".into());
    } else if gen < 20 {
        why = Some("no NVIDIA RTX card found".into());
    } else {
        if frames > 0 && gen < 40 {
            notes.push("frame generation needs an RTX 40 or 50 card: off".into());
            frames = 0;
        }
        if frames > 1 && gen < 50 {
            notes.push("more than 2x needs an RTX 50 card: 2x".into());
            frames = 1;
        }
        let draw_threads = extra_sets(extra, "VICTORY_THIN", "1")
            || extra_sets(extra, "VICTORY_ASYNC_SUBMIT", "1");
        if frames > 0 && !draw_threads {
            notes.push(
                "frame generation needs Extra draw threads (VICTORY_THIN=1 in Launch options): off"
                    .into(),
            );
            frames = 0;
        }
        if frames > 0 && !dlss && !series_s {
            notes.push("frame generation on Series X needs DLSS upscaling as well: off".into());
            frames = 0;
        }
        if frames == 0 && !dlss {
            why = Some("nothing left to turn on".into());
        }
    }
    if why.is_none() {
        let files = crate::streamline::needed(frames > 0, dlss);
        // The player's own folder on a Mac has no Windows signature check behind it: the files must be there.
        why = if metalfx {
            crate::streamline::present(dir, &files)
        } else {
            crate::streamline::missing(dir, &files)
        };
    }
    if let Some(why) = why {
        notes.push(format!("DLSS and frame generation off: {why}"));
        return (Vec::new(), notes);
    }
    let mut env = vec![(
        "VICTORY_STREAMLINE_DIR".to_string(),
        dir.display().to_string(),
    )];
    if frames > 0 {
        env.push(("VICTORY_FRAMEGEN".into(), "1".into()));
        env.push(("VICTORY_FRAMEGEN_FRAMES".into(), frames.to_string()));
        env.push(("VICTORY_FRAMEGEN_X".into(), (frames + 1).to_string()));
    }
    if dlss {
        env.push(("VICTORY_DLSS".into(), "1".into()));
        if let Some(mode) = value("VICTORY_DLSS_MODE") {
            env.push(("VICTORY_DLSS_MODE".into(), mode.to_string()));
        }
    }
    if metalfx {
        notes.push(format!(
            "DLSS upscaling through MetalFX, with the Streamline files in {}; the runner's DLSS setting must be on (in CrossOver: the bottle's DLSS)",
            dir.display()
        ));
        return (env, notes);
    }
    let frame_gen = if frames > 0 {
        format!("{}x", frames + 1)
    } else {
        "off".into()
    };
    notes.push(format!(
        "using NVIDIA's Streamline: DLSS upscaling {}, frame generation {frame_gen}, NVIDIA's files in {}",
        if dlss { "on" } else { "off" },
        dir.display()
    ));
    (env, notes)
}

/// Sets this run's Streamline switches on `c` from the F1 menu's file `menu` (see [`streamline_switches`]),
/// logs why any are off, and returns the names it set so the next start can clear them.
pub(crate) fn set_streamline_switches(
    c: &mut Command,
    job: &Arc<Mutex<Job>>,
    l: &Launch,
    menu: &str,
) -> Vec<String> {
    let dir = l
        .metalfx
        .clone()
        .unwrap_or_else(crate::streamline::default_dir);
    let (mut env, notes) = streamline_switches(
        &f1_menu_switches(menu),
        &l.extra,
        &l.hardware.gpus,
        l.hardware.windows,
        l.series_s,
        l.metalfx.is_some(),
        &dir,
    );
    // The FSR upscaler DLL (Settings › Graphics): only when DLSS upscaling is off, as in Neptune's launcher,
    // and not when the player's own Launch options name it. The runtime does not say when its DLL is
    // missing, so the launcher does.
    let dlss_on = env
        .iter()
        .any(|(name, value)| name == "VICTORY_DLSS" && value == "1")
        || extra_sets(&l.extra, "VICTORY_DLSS", "1");
    let names_fsr = l
        .extra
        .lines()
        .filter_map(|line| line.split_once('='))
        .any(|(k, _)| k.trim() == "VICTORY_FSR_DLL");
    let mut notes = notes;
    if let Some(path) = l.fsr_dll.as_ref() {
        if names_fsr {
            // The player's own line wins.
        } else if dlss_on {
            notes.push("the FSR upscaler DLL is not used while DLSS upscaling is on".into());
        } else if path.is_file() {
            env.push(("VICTORY_FSR_DLL".into(), path.display().to_string()));
        } else {
            notes.push(format!(
                "the upscaler DLL {} is not there: the title's FidelityFX upscaler has no file this run",
                path.display()
            ));
        }
    }
    let mut j = job.lock().unwrap();
    for note in notes {
        j.state.log.push(note);
    }
    drop(j);
    env.into_iter()
        .map(|(name, value)| {
            c.env(&name, value);
            name
        })
        .collect()
}

/// The Streamline folder a build's own `play` is given: its `nvidia-sdk` copy, else the player's
/// checked download in `fetched`.
pub(crate) fn native_streamline_dir(root: &Path, fetched: &Path) -> Option<PathBuf> {
    let own = root.join("nvidia-sdk/Streamline/bin/x64");
    if own.join("sl.interposer.dll").is_file() {
        return Some(own);
    }
    let base = crate::streamline::needed(false, false);
    crate::streamline::missing(fetched, &base)
        .is_none()
        .then(|| fetched.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::env::victory_env;
    use crate::play::native_nvidia::native_nvidia_args;
    use crate::play::native_nvidia::native_nvidia_command;

    #[test]
    fn an_auto_dlss_preset_is_sent_as_the_default_model() {
        // #195: miranda refuses VICTORY_DLSS_PRESET=auto ("not one of default, e, f, j, k, l, m").
        let root = std::env::temp_dir().join(format!("romevi-dlss-preset-{}", std::process::id()));
        let mut launch = test_launch(root.clone());
        launch.extra = "VICTORY_DLSS_PRESET=auto\nVICTORY_AMBIENT=0.6".into();
        let p = test_project();
        let help = "--series-s --res --dlss --set --no-framegen-ready";
        let (args, _) = native_nvidia_args(&launch, help).unwrap();
        let command = native_nvidia_command(&root.join("victory.exe"), &root, &p, &launch, &args);
        let command_args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(command_args
            .iter()
            .any(|a| a == "VICTORY_DLSS_PRESET=default"));
        assert!(!command_args.iter().any(|a| a == "VICTORY_DLSS_PRESET=auto"));
        let mut run = Command::new("victory");
        victory_env(&mut run, &p, &launch);
        let preset = run
            .get_envs()
            .find(|(key, _)| *key == "VICTORY_DLSS_PRESET")
            .and_then(|(_, value)| value)
            .map(|value| value.to_string_lossy().into_owned());
        assert_eq!(preset.as_deref(), Some("default"));
        // A model letter is left as it is.
        launch.extra = "VICTORY_DLSS_PRESET=k".into();
        let mut run = Command::new("victory");
        victory_env(&mut run, &p, &launch);
        assert!(run
            .get_envs()
            .any(|(key, value)| key == "VICTORY_DLSS_PRESET" && value.is_some_and(|v| v == "k")));
    }
}
