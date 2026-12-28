// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Network (layer 2): HTTP and its one agent builder, the proxy, GitHub's API and downloads.
//!
//! - [`download`]: adding a build from a download link.
//! - [`github`]: GitHub's REST API and its rate limit.
//! - [`http`]: the one agent builder, and every agent's settings.
//! - [`proxy`]: the player's HTTP proxy.
//! - [`release_manifest`]: the portal's signed statement of what a release is.
//! - [`transfer`]: every download to the disk: it goes on where it stopped.

pub(crate) mod download;
pub(crate) mod github;
pub(crate) mod http;
pub(crate) mod proxy;
pub(crate) mod release_manifest;
pub(crate) mod transfer;
