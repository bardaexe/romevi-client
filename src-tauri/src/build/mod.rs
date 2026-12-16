// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Building a project (layer 3): Install and Update, from git, a channel, a download or a
//! release; Cargo and Rust; why a build failed; uninstall and rollback.
//!
//! - [`install`]: Install and Update: a Git checkout built here, and the steps after the build.
//! - [`source`]: the other sources: a channel, a download link, a release, a found build, a
//!   program in the project's files.
//! - [`git`]: the git steps.
//! - [`cargo`]: building with Cargo.
//! - [`rust`]: the Rust toolchain and its repair.
//! - [`download`]: downloads, tried again.
//! - [`failures`]: why a build failed.
//! - [`output`]: what a build made.
//! - [`uninstall`]: uninstall and rollback.
//! - [`release`]: installing a project from its GitHub release.
//! - [`zip`]: build ZIPs.
//! - [`git_locks`]: lock files a stopped git run left.
//! - [`patches`]: keeping an update from discarding uncommitted edits.
//! - [`previous`]: the build an update replaced.
//! - [`rust_project`]: a project's Rust workspace.
//! - [`tools`]: Git, Rust and the build tools.

pub(crate) mod cargo;
pub(crate) mod download;
pub(crate) mod failures;
pub(crate) mod git;
pub(crate) mod git_locks;
pub(crate) mod install;
pub(crate) mod output;
pub(crate) mod patches;
pub(crate) mod previous;
pub(crate) mod release;
pub(crate) mod rust;
pub(crate) mod rust_project;
pub(crate) mod source;
pub(crate) mod tools;
pub(crate) mod uninstall;
pub(crate) mod zip;
