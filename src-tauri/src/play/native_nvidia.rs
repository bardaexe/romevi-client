// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A build's own NVIDIA play: its arguments, the F1 menu's saved switches, the screen size and
//! the memory switches.

use crate::core::dirs::project_data;
use crate::fix::diagnose;
use crate::fix::fixers::cache::run_cache;
use crate::fix::start_fixes;
use crate::gamefiles::EXE_NAME;
use crate::play::env::extra_names;
use crate::play::env::f1_menu_switches;
use crate::play::plan::project_exe;
use crate::play::plan::Launch;
use crate::play::standalone::standalone_start;
use crate::play::switches::native_streamline_dir;
use crate::play::victory::victory_help;
use crate::projects::Project;
use crate::settings::MemorySaver;
use crate::settings::OutputResolution;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
/// Whether a build's `play --help` is the play command of VIctory-NVIDIA and the forks with its
/// code: the one that applies the F1 menu's `victory-settings.txt` at every start and restarts the
/// game for it. Told from the program itself, so a build from git, a ZIP or one beside the game
/// is played the same way.
pub(crate) fn has_native_play(help: &str) -> bool {
    [
        "--series-s",
        "--res",
        "--dlss",
        "--set",
        "--no-framegen-ready",
    ]
    .into_iter()
    .all(|flag| help.split_whitespace().any(|word| word == flag))
}

/// The `victory play` arguments for this start, and notes for the log. Err: a launch argument
/// `play` does not take, so the start goes through `run`, where the F1 menu's choices do not apply.
pub(crate) fn native_nvidia_args(
    launch: &Launch,
    help: &str,
) -> Result<(Vec<String>, Vec<String>), String> {
    let supports = |flag: &str| help.split_whitespace().any(|word| word == flag);
    let mut notes = Vec::new();
    let mut given: Vec<String> = Vec::new();
    let mut args = launch.args.iter();
    while let Some(arg) = args.next() {
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(flag, value)| (flag, Some(value)));
        // `run`'s console choice, as `play` says it.
        if flag == "--console" {
            let value = inline.map(str::to_owned).or_else(|| args.next().cloned());
            match value.as_deref() {
                Some("series-s") => given.push("--series-s".into()),
                Some("series-x") => {}
                _ => return Err(format!("{arg} names no console")),
            }
            continue;
        }
        if !supports(flag) {
            return Err(format!(
                "the launch argument {flag} is one `play` does not take"
            ));
        }
        given.push(arg.clone());
        match flag {
            "--series-s" | "--no-framegen-ready" | "--framegen-ready" | "--preload"
                if inline.is_none() => {}
            "--res" | "--dlss" | "--framegen" | "--fg-type" | "--fps" | "--set" => {
                if inline.is_none() {
                    match args.next() {
                        Some(value) if !value.starts_with("--") => given.push(value.clone()),
                        _ => return Err(format!("the launch argument {flag} has no value")),
                    }
                }
            }
            _ => {
                return Err(format!(
                    "the launch argument {arg} is one `play` does not take"
                ))
            }
        }
    }
    let has = |flag: &str| given.iter().any(|arg| arg.split('=').next() == Some(flag));
    let mut native = Vec::new();
    if launch.series_s && !has("--series-s") {
        native.push("--series-s".into());
    }
    if !has("--res") {
        // The F1 menu's own picture size wins over this one; it is only the first start's.
        match launch.output {
            OutputResolution::Default | OutputResolution::P1440 => {}
            OutputResolution::P1080 => native.extend(["--res".into(), "1080to1440".into()]),
            OutputResolution::P2160 => native.extend(["--res".into(), "4k".into()]),
            other => notes.push(format!(
                "this build's play has no {other:?} output: it uses its own picture size (F1 menu, else 1440p)"
            )),
        }
    }
    native.extend(given);
    if !extra_names(&launch.extra, "VICTORY_NATIVE_SIZE") {
        if let Some(size) = native_size_for_screen(screen_for_native_size()) {
            notes.push(format!(
                "this screen is not 16:9: the picture is {size} (VICTORY_NATIVE_SIZE), against this build stopping at the start on such screens; set VICTORY_NATIVE_SIZE in Launch options for another size"
            ));
        }
    }
    Ok((native, notes))
}

