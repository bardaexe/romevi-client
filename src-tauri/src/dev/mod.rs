// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Developer mode (layer 3): developer runs and the test harness.
//!
//! - [`job`]: what a developer run keeps with the job.
//! - [`kit`]: the agent kit Developer mode copies to the workspace.
//! - [`run`]: Run in console, a developer run of a project.
//! - [`tools`]: the developer tools on this PC.
//! - [`harness`]: the test harness and its scenarios.
//! - [`agent_runner`]: running an AI agent from the launcher.
//! - [`harness_run`]: a test harness run.

pub(crate) mod agent_runner;
pub(crate) mod harness;
pub(crate) mod harness_run;
pub(crate) mod job;
pub(crate) mod kit;
pub(crate) mod run;
pub(crate) mod tools;

pub(crate) use job::DevJob;
