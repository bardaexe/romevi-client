// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fix and verify (layer 3): the fixers the launcher runs for a finding or a failed job.
//!
//! - [`findings`]: applying findings and the known problems of a session.
//! - [`tools`]: the build tools.
//! - [`cache`]: the caches.
//! - [`disk`]: freeing disk space.
//! - [`graphics`]: the graphics settings and switches.
//! - [`game_files`]: the game folder.
//! - [`permissions`]: a build's files and folders.
//! - [`start_fixes`]: fixes run at a Play's start.

pub(crate) mod cache;
pub(crate) mod disk;
pub(crate) mod findings;
pub(crate) mod game_files;
pub(crate) mod graphics;
pub(crate) mod permissions;
pub(crate) mod start_fixes;
pub(crate) mod tools;