/// The file the F1 menu of `victory play` saves its choices in: `victory-settings.txt` in
/// `VICTORY_HOME`, else in `%LOCALAPPDATA%\victory` (the runtime's own home).
pub(crate) fn victory_menu_file() -> Option<PathBuf> {
    // Tests never read the player's own file.
    if cfg!(test) {
        return None;
    }
    let home = std::env::var_os("VICTORY_HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("victory"))
        })?;
    Some(home.join("victory-settings.txt"))
}

/// Drops from `switches` every one the F1 menu's file (`menu`) holds, with a value or
/// empty (empty: the player turned it off there).
pub(crate) fn without_f1_saved(switches: &mut std::collections::BTreeMap<&str, &str>, menu: &str) {
    for (name, _) in f1_menu_switches(menu) {
        switches.remove(name.as_str());
    }
}

/// VIctory-NVIDIA v2026.11.29.01 sizes its picture after the main screen's shape
/// (apps/victory/src/native_1440p.rs), and players with a screen that is not 16:9 (21:9, 32:9,
/// 16:10, a scaled laptop) report it stopping with 0x80000003 at +0x247af2d or +0x56a2afd
/// (upstream issues #2055, #2060, #2073), which `VICTORY_NATIVE_SIZE=2560x1440`, the size it
/// had before, avoids. Some(that) for such a screen; None for a 16:9 one (within 1%, the
/// build's own rule) or one that is not known.
/// The main screen, for [`native_size_for_screen`]; none in tests, which never depend on the
/// screen of the machine they run on.
pub(crate) fn screen_for_native_size() -> Option<(u32, u32)> {
    if cfg!(test) {
        None
    } else {
        crate::platform::primary_screen()
    }
}

pub(crate) fn native_size_for_screen(screen: Option<(u32, u32)>) -> Option<&'static str> {
    /// The width parts of the 16:9 shape the build is made for.
    const SHAPE_WIDTH: u64 = 16;
    /// The height parts of that shape.
    const SHAPE_HEIGHT: u64 = 9;
    /// A screen is 16:9 when its shape is within one part in this many (1%).
    const SHAPE_TOLERANCE: u64 = 100;
    let (width, height) = screen?;
    if width == 0 || height == 0 {
        return None;
    }
    let off = (u64::from(width) * SHAPE_HEIGHT).abs_diff(u64::from(height) * SHAPE_WIDTH)
        * SHAPE_TOLERANCE
        > u64::from(height) * SHAPE_WIDTH;
    off.then_some("2560x1440")
}

/// The memory saver on VIctory-NVIDIA (`victory play`). That build sizes its own pools for a
/// PC under 24 GB of RAM and a card of 8 GB or less, so the launcher only adds what its
/// docs/windows-memory.md measured against the crashes the saver is for:
/// - Light and up: two pipeline workers. Each compile asks the driver for commit; a 32 GB PC
///   with 8 workers' worth of compiles reached the Windows commit limit and closed, with two
///   it loaded past that point (the default is up to 8 on a PC with 32 GB or less).
/// - Very light: the VRAM kept for render targets that may come later, lowered from its
///   2,560 MiB (8 GB card) default to 768 MiB and given back once the targets settle (8 s):
///   with the default it was never given back on Series S, where targets stay under 1.5 GiB.
///   Also no title buffers on the card (`VICTORY_CARD_WINDOWS_MB=0`, from 9% of the card's
///   budget, about 630 MiB on an 8 GB card): 8 GB testers saw fewer stalls and distant
///   buildings drawn again once the card was full.
pub(crate) fn native_memory_switches(
    memory: MemorySaver,
) -> &'static [(&'static str, &'static str)] {
    match memory {
        MemorySaver::Normal => &[],
        MemorySaver::Light => &[("VICTORY_PIPELINE_WORKERS", "2")],
        MemorySaver::VeryLight => &[
            ("VICTORY_PIPELINE_WORKERS", "2"),
            ("VICTORY_CARD_ROOM_FOR_TARGETS_MB", "768"),
            ("VICTORY_CARD_ROOM_FOR_TARGETS_SETTLE_MS", "8000"),
            ("VICTORY_CARD_WINDOWS_MB", "0"),
        ],
    }
}

