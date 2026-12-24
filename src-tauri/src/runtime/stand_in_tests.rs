// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A runtime that does not exist, with a name, switches and a log of its own: what starts a game,
//! passes the player's options on and reads the output takes all of it from the description.

use super::log::LogWords;
use super::profile::{Controls, Folders, Options, Profile};
use super::start::{Script, Start, StartLine};
use super::Runtime;
use std::path::Path;
use std::process::Command;

static STAND_IN: Profile = Profile {
    id: "stand-in",
    program: "stand-in",
    prefix: "STANDIN_",
    cache_var: "STANDIN_CACHE",
    data_var: "STANDIN_SAVES",
    frame_rate_var: "STANDIN_FPS",
    default_frame_rate: 40,
    dlss_model_var: "STANDIN_MODEL",
    fsr_exposure_off: ("STANDIN_EXPOSURE", "off"),
    shader_wait: ("STANDIN_WAIT", "3"),
    beside_program: &[],
    replacements: None,
    stream_budget: "--budget",
    stream_budgets: &[(u32::MAX, 7)],
    default_stream_budget: 5,
    controls: &[(Controls::Keyboard, &[("STANDIN_INPUT", "keys")])],
    shader_heap_command: None,
    skip_intro: &["-quick"],
    clear_on_version_change: &[],
    first_run_folder: "made",
    broken_versions: &[],
    prebuilt: None,
};
static SCRIPT: Script = Script {
    file: "go/start.ps1",
    into_server: "-Online",
    single_player: "-Alone",
    series_s: "-Small",
    with_intro: "-Movies",
    cache_variable: "STANDIN_CACHE",
};
const LOG: LogWords = LogWords {
    frame_rate: "standin::frames",
    crashed: "stand-in stopped",
    title_image: "standin-copy-",
    stalled: "stand-in waits ",
    stall_frames: "stand-in waits in ",
};

fn command(start: StartLine, into_server: bool) -> Command {
    let runtime = Runtime {
        start,
        romevi_in_single_player: true,
    };
    runtime.command(&Start {
        at: Path::new("place/stand-in.exe"),
        game: Path::new("game.exe"),
        into_server,
        series_s: true,
        vram_gb: Some(8.0),
        options: Options {
            frame_rate: Some(30),
            stream_budget: true,
            controls: Controls::Keyboard,
            smooth_shaders: true,
            fsr_auto_exposure: false,
            ..Options::default()
        },
        folders: Folders {
            cache: Some(Path::new("made-here")),
            data: Some(Path::new("saved-here")),
            replacements: &[],
        },
        switches: "STANDIN_OWN=1\nLARP_FRAME_RATE=60",
        arguments: &[],
        told: &[("ROMEVI_TOLD", "yes".into())],
    })
}

fn arguments(command: &Command) -> Vec<String> {
    let text = |arg: &std::ffi::OsStr| arg.to_string_lossy().replace('\\', "/");
    command.get_args().map(text).collect()
}

fn variables(command: &Command) -> Vec<(String, String)> {
    let text = |part: &std::ffi::OsStr| part.to_string_lossy().into_owned();
    command
        .get_envs()
        .filter_map(|(name, value)| Some((text(name), text(value?))))
        .filter(|(name, _)| !name.starts_with("VICEMODS_"))
        .collect()
}

#[test]
fn a_program_is_started_by_its_own_switches_and_no_others() {
    let command = command(StartLine::Program(&STAND_IN), false);
    assert_eq!(command.get_program(), "place/stand-in.exe");
    let arguments = arguments(&command);
    assert!(arguments.windows(2).any(|pair| pair == ["--budget", "7"]));
    assert!(arguments.ends_with(&["--".into(), "-quick".into()]) || !Options::default().skip_intro);
    let variables = variables(&command);
    let expected = [
        ("ROMEVI_TOLD", "yes"),
        ("STANDIN_CACHE", "made-here"),
        ("STANDIN_EXPOSURE", "off"),
        ("STANDIN_FPS", "30"),
        ("STANDIN_INPUT", "keys"),
        ("STANDIN_OWN", "1"),
        ("STANDIN_SAVES", "saved-here"),
        ("STANDIN_WAIT", "3"),
    ];
    assert_eq!(
        variables,
        expected.map(|(name, value)| (name.to_owned(), value.to_owned()))
    );
}

#[test]
fn a_script_is_started_by_its_own_arguments() {
    let online = arguments(&command(StartLine::Script(&SCRIPT), true));
    assert!(online.iter().any(|arg| arg.ends_with("go/start.ps1")));
    assert!(online.contains(&"-Online".into()) && online.contains(&"-Small".into()));
    let alone = command(StartLine::Script(&SCRIPT), false);
    assert!(arguments(&alone).contains(&"-Alone".into()));
    assert_eq!(
        variables(&alone),
        [("ROMEVI_TOLD", "yes"), ("STANDIN_CACHE", "made-here")]
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
    );
}

#[test]
fn its_log_is_read_by_its_own_words() {
    let line = "stand-in stopped 0xc0000005 at standin-copy-1a.dll+0x0042AB (write)";
    assert_eq!(LOG.crash_offset(line).as_deref(), Some("42ab"));
    assert_eq!(LOG.crash_offset("larp-image-1a.dll+0x42ab"), None);
}
