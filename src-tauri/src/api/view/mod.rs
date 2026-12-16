// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the window shows, in one snapshot: the window asks for it again
//! each time the launcher says something changed. Taking one also moves the
//! launcher along (finished jobs, the drive search, the game folder check).
//!
//! - [`developer`]: Developer mode's view.
//! - [`files`]: the game files' view.
//! - [`job`]: the job's view.
//! - [`project`]: a project's view.
//! - [`settings`]: the Settings page's view.
//! - [`snapshot`]: the snapshot.
//! - [`updater`]: the launcher's own update, as the window shows it.

pub(crate) mod developer;
pub(crate) mod files;
pub(crate) mod job;
pub(crate) mod project;
pub(crate) mod settings;
pub(crate) mod snapshot;
pub(crate) mod updater;

pub(crate) use developer::*;
pub(crate) use files::*;
pub(crate) use job::*;
pub(crate) use project::*;
pub(crate) use settings::*;
pub(crate) use snapshot::*;
pub(crate) use updater::*;
