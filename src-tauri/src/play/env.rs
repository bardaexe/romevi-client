// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The game's environment for a start: the VICTORY_* switches, the F1 menu's file, and the
//! player's switches over the memory saver.

use crate::build::output::detect_launch_env;
use crate::core::dirs::project_data;
use crate::core::dirs::repo_dir;
use crate::core::dirs::target_dir;
use crate::fix::fixers::cache::run_cache;
use crate::fix::start_fixes;
use crate::play::native_nvidia::native_memory_switches;
use crate::play::plan::output_switch;
use crate::play::plan::Launch;
use crate::projects::installed::installed_exe;
use crate::projects::Project;
use std::path::PathBuf;
use std::process::Command;
pub(crate) fn victory_env(command: &mut Command, project: &Project, launch: &Launch) {
    // A ZIP build's program, or one in the repo's own files: its folder and launch scripts.
    let shipped = project.archive_program().or_else(|| {
        crate::build::release::read(&target_dir(&project.repo))
            .filter(|release| release.kind == crate::build::release::Kind::Repo)
            .map(|_| installed_exe(&project.repo))
    });
    if let Some(program) = shipped {
        if let Some(directory) = program.parent() {
            command.current_dir(directory);
            if !launch.use_script_defaults {
                for (key, value) in crate::build::zip::launch_defaults(directory) {
                    command.env(key, value);
                }
                // A fork's own launch .bat (RAZDA4A XEN.bat) carries its tuned settings.
                for (key, value) in crate::build::zip::batch_defaults(directory) {
                    command.env(key, value);
                }
            }
        }
    }
    // The game's folder is always named, so the runtime never has to guess it (the player's own VICTORY_ lines below still win).
    command.env("VICTORY_GAME_DIR", &launch.game_dir);
    // Developer mode: a crash prints its whole backtrace into the log (the player's own lines still win).
    if launch.verbose {
        command.env("RUST_BACKTRACE", "full");
    }
    if !launch.use_script_defaults {
        for (key, value) in detect_launch_env(&repo_dir(&project.repo)) {
            command.env(&key, &value);
        }
    }
    if !launch.keep_game_settings {
        if launch.series_s {
            command.env("VICTORY_OWN_UPSCALER", "1");
            command.env("VICTORY_RENDER_SCALE", format!("{:.2}", launch.scale));
        }
        // Not on Series S: the output-size patch was worked out on Series X, and on a Series S
        // start (victory-amd, RX 9070 XT, #237) the title stopped in its back-buffer setup 0.7 s
        // in with it; with the title's own output it played. Series S keeps the title's size.
        if let Some(size) = output_switch(launch) {
            command.env("VICTORY_OUTPUT", size);
        }
    }
    let data = project_data(&project.repo);
    let _ = std::fs::create_dir_all(&data);
    command.env("VICTORY_DATA_DIR", &data);
    command.env(
        "VICTORY_CACHE_DIR",
        run_cache(&project.repo, &launch.game_dir),
    );
    for line in launch.extra.lines() {
        if let Some((name, value)) = line.split_once('=') {
            let name = name.trim();
            // KLBF Lab's own switches (KLBF_FPS_CAP, KLBF_DSTORAGE_CACHE_MB...) as well as VICTORY_ ones.
            if crate::play::script_preset::has_switch_prefix(name)
                && name != crate::play::script_preset::OWN_STARTER_ONLY
            {
                command.env(name, value.trim());
            }
        }
    }
    // `auto`, from whichever source, is refused by builds that know only `default` and the
    // model letters (#195); it is the default model.
    let preset = command
        .get_envs()
        .find(|(key, _)| *key == "VICTORY_DLSS_PRESET")
        .and_then(|(_, value)| value)
        .map(|value| value.to_string_lossy().into_owned());
    if let Some(fixed) = preset.as_deref().and_then(start_fixes::dlss_preset) {
        command.env("VICTORY_DLSS_PRESET", fixed);
    }
}

