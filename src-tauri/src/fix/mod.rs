// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fix and verify (layer 3): the fixers the launcher runs for a finding or a failed job.
//!
//! - [`diagnose`]: the known problems: checked before a start, read from the log after.
//! - [`known_problems`]: the shipped list of known problems and their advice.
//! - [`report`]: a problem report, and the scrubbing of what must not leave the PC.
//! - [`runtime_deps`]: the system libraries a build needs.
//! - [`findings`]: applying findings and the known problems of a session.
//! - [`fixers::tools`]: the build tools.
//! - [`fixers::cache`]: the caches.
//! - [`fixers::disk`]: freeing disk space.
//! - [`fixers::graphics`]: the graphics settings and switches.
//! - [`fixers::game_files`]: the game folder.
//! - [`fixers::permissions`]: a build's files and folders.
//! - [`start_fixes`]: fixes run at a Play's start.
//! - [`storage`]: how much disk the projects use.

pub(crate) mod diagnose;
pub(crate) mod findings;
pub(crate) mod fixers;
pub(crate) mod known_problems;
pub(crate) mod report;
pub(crate) mod runtime_deps;
pub(crate) mod start_fixes;
pub(crate) mod storage;
