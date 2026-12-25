// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! larp (`larp.exe`, the CNF project's runtime) and its forks, VODKA among them: how they are
//! started, what their output says, and what others call them. Where the start's data comes from is
//! in [`super::profile`].

use std::path::{Path, PathBuf};

use super::log::LogWords;
use super::profile::{Controls, Prebuilt, Profile};
use super::start::StartLine;
use super::Runtime;

/// The runtimes of this family.
pub(super) static ALL: &[&Runtime] = &[&LARP];

/// A project's build of it, forks included: the plain game, as the project plays it.
static LARP: Runtime = Runtime {
    start: StartLine::Program(&PROFILE),
    romevi_in_single_player: false,
};

pub(super) static PROFILES: &[&Profile] = &[&PROFILE];

static PROFILE: Profile = Profile {
    id: "larp",
    program: "larp",
    prefix: "LARP_",
    cache_var: "LARP_CACHE_DIR",
    data_var: "LARP_DATA_DIR",
    frame_rate_var: "LARP_FRAME_RATE",
    default_frame_rate: 60,
    dlss_model_var: "LARP_DLSS_PRESET",
    fsr_exposure_off: ("LARP_FSR_AUTO_EXPOSURE", "0"),
    // larp's FAQ and troubleshooting guide suggest 8 ms against hitches while driving.
    shader_wait: ("LARP_PIPELINE_WAIT_MS", "8"),
    beside_program: &[("LARP_DLSS_PATH", "dlss"), ("LARP_FSR_PATH", "fsr")],
    replacements: Some(("LARP_SHADER_REPLACE", "shader-replace")),
    stream_budget: "--stream-budget",
    // larp's setup guide: 6 GB cards 1500, 8-10 GB 2500, 12 GB and more 3000 (cards report a
    // little under their size, so the bounds sit between the sizes).
    stream_budgets: &[(7, 1500), (11, 2500), (u32::MAX, 3000)],
    default_stream_budget: 2000,
    // larp's docs/launchers: 3-Play-*-KBM.bat, 4-Play-*-Gamepad-Xbox.bat, 5-Play-*-Gamepad-PS.bat.
    controls: &[
        (
            Controls::Keyboard,
            &[
                ("LARP_CONTROLS", "mnk"),
                ("LARP_PROMPTS", "keys"),
                ("LARP_MOUSE_CAMERA", "direct"),
                ("LARP_KEYBOARD_DRIVING", "1"),
                ("LARP_VEHICLE_AUTO_CENTER", "0"),
            ],
        ),
        (
            Controls::Xbox,
            &[("LARP_CONTROLS", "pad"), ("LARP_PROMPTS", "xbox")],
        ),
        (
            Controls::PlayStation,
            &[
                ("LARP_CONTROLS", "pad"),
                ("LARP_PROMPTS", "playstation"),
                ("LARP_DS_TRIGGERS", "1"),
            ],
        ),
    ],
    shader_heap_command: Some("nv-profile"),
    skip_intro: &["-skipToIIS"],
    clear_on_version_change: &["shaders", "pipelines"],
    first_run_folder: "pipelines",
    // 2026.12.05 shipped an empty shader-replace folder: wrong ray-traced shadows and light.
    broken_versions: &["2026.12.05"],
    // The author's release package, as XSEmu hosts it (its catalog entry `larp`). It holds
    // compiled replacement shaders made from the title's own shader programs, and NVIDIA's
    // DLSS files under NVIDIA's licence. Offered only when OFFER_PREBUILT is true; set this to
    // None to drop it.
    prebuilt: Some(Prebuilt {
        tag: "2026.12.05.3",
        url: "https://pub-da8e4edb40894fb6b3e26e9cdffb1688.r2.dev/larp/{tag}/larp-win64.zip",
        asset: "larp-win64.zip",
        sha256: "3b52013c4a48c7a4df31032da8358b23bdf798f12def71d2b099cadfe11ed9ac",
        replacements: "bin/shader-replace",
    }),
};

