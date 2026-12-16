// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Building a project (layer 3): Install and Update, from git, a channel, a download or a
//! release; Cargo and Rust; why a build failed; uninstall and rollback.
//!
//! - [`install`]: Install and Update by source.
//! - [`git`]: the git steps.
//! - [`cargo`]: building with Cargo.
//! - [`rust`]: the Rust toolchain and its repair.
//! - [`download`]: downloads, tried again.
//! - [`failures`]: why a build failed.
//! - [`output`]: what a build made.
//! - [`uninstall`]: uninstall and rollback.

pub(crate) mod cargo;
pub(crate) mod download;
pub(crate) mod failures;
pub(crate) mod git;
pub(crate) mod install;
pub(crate) mod output;
pub(crate) mod rust;
pub(crate) mod uninstall;
