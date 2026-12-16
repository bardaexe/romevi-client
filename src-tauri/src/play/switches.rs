// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Streamline switches of a start: DLSS, frame generation and the upscaler, and the NVIDIA
//! files they need.

use crate::app::job::Job;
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

/// The lowest F1 menu multiplier that generates frames (2x).
const LOWEST_MULTIPLIER: u32 = 2;
/// The most generated frames per rendered one the runtime takes (6x).
const MOST_GENERATED_FRAMES: u32 = 5;
/// The first RTX generation (the 20 series).
const FIRST_RTX: u32 = 20;
/// The first RTX generation with frame generation (the 40 series).
const FRAME_GENERATION_RTX: u32 = 40;
/// The first RTX generation with more than one generated frame (the 50 series).
const MULTI_FRAME_RTX: u32 = 50;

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
            extra.lines().any(|line| {
                line.split_once('=')
                    .is_some_and(|(key, _)| key.trim() == *name)
            })
        });
    if names_own {
        return (Vec::new(), notes);
    }
    let value = |name: &str| {
        menu.iter()
            .rev()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    let dlss = value("VICTORY_DLSS") == Some("1");
    let mut frames: u32 = if value("VICTORY_FRAMEGEN") == Some("1") {
        value("VICTORY_FRAMEGEN_X")
            .and_then(|multiplier| multiplier.trim().parse::<u32>().ok())
            .filter(|multiplier| *multiplier >= LOWEST_MULTIPLIER)
            .map_or(1, |multiplier| (multiplier - 1).min(MOST_GENERATED_FRAMES))
    } else {
        0
    };
    if !dlss && frames == 0 {
        return (Vec::new(), notes);
    }
    let generation = gpus
        .iter()
        .filter(|(vendor, _)| *vendor == Some("nvidia"))
        .map(|(_, name)| rtx_generation(name))
        .max()
        .unwrap_or(0);
    let mut why = if metalfx {
        fit_through_metalfx(dlss, &mut frames, &mut notes)
    } else if !windows {
        Some("NVIDIA's files are checked on Windows only".into())
    } else if generation < FIRST_RTX {
        Some("no NVIDIA RTX card found".into())
    } else {
        fit_to_rtx(generation, dlss, series_s, extra, &mut frames, &mut notes)
    };
    if why.is_none() {
        let files = crate::play::streamline::needed(frames > 0, dlss);
        // The player's own folder on a Mac has no Windows signature check behind it: the files must be there.
        why = if metalfx {
            crate::play::streamline::present(dir, &files)
        } else {
            crate::play::streamline::missing(dir, &files)
        };
    }
    if let Some(why) = why {
        notes.push(format!("DLSS and frame generation off: {why}"));
        return (Vec::new(), notes);
    }
    let env = streamline_env(dir, dlss, frames, value("VICTORY_DLSS_MODE"));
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

/// Through MetalFX (a Mac through a runner, whose D3DMetal runs DLSS upscaling on any Apple
/// GPU): no frame generation. Why nothing is turned on, if so.
fn fit_through_metalfx(dlss: bool, frames: &mut u32, notes: &mut Vec<String>) -> Option<String> {
    if *frames > 0 {
        notes.push("frame generation does not run through MetalFX: off".into());
        *frames = 0;
    }
    (!dlss).then(|| "nothing left to turn on".into())
}

/// What an RTX card of generation `generation` runs: frame generation from the 40 series, more than
/// 2x from the 50 series, only with Extra draw threads, and on Series X only with DLSS
/// upscaling. Why nothing is turned on, if so.
fn fit_to_rtx(
    generation: u32,
    dlss: bool,
    series_s: bool,
    extra: &str,
    frames: &mut u32,
    notes: &mut Vec<String>,
) -> Option<String> {
    if *frames > 0 && generation < FRAME_GENERATION_RTX {
        notes.push("frame generation needs an RTX 40 or 50 card: off".into());
        *frames = 0;
    }
    if *frames > 1 && generation < MULTI_FRAME_RTX {
        notes.push("more than 2x needs an RTX 50 card: 2x".into());
        *frames = 1;
    }
    let draw_threads =
        extra_sets(extra, "VICTORY_THIN", "1") || extra_sets(extra, "VICTORY_ASYNC_SUBMIT", "1");
    if *frames > 0 && !draw_threads {
        notes.push(
            "frame generation needs Extra draw threads (VICTORY_THIN=1 in Launch options): off"
                .into(),
        );
        *frames = 0;
    }
    if *frames > 0 && !dlss && !series_s {
        notes.push("frame generation on Series X needs DLSS upscaling as well: off".into());
        *frames = 0;
    }
    (*frames == 0 && !dlss).then(|| "nothing left to turn on".into())
}

/// The switches for DLSS upscaling (`mode` from the F1 menu) and `frames` generated frames,
/// with NVIDIA's files in `dir`.
fn streamline_env(
    dir: &Path,
    dlss: bool,
    frames: u32,
    mode: Option<&str>,
) -> Vec<(String, String)> {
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
        if let Some(mode) = mode {
            env.push(("VICTORY_DLSS_MODE".into(), mode.to_string()));
        }
    }
    env
}