/// What its output says.
pub(crate) const LOG: LogWords = LogWords {
    frame_rate: "larp_gpu::host",
    crashed: "larp: unhandled exception",
    title_image: "larp-image-",
    stalled: "larp: stall ",
    stall_frames: "larp: stall frames: ",
};

/// The ids of the problems its output shows, for the community benchmark: short, stable and never
/// shown to the player.
pub(crate) const CRASH_ID: &str = "log-larp-crash";
pub(crate) const WATER_TARGET_ID: &str = "log-larp-water-target";
pub(crate) const STALL_ID: &str = "log-larp-stall";

/// What larp's documented crash offsets mean (larpcity/larp, GPL-3.0-or-later,
/// docs/troubleshooting-and-crashes.md, section 3), as a title and advice for the player.
/// The offsets are in the retail title's image (b99f876b74d4a77f), so they hold for every
/// larp build of it.
pub(crate) fn known_crash(offset: &str) -> Option<(&'static str, &'static str)> {
    Some(match offset {
        "3e42541" => (
            msg_str!("The game copy is missing its graphics texture database."),
            msg_str!("The game stopped as it entered the world because data\\ttdb\\graphics\\ttdb_graphics.ttpf is not in the game folder (incomplete copies sometimes leave out the graphics folder). Copy that file from your own complete copy of the game into the game folder, then Play again."),
        ),
        "247af2d" => (
            msg_str!("The game stopped on an output size this build does not support."),
            msg_str!("A resolution other than the console profile's own, set in the game's settings.ini (in the project's data folder, under 7952987A), stops older builds at the start. Press Update for a build that supports 1440p, 1080p, 936p and 720p, or delete the resolution line from settings.ini, then Play again."),
        ),
        "2219650" => (
            msg_str!("Series S cannot run the upscaler at full size."),
            msg_str!("The game stopped during its boot screens because the upscaler scale is 1.0 (native 1080p, DLAA), which Series S does not support. Set the upscaler mode to quality or performance in the build's Game settings, or set Console profile to Series X."),
        ),
        "2237178" | "2237320" => (
            msg_str!("The game could not open its packages."),
            msg_str!("It stopped within a second because appdata0.rpf is missing, damaged or renamed (such as appdata0 (1).rpf), or game_scarlett_master.exe is not in the same folder as the .rpf files. Put the game's program beside appdata0.rpf and the other .rpf files, then Play again."),
        ),
        "1ce6e13" | "29defb1" => (
            msg_str!("A game package file is damaged."),
            msg_str!("The game stopped while it loaded because an .rpf file is cut short or filled with zeros, often story000_restofworld.rpf or levels.rpf after an interrupted copy, even when its size looks right. Copy the .rpf files again from your own copy of the game, then Play again."),
        ),
        "4dcbc9d" => (
            msg_str!("The game found no audio output it could use."),
            msg_str!("It stopped about 15 seconds in because Windows' spatial audio could not be set up on the default playback device. Press Update: newer larp builds keep running without sound. What helped on one PC: in Settings, System, Sound, open the playback device and set Spatial sound to Windows Sonic for Headphones once (you can set it back to Off), then Play again."),
        ),
        "3de5877" | "3de5d73" => (
            msg_str!("A game script restarted itself until its stack was full."),
            msg_str!("One of the game's own scripts kept starting itself again until the game ran out of room for it, and the game stopped. Play again. If it stops at the same moment again, send the report from Fix and verify: it names the place."),
        ),
        "2426c2" => (
            msg_str!("The game's command queue was full."),
            msg_str!("The game was given more commands at once than its queue holds, often by a server resource that sends one every frame, and it stopped. Play again. If it happens on one server only, tell its owner; otherwise send the report from Fix and verify."),
        ),
        "2215c35" | "23cf683" => (
            msg_str!("The game stalled for 30 seconds and its watchdog closed it."),
            msg_str!("Its main loop waited too long, usually on first-time shader work or a slow disk. Play again: the pipelines already made stay in the cache, so it goes on where it stopped."),
        ),
        _ => return None,
    })
}

