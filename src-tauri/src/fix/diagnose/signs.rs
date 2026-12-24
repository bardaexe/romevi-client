// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a game's log line can show: the marks the launcher looks for, crash places and exception
//! codes, and what they mean.

use crate::runtime::problems;

/// The ids of the problems [`from_log`] finds, for the community benchmark (telemetry.rs):
/// short, stable and never shown to the player.
pub(crate) const LOG_AGILITY_RUNTIME: &str = "log-agility-runtime";

pub(crate) const LOG_SHADER_MODEL: &str = "log-shader-model-6-6";

pub(crate) const LOG_MALFORMED_IMAGE: &str = "log-malformed-image";

pub(crate) const LOG_GAME_PROGRAM_NOT_FOUND: &str = "log-game-program-not-found";

pub(crate) const LOG_OWN_LAUNCHER: &str = "log-own-launcher-only";

pub(crate) const LOG_XMEM_RESERVE: &str = "log-xmem-reserve";

pub(crate) const LOG_UNHANDLED_EXCEPTION: &str = "log-unhandled-exception";

/// The device removed finding and the driver page offered with it share this id.
pub(crate) const LOG_DEVICE_REMOVED: &str = "log-device-removed";

pub(crate) const LOG_COMMIT_MEMORY: &str = "log-commit-memory";

pub(crate) const LOG_OUT_OF_MEMORY: &str = "log-out-of-memory";

pub(crate) const LOG_CACHE_REJECTED: &str = "log-cache-rejected";

pub(crate) const LOG_MACOS_BLOCKED: &str = "log-macos-blocked";

pub(crate) const LOG_PERMISSIONS: &str = "log-permissions";

pub(crate) const LOG_TITLE_DLLS: &str = "log-title-dlls-missing";

pub(crate) const LOG_IMAGE_LOAD: &str = "log-image-load";

pub(crate) const LOG_AMD_COMPILER: &str = "log-amd-shader-compiler";

/// Whether `line` is a crash stack's frame in AMD's shader compiler, the graphics driver's
/// `amdxc64.dll` (#412, #418: `#21 amdxc64.dll+0x63114d`).
pub(crate) fn amd_compiler_frame(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with('#') && line.to_ascii_lowercase().contains("amdxc64.dll+0x")
}

pub(crate) const LOG_NVIDIA_SHADER_HEAP: &str = "log-nvidia-shader-heap";

/// Whether `line` is the game's loader refusing the program image it keeps in the cache
/// folder (#370: `LoadLibraryExW(<cache>\images\victory-image-....dll) failed`).
pub(crate) fn cached_image_refused(line: &str) -> bool {
    line.contains("LoadLibraryExW(")
        && line.contains("failed")
        && line.contains("-image-")
        && line.contains("images")
}

/// What a game's crash reporter prints when its code stopped on an exception nothing took.
pub(crate) const UNHANDLED_EXCEPTION_TOKENS: &[&str] = &[
    "VIctory: unhandled exception",
    "Leonida: unhandled exception",
    problems::CRASHED,
];

/// What Vesper prints before the DLL names when the title's own DLLs are not beside it.
pub(crate) const TITLE_DLLS_MISSING: &str = "the title's own DLLs are missing:";

/// What a DLL's file name ends with.
const DLL_SUFFIX: &str = ".dll";
/// The longest DLL name taken from Vesper's line.
const DLL_NAME_MAX_CHARS: usize = 64;
/// The most DLL names taken from Vesper's line.
const MISSING_DLLS_MAX: usize = 12;

/// The DLL names in Vesper's line about the title's own DLLs ([`TITLE_DLLS_MISSING`]): those
/// before its "not in <folder>", at most twelve.
pub(crate) fn missing_title_dlls(line: &str) -> Option<Vec<String>> {
    let (_, rest) = line.split_once(TITLE_DLLS_MISSING)?;
    let listed = rest.split(" not in ").next().unwrap_or(rest);
    let names: Vec<String> = listed
        .split([',', ' '])
        .map(str::trim)
        .filter(|name| {
            name.len() > DLL_SUFFIX.len()
                && name.len() <= DLL_NAME_MAX_CHARS
                && name.to_ascii_lowercase().ends_with(DLL_SUFFIX)
                && name.chars().all(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
                })
        })
        .take(MISSING_DLLS_MAX)
        .map(str::to_owned)
        .collect();
    (!names.is_empty()).then_some(names)
}

