// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Known problems: checked before a game starts, read from its log after it stops,
//! and fixed only when the fix can be checked afterwards.
//!
//! Every fix is a real repair followed by a check: a copied file is hashed, a found
//! game folder is asked for every required file, cleared settings are read back, and
//! a freed cache is looked at again. A fix that cannot prove itself is reported as
//! failed instead of claiming success.
//!
//! - [`preflight`]: the checks before a start.
//! - [`from_log`]: what a game's log shows after it stopped.
//! - [`agility`]: the D3D12 Agility SDK files.
//! - [`agility_package`]: the Agility SDK package and its download.
//! - [`pe_export`]: a data export read from a Windows program.
//! - [`signs`]: what a log line shows.
//! - [`repo_switches`]: the switches a project's docs name.
//! - [`stall`]: the game's stall samples before its watchdog stopped it.
//! - [`exit_code`]: how the game ended when nothing else says why.

pub(crate) mod agility;
pub(crate) mod agility_package;
pub(crate) mod exit_code;
pub(crate) mod from_log;
pub(crate) mod pe_export;
pub(crate) mod preflight;
pub(crate) mod repo_switches;
pub(crate) mod signs;
pub(crate) mod stall;

pub(crate) use agility::*;
pub(crate) use agility_package::*;
pub(crate) use exit_code::*;
pub(crate) use from_log::*;
pub(crate) use preflight::*;
pub(crate) use repo_switches::*;
pub(crate) use signs::*;
pub(crate) use stall::*;

use std::path::Path;

pub(crate) const FIX_AGILITY: &str = "agility-dlls";
pub(crate) const FIX_GAME_FILES: &str = "game-files";
pub(crate) const FIX_TOOLS: &str = "build-tools";
pub(crate) const FIX_BUILD: &str = "build";
pub(crate) const FIX_CACHE: &str = "cache";
/// The player's opt-in "Clear shader cache" (never found by `preflight`; only asked for).
pub(crate) const FIX_CLEAR_SHADER_CACHE: &str = "clear-shader-cache";
/// The game's own program image, cached in the project's cache folder (`images\`), could not
/// be loaded: only that folder is deleted, the shaders stay.
pub(crate) const FIX_IMAGE_CACHE: &str = "image-cache";
pub(crate) const FIX_PERMISSIONS: &str = "permissions";
pub(crate) const FIX_DISK: &str = "disk-space";
pub(crate) const FIX_GRAPHICS_MEMORY: &str = "graphics-memory";
/// Windows' commit (RAM and page file) ran out, not the card's memory: Series S and the memory
/// saver, without the render scale and output cuts that are for the card.
pub(crate) const FIX_COMMIT_MEMORY: &str = "commit-memory";
pub(crate) const FIX_GRAPHICS_DEVICE: &str = "graphics-device";
pub(crate) const FIX_DRIVER_PAGE: &str = "driver-page";
pub(crate) const FIX_REPO_SWITCH: &str = "repo-switch";
pub(crate) const FIX_QUARANTINE: &str = "quarantine";
pub(crate) const FIX_EXEC_BIT: &str = "exec-bit";

#[cfg(test)]
mod tests;

/// A known problem: what it is, what to do, whether only the full check covers it,
/// and the fix id if the launcher can repair it.
#[derive(Debug, PartialEq)]
pub(crate) struct Finding {
    pub title: String,
    pub detail: String,
    pub fix: Option<&'static str>,
    /// Heavy checks: a rebuild, a tool install. Play skips them; Fix and verify runs them.
    pub heavy: bool,
    /// Fix data: `K=V` lines for a switch the project's repo recommends.
    pub data: Option<String>,
    /// The shipped advice entry (known_problems.rs) this finding offers. Never applied by a
    /// fix: the player presses Apply, and the window's Apply action names this id.
    pub advice: Option<String>,
}

/// What the launcher is looking at: the build, the game files, the folders it writes,
/// the last game's output and the PC.
pub(crate) struct Check<'a> {
    pub exe: &'a Path,
    pub game_dir: &'a Path,
    /// The project's own folder, for a version its build script names.
    pub repo_dir: &'a Path,
    pub data: &'a Path,
    pub cache: &'a Path,
    pub last_log: &'a [String],
    /// The player's and the fixes' switches, to leave alone ones already set.
    pub switches: &'a str,
    pub installed: bool,
    /// Every required game file is in `game_dir`.
    pub game_ok: bool,
    pub unplugged: bool,
    /// Also run the heavy checks (tools, free space).
    pub slow: bool,
    /// Free bytes on the install drive.
    pub free_bytes: Option<u64>,
    /// The video card vendor, for the driver page.
    pub gpu: Option<&'a str>,
    /// What the PC is, for advice conditions. None when it is not known (no advice).
    pub hardware: Option<&'a crate::fix::known_problems::Hardware>,
    /// What the commit fix reaches on this build's start, for the advice read from `last_log`.
    pub commit_fix: CommitFix,
}
