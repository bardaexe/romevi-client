// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Game settings (layer 3): larp's settings file, the settings for this PC, the controls, and
//! what a channel build's runtime can do.
//!
//! - [`larp`]: larp's own game settings file.
//! - [`pc`]: "Configure for my PC".
//! - [`bindings`]: a channel build's mouse and keyboard controls; [`bindings_newer`]: the ones only
//!   newer runtimes read; [`bindings_view`]: both as the window shows them.
//! - [`controller_keys`]: keyboard keys for the game's controller controls.
//! - [`package_features`]: what a channel build's runtime can do.

pub(crate) mod bindings;
pub(crate) mod bindings_newer;
pub(crate) mod bindings_view;
pub(crate) mod controller_keys;
pub(crate) mod package_features;
pub(crate) mod pc;