/// The F1 menu's file. The game writes it when a choice applies at the next Play; Neptune's own
/// launcher reads it the same way (`%LOCALAPPDATA%\ProjectNeptune\menu.txt`).
pub(crate) fn f1_menu_file() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        // On a Mac the game runs in a runner's bottle or prefix, and keeps the file there.
        .or_else(|| crate::play::runner::current().and_then(|runner| runner.local_app_data()))
        .map(|dir| dir.join("ProjectNeptune").join("menu.txt"))
}

pub(crate) fn f1_menu_text() -> Option<String> {
    std::fs::read_to_string(f1_menu_file()?).ok()
}

/// The `VICTORY_NAME=value` lines of the F1 menu's file, in order.
pub(crate) fn f1_menu_switches(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (name, value) = line.trim().split_once('=')?;
            let valid = name.starts_with("VICTORY_")
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_');
            valid.then(|| (name.to_string(), value.trim().to_string()))
        })
        .collect()
}

/// The RTX generation of a card's name (`NVIDIA GeForce RTX 4060` is 40); 0 when it names none.
pub(crate) fn rtx_generation(name: &str) -> u32 {
    /// RTX generations go in tens (20, 30, 40, 50): the model's first digit times this.
    const GENERATION_STEP: u32 = 10;
    let lower = name.to_ascii_lowercase();
    let Some(at) = lower.find("rtx") else {
        return 0;
    };
    if lower[..at]
        .chars()
        .last()
        .is_some_and(|character| character.is_ascii_alphanumeric())
    {
        return 0;
    }
    let rest = lower[at + "rtx".len()..].trim_start();
    let digits: String = rest
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .collect();
    if rest[digits.len()..]
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_alphanumeric())
    {
        return 0;
    }
    let digits_bytes = digits.as_bytes();
    match digits_bytes {
        [generation @ b'2'..=b'9', b'0', b'5'..=b'9', b'0'] => {
            u32::from(generation - b'0') * GENERATION_STEP
        }
        _ => 0,
    }
}

pub(crate) fn extra_sets(extra: &str, name: &str, value: &str) -> bool {
    extra.lines().any(|line| {
        line.split_once('=')
            .is_some_and(|(key, set)| key.trim() == name && set.trim() == value)
    })
}

/// Whether the player's lines name the switch `name`, with any value.
pub(crate) fn extra_names(extra: &str, name: &str) -> bool {
    extra.lines().any(|line| {
        line.split_once('=')
            .is_some_and(|(key, _)| key.trim() == name)
    })
}

