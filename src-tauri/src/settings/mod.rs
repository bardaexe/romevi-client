// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's settings (layer 3): what settings.json holds and how it is read and written.
//!
//! - [`saved`]: `Saved`, every setting in one struct, its keys unchanged.
//! - [`graphics`]: the graphics a project starts with.
//! - [`presets`]: launch presets and each project's launch settings.
//! - [`store`]: reading and writing settings.json.
//! - [`legacy`]: settings and folders of the launcher's earlier versions.
//! - [`overlay`]: what opens the overlay in the game.
//! - [`backgrounds`]: the player's own pictures behind each project's page.
//! - [`voice`]: how the player talks and hears on servers with voice.

pub(crate) mod backgrounds;
pub(crate) mod graphics;
pub(crate) mod legacy;
pub(crate) mod overlay;
pub(crate) mod presets;
pub(crate) mod saved;
pub(crate) mod store;
pub(crate) mod voice;

pub(crate) use graphics::{GraphicsSettings, MemorySaver, OutputResolution};
pub(crate) use presets::{LaunchPreset, ProjectLaunch};
pub(crate) use saved::{OfflineFolder, Saved};