/// What the programs of this family are called.
pub(crate) const PROGRAMS: [&str; 2] = ["larp", "vodka"];

/// The file beside its program that a runtime's own launcher locks while its game or an update runs, by
/// the program's name. VODKA's (`launcher/src-tauri/src/instance/lease.rs`): an exclusive lock on the
/// whole file. The others lock nothing that a second start or an update asks for.
const INSTALL_LOCKS: [(&str, &str); 1] = [("vodka", ".vodka-install.lock")];

/// The name of that file for `program`.
pub(super) fn install_lock(program: &Path) -> Option<&'static str> {
    let stem = program.file_stem()?.to_str()?;
    let lock =
        |(name, file): &(&str, &'static str)| stem.eq_ignore_ascii_case(name).then_some(*file);
    INSTALL_LOCKS.iter().find_map(lock)
}

/// Its own folder of saves, in the user's local application data.
const OWN_FOLDER: &str = "larp";

/// The data folder of one started on its own, in the user's local application data `local`.
pub(crate) fn own_data(local: &Path) -> PathBuf {
    local.join(OWN_FOLDER).join("data")
}

/// How the window is told where found saves are from: its own folder, and one the player named.
pub(crate) const OWN_SAVES: &str = "larp";
pub(crate) const NAMED_SAVES: &str = "larp_env";
/// The variable a player may name another by.
pub(crate) const DATA_VARIABLE: &str = "LARP_DATA_DIR";

/// Whether a folder's name says that a fork's launcher made it.
pub(crate) fn is_a_forks_folder(name: &str) -> bool {
    name.to_ascii_lowercase().contains(OWN_FOLDER)
}

/// How Vice Mods VI's contract names a runtime of this family, and what the player reads
/// (`mods/vicemods_bridge.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ModsName {
    pub contract: &'static str,
    pub shown: &'static str,
}

const LARP_MODS: ModsName = ModsName {
    contract: "cnf-larp",
    shown: "larp",
};
const VODKA_MODS: ModsName = ModsName {
    contract: "vodka",
    shown: "VODKA",
};
pub(crate) const MODS_NAMES: [ModsName; 2] = [LARP_MODS, VODKA_MODS];

/// The name for the program `exe`. VODKA has a loader of its own, so it is told apart from larp by
/// its program's name before larp's checks.
pub(crate) fn mods_name(exe: &Path) -> Option<ModsName> {
    let stem = exe
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match stem.as_str() {
        "vodka" | "vodka-launcher" => Some(VODKA_MODS),
        "larp" | "larp-nerr" => Some(LARP_MODS),
        _ => super::profile_of(exe).map(|_| LARP_MODS),
    }
}

/// The runtime loads mods through the app's own loader, started by the launcher's line.
pub(crate) fn plays_with_mods(contract: &str) -> bool {
    contract == LARP_MODS.contract
}

/// The options a launcher profile carries for the app (its `ENV_KEYS`, uppercase). Left out:
/// `LARP_PROMPTS` and `LARP_DS_TRIGGERS`, which its package options always set.
pub(crate) const MODS_OPTIONS: &[&str] = &[
    "LARP_FRAME_RATE",
    "LARP_CONTROLS",
    "LARP_MOUSE_CAMERA",
    "LARP_KEYBOARD_DRIVING",
    "LARP_VEHICLE_AUTO_CENTER",
    "LARP_DLSS_PRESET",
    "LARP_FSR_AUTO_EXPOSURE",
    "LARP_PIPELINE_WAIT_MS",
    "LARP_STREAM_BUDGET",
    "LARP_CONSOLE",
    "LARP_SKIP_INTRO",
];
/// The variables of the folders it carries.
pub(crate) const CACHE_VARIABLE: &str = "LARP_CACHE_DIR";
pub(crate) const REPLACEMENTS_VARIABLE: &str = "LARP_SHADER_REPLACE";
