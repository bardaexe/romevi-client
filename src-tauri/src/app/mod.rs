// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's state and its background work (layer 4).
//!
//! - [`start`]: starting a job, and its own thread.
//! - [`state`]: the launcher's state, `App`.
//! - [`library`]: App's start-up, the project list and the file checks.
//! - [`maintenance`]: the tools, the install folder, and the automatic update check.
//! - [`job`]: the job as the app keeps it, and what it leaves for the window.
//! - [`jobs`]: the kinds of job, one at a time per install folder.
//! - [`run`]: running a job's programs.
//! - [`bulk`]: the queue of updates, uninstalls and installs.
//! - [`tick`]: what each look from the window takes in.
//! - [`auto_check`]: the update check of installed projects.
//! - [`autoplay`]: starting a game when the launcher opens.
//! - [`channel_crashes`]: a channel build's crash log after a failed run.
//! - [`find_actions`], [`reshade_actions`], [`vicemods_actions`], [`version_pick`]: App's
//!   actions for found builds, ReShade, Vice Mods VI and a version pick.

pub(crate) mod attached;
pub(crate) mod auto_check;
pub(crate) mod autoplay;
pub(crate) mod bulk;
#[cfg(all(test, windows))]
mod bulk_tests;
pub(crate) mod channel_crashes;
pub(crate) mod find_actions;
// All of the launcher's, its own update's with them.
#[cfg(all(test, feature = "updater"))]
mod http_agents_tests;
pub(crate) mod job;
pub(crate) mod jobs;
pub(crate) mod leave;
pub(crate) mod library;
pub(crate) mod maintenance;
#[cfg(all(test, windows))]
mod parallel_install_tests;
pub(crate) mod reshade_actions;
pub(crate) mod run;
pub(crate) mod start;
pub(crate) mod state;
pub(crate) mod switch;
pub(crate) mod tick;
pub(crate) mod version_pick;
pub(crate) mod vicemods_actions;

pub(crate) use autoplay::plain_start;
pub(crate) use job::Job;
pub(crate) use jobs::Kind;
pub(crate) use state::App;
