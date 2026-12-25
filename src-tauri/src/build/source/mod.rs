// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where an install's files come from, other than a Git checkout built here (build/install.rs):
//!
//! - [`channel`]: a channel's own package.
//! - [`link`]: a download link.
//! - [`from_release`]: the project's GitHub release.
//! - [`found`]: a build found on this PC, updated where it is.
//! - [`repo_program`]: a ready-made program in the project's own files.
//! - [`package_swap`]: a channel's package put in place of the installed one, file by file.
//! - [`player_files`]: what an uninstalled channel's package held of the player's own.

pub(crate) mod channel;
pub(crate) mod found;
pub(crate) mod from_release;
pub(crate) mod link;
pub(crate) mod package_swap;
pub(crate) mod player_files;
pub(crate) mod repo_program;