/// Whether a start of `exe` with `launch` goes through the build's own `victory play`, as [`play`]
/// decides it: the build offers it, and `play` takes this start's launch arguments.
pub(crate) fn starts_native(exe: &Path, launch: &Launch) -> bool {
    victory_help(exe, "play")
        .filter(|help| has_native_play(help))
        .is_some_and(|help| native_nvidia_args(launch, &help).is_ok())
}

/// What Fix and verify's commit fix (Series S and the memory saver) reaches when [`play`] starts
/// `project`, so the advice after a crash names only that (#444): another build was told about
/// VIctory-NVIDIA.
pub(crate) fn commit_fix_reach(project: &Project, launch: &Launch) -> diagnose::CommitFix {
    if project.runs_standalone() {
        match standalone_start(project, launch) {
            // Started bare: neither the console nor the switches are given.
            (false, None) => return diagnose::CommitFix::Nothing,
            (false, Some(start_fixes::RunCli::GameDir { console, .. })) => {
                return if console {
                    diagnose::CommitFix::SeriesS
                } else {
                    diagnose::CommitFix::Nothing
                };
            }
            _ => {}
        }
    }
    let Ok(exe) = project_exe(project) else {
        return diagnose::CommitFix::default();
    };
    commit_fix_for(
        &project.repo,
        &exe,
        crate::runtime::profile_of(&exe).is_some(),
        || starts_native(&exe, launch),
    )
}

/// [`commit_fix_reach`] for a program started with VIctory's `run` or `play`, or a launch
/// profile's (`profile`). `native`: whether it goes through VIctory-NVIDIA's own `play`.
pub(crate) fn commit_fix_for(
    repo: &str,
    exe: &Path,
    profile: bool,
    native: impl FnOnce() -> bool,
) -> diagnose::CommitFix {
    let stem = exe
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    // A profile passes only its own prefix's switches (larp: `LARP_`), never the memory saver's.
    if profile {
        return diagnose::CommitFix::SeriesS;
    }
    match crate::mods::vicemods_bridge::runtime_of(repo, exe) {
        contract if crate::runtime::mods::plays_with_mods(contract) => diagnose::CommitFix::SeriesS,
        // ReVIctory reads `VICTORY_PIPELINE_WORKERS` but none of the memory saver's switches,
        // and Vesper only its own `VESPER_` ones (monte-alt/vesper README): both get Series S.
        "revictory" => diagnose::CommitFix::SeriesS,
        _ if stem == "vesper" => diagnose::CommitFix::SeriesS,
        _ if native() => diagnose::CommitFix::VictoryNvidia,
        _ => diagnose::CommitFix::Run,
    }
}