/// The switches a start sends, as the checks read them: the player's and the fixes' lines,
/// and, on a start through `victory play` (`native`), the memory saver's that only that start
/// sends, so advice already in effect is not offered and advice that is not still is.
pub(crate) fn check_switches(launch: &Launch, native: bool) -> String {
    let mut text = launch.extra.clone();
    if native {
        for (key, value) in native_memory_switches(launch.graphics.memory) {
            text.push_str(&format!("\n{key}={value}"));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::native_nvidia::native_nvidia_command;
    use crate::play::native_nvidia::starts_native;
    #[cfg(test)]
    use crate::play::plan::test_launch;
    use crate::play::presets;
    #[cfg(test)]
    use crate::projects::model::test_project;
    use crate::settings::LaunchPreset;
    use crate::settings::MemorySaver;
    use crate::settings::OutputResolution;
    use crate::settings::ProjectLaunch;
    use crate::settings::Saved;

    #[test]
    fn switches_from_the_projects_own_script_are_told_from_the_players() {
        let mut saved = Saved::default();
        let preset = LaunchPreset {
            name: "play".into(),
            args: String::new(),
            switches: Some("VICTORY_ASYNC_SUBMIT=1".into()),
            script_options: Some(crate::play::script_preset::Options::default()),
            projects: Vec::new(),
            repo_script: Some("play".into()),
        };
        let mut launch = ProjectLaunch::default();
        presets::apply_to_profile(
            &mut saved.launch_presets,
            &mut launch,
            "owner/revictory",
            preset,
        )
        .unwrap();
        saved
            .project_launch
            .insert("owner/revictory".into(), launch);
        assert!(saved.script_switches("owner/revictory"));
        assert!(!saved.script_switches("owner/other"));
        // The player changed them: then they are the player's.
        saved
            .project_launch
            .get_mut("owner/revictory")
            .unwrap()
            .switches = Some("VICTORY_ASYNC_SUBMIT=1\nVICTORY_EXPERIMENT=1".into());
        assert!(!saved.script_switches("owner/revictory"));
    }

    #[test]
    fn keeping_the_game_settings_leaves_the_render_variables_unset() {
        let root = std::env::temp_dir().join(format!("vl-keep-f1-{}", std::process::id()));
        let mut launch = test_launch(root.clone());
        launch.series_s = true;
        launch.output = OutputResolution::P1080;
        let project = test_project();
        let names = |launch: &Launch| {
            let mut command = Command::new("victory");
            victory_env(&mut command, &project, launch);
            command
                .get_envs()
                .map(|(key, _)| key.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        assert!(names(&launch)
            .iter()
            .any(|key| key == "VICTORY_RENDER_SCALE"));
        launch.keep_game_settings = true;
        let kept = names(&launch);
        assert!(!kept.iter().any(|key| key == "VICTORY_RENDER_SCALE"
            || key == "VICTORY_OUTPUT"
            || key == "VICTORY_OWN_UPSCALER"));
    }

    #[test]
    fn advice_the_memory_saver_already_sends_is_not_offered() {
        let mut launch = test_launch(std::env::temp_dir());
        launch.graphics.memory = MemorySaver::Light;
        let manifest = crate::fix::known_problems::shipped().unwrap();
        let hardware = crate::fix::known_problems::Hardware {
            gpus: vec![(Some("nvidia"), "NVIDIA GeForce RTX 4060".into())],
            ram_gb: Some(16.0),
            os_build: None,
            windows: true,
        };
        let offered = |switches: &str| {
            crate::fix::known_problems::advice_for(
                &manifest,
                "owner_VIctory-NVIDIA",
                &hardware,
                switches,
            )
            .iter()
            .any(|entry| entry.id == "victory-nvidia-commit-pipeline-workers")
        };
        // Through `victory play` the saver sends it: not offered.
        assert!(!offered(&check_switches(&launch, true)));
        // Through `run` (no native play, or a launch argument it does not take) it is not sent.
        assert!(offered(&check_switches(&launch, false)));
        launch.graphics.memory = MemorySaver::Normal;
        assert!(offered(&check_switches(&launch, true)));
        // A program that is not there has no native play.
        assert!(!starts_native(
            &std::env::temp_dir().join("no-such-victory.exe"),
            &launch
        ));
    }

    #[test]
    fn the_players_value_wins_over_the_memory_saver_also_when_it_is_the_presets() {
        let root =
            std::env::temp_dir().join(format!("romevi-nvidia-preset-{}", std::process::id()));
        std::fs::create_dir_all(root.join("scripts")).unwrap();
        std::fs::write(
            root.join("scripts/play-foxhound.ps1"),
            "$settings = @{
    VICTORY_PIPELINE_WORKERS = '4'
    }",
        )
        .unwrap();
        let mut launch = test_launch(root.clone());
        launch.foxhound_preset = true;
        launch.graphics.memory = MemorySaver::Light;
        launch.extra = "VICTORY_PIPELINE_WORKERS=4".into();
        let command = native_nvidia_command(
            &root.join("victory.exe"),
            &root,
            &test_project(),
            &launch,
            &[],
        );
        let args: Vec<_> = command
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(
            !args.iter().any(|a| a == "VICTORY_PIPELINE_WORKERS=2"),
            "{args:?}"
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
