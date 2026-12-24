// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Layer 0: what every other part of the launcher may use. No IO beyond std, no window, and
//! nothing from another layer (scripts/layers.toml).
//!
//! - [`i18n`]: `msg!` and `msg_str!`, the player's language and the language packs.
//! - [`brand`]: the launcher's name, links and system folders.
//! - [`dirs`]: the workspace and the folders in it.
//! - [`text`]: project keys, slugs, branch names, launch arguments.
//! - [`notify`]: telling the window that something changed.
//! - [`sync`]: locks that survive a panic.
//! - [`scrub`]: what must not leave the PC, cut out of a text.
//! - [`startup_trace`]: the start's timing marks, a developer switch.

// First, so its `msg!` and `msg_str!` are there for every module below.
#[macro_use]
pub(crate) mod i18n;
pub(crate) mod brand;
pub(crate) mod dirs;
#[cfg(test)]
pub(crate) mod golden;
pub(crate) mod notify;
pub(crate) mod scrub;
pub(crate) mod startup_trace;
pub(crate) mod sync;
pub(crate) mod text;
