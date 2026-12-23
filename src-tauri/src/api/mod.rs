// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The command surface (layer 5): the actions the window sends and the snapshot it reads.
//!
//! - [`actions`]: `Action`, one per thing the window asks for, and its handling.
//! - [`commands`]: the window's Tauri commands that read or ask the launcher.
//! - [`social`]: what of it the overlay in the game may ask for.
//! - [`view`]: `Snapshot`, what the window shows.

pub(crate) mod actions;
pub(crate) mod commands;
pub(crate) mod social;
pub(crate) mod view;

pub(crate) use actions::{Action, Outcome, SaveChoice};
pub(crate) use view::{LogView, Snapshot};
