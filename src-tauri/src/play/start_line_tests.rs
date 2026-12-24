// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What starts a game, word for word: the program, its folder, its arguments and the variables, of
//! every runtime and for every choice that changes them (`tests/golden/start-lines.txt`). A change
//! there is a change of how players' games start: `ROMEVI_GOLDEN_BLESS=1` writes it anew, only on
//! purpose.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::online::join::GameLink;
use crate::play::game_start::{command, GameStart};
use crate::play::plan::{test_launch, Launch};
use crate::play::OnlineServer;
use crate::runtime::profile::{Controls, DlssModel};
use crate::runtime::{of_program, Folders, Options, Start};

/// What differs from run to run, by the name it has in the file.
type Names = Vec<(String, &'static str)>;

/// One start as the file has it.
fn written(name: &str, command: &Command, names: &Names) -> String {
    let named = |text: &std::ffi::OsStr| {
        let mut text = text.to_string_lossy().into_owned();
        for (value, name) in names {
            text = text.replace(value, name);
        }
        text.replace('\\', "/")
    };
    let mut text = format!("== {name}\n");
    let _ = writeln!(text, "program {}", named(command.get_program()));
    let folder = command.get_current_dir().map(Path::as_os_str);
    let _ = writeln!(text, "folder {}", folder.map_or("-".into(), named));
    for argument in command.get_args() {
        let _ = writeln!(text, "arg {}", named(argument));
    }
    // By name, as Command keeps them. One taken away is only seen where the test's own
    // environment has it.
    for (key, value) in command.get_envs() {
        let Some(value) = value else { continue };
        let (key, value) = (named(key), named(value));
        // These two follow the player's choices, which other tests change meanwhile.
        let value = match key.as_str() {
            "ROMEVI_TELEMETRY" | "ROMEVI_PROXIMITY_VOICE" => "<0 or 1>".to_owned(),
            _ => value,
        };
        let _ = writeln!(text, "env {key}={value}");
    }
    text.push('\n');
    text
}

/// The starts of ROME VI's own builds.
fn romevi_builds(root: &Path) -> String {
    let package = root.join("package");
    let cache = root.join("cache");
    let server = OnlineServer {
        address: "203.0.113.4:46060".into(),
        id: "0193b3f2-7c1a-7d2e-9f00-1234567890ab".into(),
        world: "ab".repeat(16),
        name: "A".into(),
        players: 1,
        max_players: 8,
        key: None,
        punch: None,
        listed: None,
    };
    let online = GameLink::start(&server.address, &server.id, None, None).unwrap();
    let single = GameLink::single_player().unwrap();
    let start = |name: &str,
                 server: Option<&OnlineServer>,
                 cache: Option<&Path>,
                 change: fn(&mut Launch)| {
        let mut launch = test_launch(root.join("game"));
        launch.series_s = false;
        change(&mut launch);
        let link = if server.is_some() { &online } else { &single };
        let command = command(&GameStart {
            package: &package,
            server,
            launch: &launch,
            link,
            cache,
        });
        let mut names: Names = vec![(root.display().to_string(), "<root>")];
        for (key, value) in link.session_env() {
            let pipe = key == "ROMEVI_LAUNCHER_PIPE";
            names.push((value, if pipe { "<pipe>" } else { "<secret>" }));
        }
        written(&format!("romevi build, {name}"), &command, &names)
    };
    [
        start("into a server", Some(&server), None, |_| {}),
        start(
            "into a server, with the channel's cache",
            Some(&server),
            Some(&cache),
            |_| {},
        ),
        start(
            "into a server, Series S, with the intro",
            Some(&server),
            None,
            |launch| {
                launch.series_s = true;
                launch.graphics.runtime.skip_intro = false;
            },
        ),
        start(
            "into a server, no strict handle checks",
            Some(&server),
            None,
            |launch| {
                launch.online.pages_strict_handles = false;
            },
        ),
        start("single player", None, None, |_| {}),
        start(
            "single player, Series S, with the intro and the cache",
            None,
            Some(&cache),
            |launch| {
                launch.series_s = true;
                launch.graphics.runtime.skip_intro = false;
            },
        ),
    ]
    .concat()
}

/// The starts of a project's build whose runtime has a launch profile.
fn projects(root: &Path) -> String {
    let bin = root.join("bin");
    for folder in ["dlss", "fsr", "shader-replace"] {
        std::fs::create_dir_all(bin.join(folder)).unwrap();
    }
    let bare = root.join("bare");
    std::fs::create_dir_all(&bare).unwrap();
    // A fork under another name is known by the variable its program reads.
    std::fs::write(bin.join("vodka.exe"), b"MZ LARP_DATA_DIR").unwrap();
    let (cache, data, game) = (
        root.join("cache"),
        root.join("data"),
        root.join("game").join("game.exe"),
    );
    let names: Names = vec![(root.display().to_string(), "<root>")];
    let start = |name: &str,
                 exe: PathBuf,
                 series_s: bool,
                 vram: Option<f64>,
                 options: Options,
                 switches: &str,
                 args: &[&str]| {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let (runtime, _) = of_program(&exe).expect("a runtime with a launch profile");
        let command = runtime.command(&Start {
            at: &exe,
            game: &game,
            into_server: false,
            series_s,
            vram_gb: vram,
            options,
            folders: Folders {
                cache: Some(&cache),
                data: Some(&data),
                replacements: &[],
            },
            switches,
            arguments: &args,
            told: &[],
        });
        written(&format!("project, {name}"), &command, &names)
    };
    let plain = Options::default();
    let with = |change: fn(&mut Options)| {
        let mut options = Options::default();
        change(&mut options);
        options
    };
    let larp = || bin.join("larp.exe");
    [
        start("larp", larp(), false, None, plain, "", &[]),
        start(
            "larp, nothing beside it",
            bare.join("larp.exe"),
            false,
            None,
            plain,
            "",
            &[],
        ),
        start(
            "a renamed fork",
            bin.join("vodka.exe"),
            true,
            None,
            plain,
            "",
            &[],
        ),
        start(
            "every option",
            larp(),
            false,
            Some(8.0),
            with(|options| {
                options.dlss_model = Some(DlssModel::K);
                options.fsr_auto_exposure = false;
                options.smooth_shaders = true;
                options.frame_rate = Some(30);
                options.stream_budget = true;
                options.skip_intro = false;
            }),
            "",
            &[],
        ),
        start(
            "keyboard",
            larp(),
            false,
            None,
            with(|options| options.controls = Controls::Keyboard),
            "",
            &[],
        ),
        start(
            "an Xbox controller",
            larp(),
            false,
            None,
            with(|options| options.controls = Controls::Xbox),
            "",
            &[],
        ),
        start(
            "a PlayStation controller",
            larp(),
            false,
            None,
            with(|options| options.controls = Controls::PlayStation),
            "",
            &[],
        ),
        start(
            "the player's switches and arguments",
            larp(),
            false,
            None,
            plain,
            "LARP_FRAME_RATE=50\nVICTORY_X=1\nLARP_HDR = 1",
            &["--strict", "--", "-windowed"],
        ),
    ]
    .concat()
}

#[test]
fn every_start_line_is_as_it_was() {
    let root = std::env::temp_dir().join(format!("romevi-start-lines-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let text = romevi_builds(&root) + &projects(&root);
    std::fs::remove_dir_all(&root).unwrap();
    crate::core::golden::same_as_golden("start-lines.txt", &text);
}
