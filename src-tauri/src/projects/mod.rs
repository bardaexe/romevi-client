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

pub(crate) mod installed;
pub(crate) mod links;
pub(crate) mod list;
pub(crate) mod model;
pub(crate) mod reported;

pub(crate) use model::{Listing, Project};
