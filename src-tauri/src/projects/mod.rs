// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The projects (layer 3): what a project is, its repository links, and the list the player
//! picks from.
//!
//! - [`model`]: `Project` and `Listing`.
//! - [`links`]: repository links read into their parts.
//! - [`installed`]: what is installed of a project.
//! - [`list`]: the project list from the sources, the channels and Developer mode.
//! - [`reported`]: what players reported about a build.
//! - [`activity_api`]: actiVIty's API about a build.
//! - [`build_activity`]: what a build did lately.
//! - [`find_builds`]: builds already on this PC.
//! - [`found_update`]: updating a build found on this PC.
//! - [`update_notes`]: read-only GitHub comparisons.
//! - [`versions`]: the versions the Changes tab offers.

pub(crate) mod activity_api;
pub(crate) mod build_activity;
pub(crate) mod find_builds;
pub(crate) mod found_update;
pub(crate) mod installed;
pub(crate) mod links;
pub(crate) mod list;
pub(crate) mod model;
pub(crate) mod reported;
pub(crate) mod update_notes;
pub(crate) mod versions;

pub(crate) use model::{Listing, Project};