/// Sets this run's Streamline switches on `command` from the F1 menu's file `menu` (see [`streamline_switches`]),
/// logs why any are off, and returns the names it set so the next start can clear them.
pub(crate) fn set_streamline_switches(
    command: &mut Command,
    job: &Arc<Mutex<Job>>,
    launch: &Launch,
    menu: &str,
) -> Vec<String> {
    let dir = launch
        .metalfx
        .clone()
        .unwrap_or_else(crate::play::streamline::default_dir);
    let (mut env, notes) = streamline_switches(
        &f1_menu_switches(menu),
        &launch.extra,
        &launch.hardware.gpus,
        launch.hardware.windows,
        launch.series_s,
        launch.metalfx.is_some(),
        &dir,
    );
    // The FSR upscaler DLL (Settings › Graphics): only when DLSS upscaling is off, as in Neptune's launcher,
    // and not when the player's own Launch options name it. The runtime does not say when its DLL is
    // missing, so the launcher does.
    let dlss_on = env
        .iter()
        .any(|(name, value)| name == "VICTORY_DLSS" && value == "1")
        || extra_sets(&launch.extra, "VICTORY_DLSS", "1");
    let names_fsr = launch
        .extra
        .lines()
        .filter_map(|line| line.split_once('='))
        .any(|(key, _)| key.trim() == "VICTORY_FSR_DLL");
    let mut notes = notes;
    if let Some(path) = launch.fsr_dll.as_ref() {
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
    let mut locked_job = job.lock().unwrap();
    for note in notes {
        locked_job.state.log.push(note);
    }
    drop(locked_job);
    env.into_iter()
        .map(|(name, value)| {
            command.env(&name, value);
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
    let base = crate::play::streamline::needed(false, false);
    crate::play::streamline::missing(fetched, &base)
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
        let project = test_project();
        let help = "--series-s --res --dlss --set --no-framegen-ready";
        let (args, _) = native_nvidia_args(&launch, help).unwrap();
        let command =
            native_nvidia_command(&root.join("victory.exe"), &root, &project, &launch, &args);
        let command_args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(command_args
            .iter()
            .any(|a| a == "VICTORY_DLSS_PRESET=default"));
        assert!(!command_args.iter().any(|a| a == "VICTORY_DLSS_PRESET=auto"));
        let mut run = Command::new("victory");
        victory_env(&mut run, &project, &launch);
        let preset = run
            .get_envs()
            .find(|(key, _)| *key == "VICTORY_DLSS_PRESET")
            .and_then(|(_, value)| value)
            .map(|value| value.to_string_lossy().into_owned());
        assert_eq!(preset.as_deref(), Some("default"));
        // A model letter is left as it is.
        launch.extra = "VICTORY_DLSS_PRESET=k".into();
        let mut run = Command::new("victory");
        victory_env(&mut run, &project, &launch);
        assert!(run
            .get_envs()
            .any(|(key, value)| key == "VICTORY_DLSS_PRESET"
                && value.is_some_and(|model| model == "k")));
    }
}

#[cfg(test)]
mod launch_tests {
    use crate::core::text::split_args;
    use crate::play::env::f1_menu_switches;

    #[test]
    fn f1_menu_lines_are_the_switches_that_apply_at_the_next_play() {
        let text = "VICTORY_DLSS=1\nVICTORY_DLSS_MODE=quality\nnot a switch\nvictory_lower=1\nVICTORY_FRAMEGEN_X=2\n";
        assert_eq!(
            f1_menu_switches(text),
            vec![
                ("VICTORY_DLSS".to_string(), "1".to_string()),
                ("VICTORY_DLSS_MODE".to_string(), "quality".to_string()),
                ("VICTORY_FRAMEGEN_X".to_string(), "2".to_string()),
            ]
        );
    }

    #[test]
    fn rtx_generation_reads_the_card_name_as_neptune_does() {
        use crate::play::env::rtx_generation;
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 4060"), 40);
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 5090"), 50);
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 3050 Ti"), 30);
        assert_eq!(rtx_generation("NVIDIA GeForce GTX 1080"), 0);
        assert_eq!(rtx_generation("RTX 4060x"), 0);
        assert_eq!(rtx_generation("AMD Radeon RX 7900 XT"), 0);
    }

    #[test]
    fn streamline_switches_are_set_only_where_neptune_would_set_them() {
        use crate::play::switches::streamline_switches;
        let rtx40 = [(Some("nvidia"), "NVIDIA GeForce RTX 4060".to_string())];
        let menu = |text: &str| f1_menu_switches(text);
        let dir = std::env::temp_dir().join(format!("vl-streamline-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        // DLSS asked, NVIDIA's files not there: off, and the note names the missing file.
        let dlss = menu("VICTORY_DLSS=1\nVICTORY_DLSS_MODE=quality\n");
        let (env, notes) = streamline_switches(&dlss, "", &rtx40, true, true, false, &dir);
        assert!(env.is_empty());
        assert!(
            notes
                .iter()
                .any(|n| n.contains("sl.interposer.dll is not in")),
            "{notes:?}"
        );

        // With the files: DLSS on, with the menu's mode.
        let files = crate::play::streamline::needed(true, true);
        for file in &files {
            std::fs::write(dir.join(file), b"").unwrap();
        }
        crate::play::streamline::record_for_tests(&dir, &files);
        let (env, _) = streamline_switches(&dlss, "", &rtx40, true, true, false, &dir);
        assert!(env.contains(&("VICTORY_DLSS".to_string(), "1".to_string())));
        assert!(env.contains(&("VICTORY_DLSS_MODE".to_string(), "quality".to_string())));
        assert!(env.iter().any(|(name, _)| name == "VICTORY_STREAMLINE_DIR"));
        assert!(!env.iter().any(|(name, _)| name == "VICTORY_FRAMEGEN"));

        // Frame generation needs draw threads; without them it is off.
        let frames = menu("VICTORY_FRAMEGEN=1\nVICTORY_FRAMEGEN_X=3\n");
        let (env, notes) = streamline_switches(&frames, "", &rtx40, true, true, false, &dir);
        assert!(env.is_empty());
        assert!(
            notes.iter().any(|n| n.contains("Extra draw threads")),
            "{notes:?}"
        );

        // With draw threads, an RTX 40 card gets 2x (3x needs RTX 50).
        let (env, notes) =
            streamline_switches(&frames, "VICTORY_THIN=1", &rtx40, true, true, false, &dir);
        assert!(env.contains(&("VICTORY_FRAMEGEN".to_string(), "1".to_string())));
        assert!(env.contains(&("VICTORY_FRAMEGEN_X".to_string(), "2".to_string())));
        assert!(
            notes
                .iter()
                .any(|n| n.contains("more than 2x needs an RTX 50")),
            "{notes:?}"
        );

        // No NVIDIA card, or the player's own Launch options name the switches: nothing is set.
        let amd = [(Some("amd"), "AMD Radeon RX 7900 XT".to_string())];
        let (env, notes) = streamline_switches(&dlss, "", &amd, true, true, false, &dir);
        assert!(env.is_empty());
        assert!(
            notes.iter().any(|n| n.contains("no NVIDIA RTX card")),
            "{notes:?}"
        );
        let (env, _) =
            streamline_switches(&dlss, "VICTORY_DLSS=0", &rtx40, true, true, false, &dir);
        assert!(env.is_empty());

        // The menu's DLSS off and frame generation off: nothing to do, no note.
        let off = menu("VICTORY_DLSS=0\nVICTORY_FRAMEGEN=0\n");
        let (env, notes) = streamline_switches(&off, "", &rtx40, true, true, false, &dir);
        assert!(env.is_empty() && notes.is_empty());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn dlss_runs_through_metalfx_on_a_mac_with_the_players_own_files() {
        use crate::play::switches::streamline_switches;
        let apple = [(Some("apple"), "Apple M5 (Unified Memory)".to_string())];
        let menu = |text: &str| f1_menu_switches(text);
        let dir = std::env::temp_dir().join(format!("vl-metalfx-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dlss = menu("VICTORY_DLSS=1\nVICTORY_DLSS_MODE=balanced\nVICTORY_FRAMEGEN=1\n");

        // Without MetalFX, a Mac gets nothing (NVIDIA's files are checked on Windows only).
        let (env, notes) = streamline_switches(&dlss, "", &apple, false, true, false, &dir);
        assert!(env.is_empty());
        assert!(
            notes.iter().any(|n| n.contains("checked on Windows only")),
            "{notes:?}"
        );

        // With MetalFX but an empty folder: off, and the note names the missing file.
        let (env, notes) = streamline_switches(&dlss, "", &apple, false, true, true, &dir);
        assert!(env.is_empty());
        assert!(notes.iter().any(|n| n.contains("is not in")), "{notes:?}");

        // With the files there (no record needed): DLSS on with the menu's mode; frame generation off.
        for file in crate::play::streamline::needed(false, true) {
            std::fs::write(dir.join(file), b"").unwrap();
        }
        let (env, notes) = streamline_switches(&dlss, "", &apple, false, true, true, &dir);
        assert!(env.contains(&("VICTORY_DLSS".to_string(), "1".to_string())));
        assert!(env.contains(&("VICTORY_DLSS_MODE".to_string(), "balanced".to_string())));
        assert!(!env.iter().any(|(name, _)| name == "VICTORY_FRAMEGEN"));
        assert!(
            notes
                .iter()
                .any(|n| n.contains("frame generation does not run through MetalFX")),
            "{notes:?}"
        );
        assert!(
            notes
                .iter()
                .any(|n| n.contains("through MetalFX, with the Streamline files")),
            "{notes:?}"
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn launch_arguments_split_at_spaces_and_keep_quotes_together() {
        assert_eq!(split_args(""), Vec::<String>::new());
        assert_eq!(split_args("  --strict   "), ["--strict"]);
        assert_eq!(
            split_args("--strict -- -windowed"),
            ["--strict", "--", "-windowed"]
        );
        assert_eq!(
            split_args(r#"-- -name "two words" """#),
            ["--", "-name", "two words", ""]
        );
    }
}