/// What the launcher knows about the start whose output [`from_log_in`] reads.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LogContext {
    /// The start's switches are the ones the project's own play script sets (its preset,
    /// unchanged by the player), so clearing them is not the advice.
    pub(crate) script_switches: bool,
    /// The Agility SDK files beside the program are in place and checked, and the program
    /// exports the symbols that make the D3D12 loader use them ([`agility_ready`]). A
    /// refusal then does not come from a missing runtime, and copying the files again
    /// cannot help (#344).
    pub(crate) agility_in_place: bool,
    /// Which runtime ran and how it was started: what the commit fix ([`FIX_COMMIT_MEMORY`]) and
    /// the device fix ([`FIX_GRAPHICS_DEVICE`]) reach on it, so each runtime is told only what
    /// it gets (#378, #387, #444, #448).
    pub(crate) commit_fix: CommitFix,
    /// The start went through a launch profile (runtime/profile.rs). Also set by
    /// [`preflight`], from the program's name.
    pub(crate) launch_profile: bool,
    /// The PC has an NVIDIA graphics card.
    pub(crate) nvidia: bool,
}

/// What Fix and verify's commit fix ([`FIX_COMMIT_MEMORY`]: Series S and the memory saver)
/// changes for the build that ran, so the advice names only what it does (#444). The device
/// advice reads it too (#448), with [`LogContext::launch_profile`] for a launch profile among [`CommitFix::SeriesS`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CommitFix {
    /// Started with `run` and the memory saver's switches (VIctory-LITE's code reads them):
    /// Series S and those switches. Also what is said when the start is not known.
    #[default]
    Run,
    /// VIctory-NVIDIA through its own `victory play`: Series S, and two pipeline workers
    /// (`VICTORY_PIPELINE_WORKERS=2`) instead of up to eight.
    VictoryNvidia,
    /// Series S only: a launch profile passes only its runtime's switches, and ReVIctory or a
    /// wrapper started with `run --game-dir` read none of the memory saver's.
    SeriesS,
    /// Nothing: a standalone program started bare takes neither the console nor the switches.
    Nothing,
}

/// What a line says when the graphics device went away (removed, reset or hung).
pub(crate) const DEVICE_REMOVED_TOKENS: &[&str] = &[
    "DXGI_ERROR_DEVICE_REMOVED",
    "0x887A0005",
    "0x887A0007",
    // Rust writes an exit code in lower case: "ended with exit code: 0x887a0005" (#400).
    "0x887a0005",
    "0x887a0007",
    "device removed",
];

/// Whether `line` is VIctory-NVIDIA's title memory refused for want of room in the title's
/// address window (Windows error 8): the reservation refused, or its commit failed. Its
/// "no room at first" warning alone is not: the runtime may still find room after it.
pub(crate) fn title_window_refused(line: &str) -> bool {
    line.contains("os error 8")
        && (line.contains("XMemVirtualAlloc refused")
            || line.contains("victory_hle::modules::xmem")
                && line.contains("committing virtual memory failed"))
}

/// Hexadecimal digits in an exception code (a 32-bit number).
const EXCEPTION_CODE_HEX_DIGITS: usize = 8;

/// The exception code in the game's crash reporter line (`VIctory: unhandled exception
/// 0xe06d7363 at ...`), lower case.
pub(crate) fn exception_code(line: &str) -> Option<String> {
    let rest = UNHANDLED_EXCEPTION_TOKENS
        .iter()
        .find_map(|token| line.split_once(token).map(|(_, rest)| rest))?;
    let word = rest.split_whitespace().next()?;
    let hex = word
        .strip_prefix("0x")
        .or_else(|| word.strip_prefix("0X"))?;
    (!hex.is_empty()
        && hex.len() <= EXCEPTION_CODE_HEX_DIGITS
        && hex.chars().all(|digit| digit.is_ascii_hexdigit()))
    .then(|| format!("0x{}", hex.to_ascii_lowercase()))
}

/// What the exception `code` says, in a sentence for the player.
pub(crate) fn exception_meaning(code: Option<&str>) -> String {
    match code {
        Some("0x80000003") => {
            "The game's code hit exception 0x80000003, a breakpoint trap: it stopped itself on a check that failed, and closed.".to_string()
        }
        Some("0xe06d7363") => {
            "The game's code hit exception 0xe06d7363, a C++ exception that nothing caught, and closed. It often comes from a program file the game loads that is missing or does not fit, such as the D3D12 Agility SDK or the Visual C++ runtime.".to_string()
        }
        Some("0xc0000005") => {
            "The game's code hit exception 0xc0000005, an access violation: it used memory it does not own, and closed.".to_string()
        }
        Some(code) => format!("The game's code hit exception {code} and closed."),
        None => "The game's code hit an exception and closed.".to_string(),
    }
}