pub(crate) fn native_nvidia_command(
    exe: &Path,
    root: &Path,
    project: &Project,
    launch: &Launch,
    args: &[String],
) -> Command {
    let baseline = if launch.foxhound_preset {
        std::fs::read_to_string(root.join("scripts/play-foxhound.ps1"))
            .ok()
            .and_then(|script| crate::play::script_preset::parse(&script).ok())
            .map(|(switches, _)| switches)
            .unwrap_or_default()
    } else {
        String::new()
    };
    let defaults: std::collections::BTreeMap<_, _> = baseline
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect();
    let mut command = Command::new(exe);
    command
        .current_dir(root)
        .stdin(Stdio::null())
        .arg("play")
        .arg(launch.game_dir.join(EXE_NAME));
    let mut switches = std::collections::BTreeMap::new();
    // Every switch the player's lines name, also one left out below for equalling the preset's.
    let mut named = std::collections::BTreeSet::new();
    let fullscreen = if launch.fullscreen { "1" } else { "0" };
    switches.insert("VICTORY_FULLSCREEN", fullscreen);
    for (key, value) in launch.extra.lines().filter_map(|line| line.split_once('=')) {
        let (key, value) = (key.trim(), value.trim());
        if key.starts_with("VICTORY_")
            && !matches!(
                key,
                "VICTORY_GAME_DIR" | "VICTORY_CACHE_DIR" | "VICTORY_DATA_DIR"
            )
            && !key.starts_with("VICTORY_MENU_")
        {
            named.insert(key);
            let value = if key == "VICTORY_DLSS_PRESET" {
                start_fixes::dlss_preset(value).unwrap_or(value)
            } else {
                value
            };
            if defaults.get(key).copied() == Some(value) {
                switches.remove(key);
            } else {
                switches.insert(key, value);
            }
        }
    }
    // The memory saver's own switches are mostly KLBF Lab's, which this build does not read.
    // These are the ones it does read for the same need; a player's own value wins.
    for (key, value) in native_memory_switches(launch.graphics.memory) {
        if !named.contains(key) {
            switches.insert(key, value);
        }
    }
    if !named.contains("VICTORY_NATIVE_SIZE") {
        if let Some(size) = native_size_for_screen(screen_for_native_size()) {
            switches.insert("VICTORY_NATIVE_SIZE", size);
        }
    }
    // `victory play` puts `--set` over what the F1 menu saved, so a switch the player
    // chose in F1 would be undone at every start: those are left to the menu.
    let saved = victory_menu_file()
        .and_then(|file| std::fs::read_to_string(file).ok())
        .unwrap_or_default();
    without_f1_saved(&mut switches, &saved);
    // A DLSS model the menu of another build saved as `auto`, which this one refuses (#195).
    let saved_auto = f1_menu_switches(&saved)
        .iter()
        .rev()
        .find(|(name, _)| name == "VICTORY_DLSS_PRESET")
        .is_some_and(|(_, value)| start_fixes::dlss_preset(value).is_some());
    if saved_auto && !named.contains("VICTORY_DLSS_PRESET") {
        switches.insert("VICTORY_DLSS_PRESET", "default");
    }
    let data = project_data(&project.repo);
    let cache = run_cache(&project.repo, &launch.game_dir);
    command
        .env("VICTORY_GAME_DIR", &launch.game_dir)
        .env("VICTORY_DATA_DIR", data)
        .env("VICTORY_CACHE_DIR", cache);
    // NVIDIA's files: the build's own copy, else the ones the player got with "Get NVIDIA's
    // files" (checked as NVIDIA's). Without either the build says frame generation is off.
    if std::env::var_os("VICTORY_STREAMLINE_DIR").is_none() {
        if let Some(dir) = native_streamline_dir(root, &crate::play::streamline::default_dir()) {
            command.env("VICTORY_STREAMLINE_DIR", dir);
        }
    }
    for (key, value) in switches {
        command.arg("--set").arg(format!("{key}={value}"));
    }
    command.args(args);
    command
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::dirs::project_cache;
    #[cfg(test)]
    use crate::play::plan::test_launch;
    #[cfg(test)]
    use crate::projects::model::test_project;

    #[test]
    fn switches_saved_in_f1_are_left_to_the_menu() {
        let mut switches: std::collections::BTreeMap<&str, &str> = [
            ("VICTORY_RELAY", "2"),
            ("VICTORY_AMBIENT_SPECULAR", "1"),
            ("VICTORY_CARD_CPU_HEAP", "1"),
            ("VICTORY_FULLSCREEN", "1"),
        ]
        .into_iter()
        .collect();
        let menu = "# Saved by the F1 menu
    VICTORY_RELAY=0
    VICTORY_AMBIENT_SPECULAR=
    VICTORY_FULLSCREEN=1
    not a switch
    ";
        without_f1_saved(&mut switches, menu);
        assert_eq!(
            switches.into_iter().collect::<Vec<_>>(),
            vec![("VICTORY_CARD_CPU_HEAP", "1")]
        );
    }

    #[test]
    fn a_screen_that_is_not_16_9_gets_the_old_picture_size() {
        for screen in [(2560, 1440), (1920, 1080), (3840, 2160), (1366, 768)] {
            assert_eq!(native_size_for_screen(Some(screen)), None, "{screen:?}");
        }
        for screen in [
            (3440, 1440),
            (5120, 1440),
            (2560, 1600),
            (1920, 1200),
            (1280, 800),
        ] {
            assert_eq!(
                native_size_for_screen(Some(screen)),
                Some("2560x1440"),
                "{screen:?}"
            );
        }
        assert_eq!(native_size_for_screen(None), None);
    }

    #[test]
    fn memory_saver_on_native_play_sends_switches_the_build_reads() {
        let root =
            std::env::temp_dir().join(format!("romevi-nvidia-memory-{}", std::process::id()));
        let mut launch = test_launch(root.clone());
        let set = |launch: &Launch| -> Vec<String> {
            let command = native_nvidia_command(
                &root.join("victory.exe"),
                &root,
                &test_project(),
                launch,
                &[],
            );
            command
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .filter(|arg| arg.starts_with("VICTORY_"))
                .collect()
        };
        launch.graphics.memory = MemorySaver::Normal;
        assert!(!set(&launch)
            .iter()
            .any(|a| a.starts_with("VICTORY_PIPELINE_WORKERS")));
        launch.graphics.memory = MemorySaver::Light;
        let light = set(&launch);
        assert!(light.contains(&"VICTORY_PIPELINE_WORKERS=2".to_string()));
        assert!(!light
            .iter()
            .any(|a| a.starts_with("VICTORY_CARD_ROOM_FOR_TARGETS")));
        launch.graphics.memory = MemorySaver::VeryLight;
        let very = set(&launch);
        assert!(very.contains(&"VICTORY_CARD_ROOM_FOR_TARGETS_MB=768".to_string()));
        assert!(very.contains(&"VICTORY_CARD_WINDOWS_MB=0".to_string()));
        // The player's own value wins.
        launch.extra = "VICTORY_PIPELINE_WORKERS=4".into();
        let own = set(&launch);
        assert!(own.contains(&"VICTORY_PIPELINE_WORKERS=4".to_string()));
        assert!(!own.contains(&"VICTORY_PIPELINE_WORKERS=2".to_string()));
    }

    #[test]
    fn the_commit_fix_is_told_per_runtime() {
        use diagnose::CommitFix;
        let reach = |repo: &str, exe: &str, profile: bool, native: bool| {
            commit_fix_for(repo, Path::new(exe), profile, || native)
        };
        assert_eq!(
            reach("x/VIctory-NVIDIA", "C:/t/victory.exe", false, true),
            CommitFix::VictoryNvidia
        );
        assert_eq!(
            reach("x/VIctory-LITE", "C:/t/victory.exe", false, false),
            CommitFix::Run
        );
        assert_eq!(
            reach("larpcity/larp", "C:/t/larp.exe", true, false),
            CommitFix::SeriesS
        );
        assert_eq!(
            reach("ReTerryDavis/ReVIctory", "C:/t/victory.exe", false, false),
            CommitFix::SeriesS
        );
        assert_eq!(
            reach("monte-alt/vesper", "C:/t/vesper.exe", false, false),
            CommitFix::SeriesS
        );
    }

    #[test]
    fn a_cache_inside_the_game_folder_is_not_given_to_the_build() {
        // #244: the workspace inside the game folder; the build refuses such a cache.
        let inside = project_cache("owner/test");
        let game = inside.parent().unwrap().parent().unwrap().to_path_buf();
        let cache = run_cache("owner/test", &game);
        assert!(!cache.starts_with(&game), "{}", cache.display());
        let elsewhere = PathBuf::from("Z:/nowhere/game");
        assert_eq!(
            run_cache("owner/test", &elsewhere),
            project_cache("owner/test")
        );
    }

    #[test]
    fn native_play_is_given_the_players_nvidia_files_when_the_build_has_none() {
        let root = std::env::temp_dir().join(format!("romevi-native-sl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let build = root.join("build");
        let fetched = root.join("streamline");
        std::fs::create_dir_all(&build).unwrap();
        // Nothing anywhere: nothing is given.
        assert_eq!(native_streamline_dir(&build, &fetched), None);
        // The player's checked download.
        std::fs::create_dir_all(&fetched).unwrap();
        for file in crate::play::streamline::needed(false, false) {
            std::fs::write(fetched.join(file), file).unwrap();
        }
        assert_eq!(
            native_streamline_dir(&build, &fetched),
            None,
            "not checked yet"
        );
        crate::play::streamline::record_for_tests(
            &fetched,
            &crate::play::streamline::needed(false, false),
        );
        assert_eq!(
            native_streamline_dir(&build, &fetched),
            Some(fetched.clone())
        );
        // The build's own copy wins.
        let own = build.join("nvidia-sdk/Streamline/bin/x64");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("sl.interposer.dll"), b"x").unwrap();
        assert_eq!(native_streamline_dir(&build, &fetched), Some(own));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn native_nvidia_play_keeps_f1_defaults_and_passes_profile_overrides() {
        let root = std::env::temp_dir().join(format!("romevi-nvidia-play-{}", std::process::id()));
        std::fs::create_dir_all(root.join("scripts")).unwrap();
        let script = root.join("scripts/play-foxhound.ps1");
        std::fs::write(&script, "$settings = @{\nVICTORY_DLSS = 'quality'\n}").unwrap();
        let mut launch = test_launch(root.clone());
        launch.foxhound_preset = true;
        launch.extra = "VICTORY_DLSS=quality\nVICTORY_AMBIENT=0.6".into();
        let help = "--series-s --res --dlss --set --no-framegen-ready";
        assert!(has_native_play(help) && !has_native_play("--series-s --res"));
        let (args, _) = native_nvidia_args(&launch, help).unwrap();
        let command = native_nvidia_command(
            &root.join("victory.exe"),
            &root,
            &test_project(),
            &launch,
            &args,
        );
        let command_args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy())
            .collect();
        assert_eq!(command_args[0], "play");
        assert!(command_args.iter().any(|arg| arg == "--series-s"));
        assert!(command_args.iter().any(|arg| arg == "VICTORY_AMBIENT=0.6"));
        assert!(!command_args
            .iter()
            .any(|arg| arg.starts_with("VICTORY_DLSS=")));
        launch.args = vec!["--strict".into()];
        assert!(native_nvidia_args(&launch, help)
            .unwrap_err()
            .contains("--strict"));
        // `run`'s console flag is said the `play` way, and no output refuses `play`.
        launch.series_s = false;
        launch.args = vec!["--console".into(), "series-s".into()];
        for output in [
            OutputResolution::P720,
            OutputResolution::P936,
            OutputResolution::Screen,
        ] {
            launch.output = output;
            let (args, notes) = native_nvidia_args(&launch, help).unwrap();
            assert_eq!(args, ["--series-s"]);
            assert_eq!(notes.len(), 1, "{output:?}");
        }
        launch.args = vec!["--console=series-x".into(), "--dlss".into(), "dlaa".into()];
        launch.output = OutputResolution::P1080;
        let (args, notes) = native_nvidia_args(&launch, help).unwrap();
        assert_eq!(args, ["--res", "1080to1440", "--dlss", "dlaa"]);
        assert!(notes.is_empty());
        std::fs::remove_file(script).unwrap();
        std::fs::remove_dir(root.join("scripts")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
