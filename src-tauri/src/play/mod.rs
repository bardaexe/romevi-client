// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Starting a game (layer 3).
//!
//! - [`server`]: the server a channel build starts into.

pub(crate) mod server;

pub(crate) use server::OnlineServer;
