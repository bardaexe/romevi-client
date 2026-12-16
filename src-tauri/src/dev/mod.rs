// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Developer mode (layer 3): developer runs and the test harness.
//!
//! - [`job`]: what a developer run keeps with the job.
//! - [`harness_run`]: a test harness run.

pub(crate) mod harness_run;
pub(crate) mod job;

pub(crate) use job::DevJob;
