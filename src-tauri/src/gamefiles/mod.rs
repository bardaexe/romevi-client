// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The game files (layer 3): what a game folder must hold, finding it, and checking it.
//!
//! - [`required`]: the files a game folder must hold.
//! - [`search`]: finding the game folder.
//! - [`check`]: checking it before a start.

pub(crate) mod check;
pub(crate) mod required;
pub(crate) mod search;

pub(crate) use required::EXE_NAME;
