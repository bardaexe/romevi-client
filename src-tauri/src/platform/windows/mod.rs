// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows: console hiding, `taskkill`/`tasklist`, drive letters, `fsutil`.
//!
//! - [`antimalware`]: the installed virus scanner (AMSI).
//! - [`build_tools`]: Visual Studio's build tools and the Windows SDK.
//! - [`fault_event`]: Windows' note of a program that faulted, from its Application log.
//! - [`files`]: files, junctions and drives.
//! - [`gpu`]: the per-program GPU choice in the registry.
//! - [`network`]: this PC's own connection.
//! - [`pipes`]: Discord's pipe and the game's private pipe.
//! - [`priority`]: who gets the processor first.
//! - [`process`]: consoles, elevation, `taskkill`/`tasklist`, process trees.
//! - [`shell`]: links, the screen, the console, the registry.
//! - [`signature`]: who signed a file (Authenticode).

pub(crate) mod antimalware;
pub(crate) mod build_tools;
pub(crate) mod fault_event;
pub(crate) mod files;
pub(crate) mod gpu;
pub(crate) mod jobs;
pub(crate) mod network;
pub(crate) mod pipes;
pub(crate) mod priority;
pub(crate) mod process;
pub(crate) mod shell;
pub(crate) mod signature;

pub(crate) use antimalware::*;
pub(crate) use build_tools::*;
pub(crate) use fault_event::*;
pub(crate) use files::*;
pub(crate) use gpu::*;
pub(crate) use jobs::*;
pub(crate) use network::*;
pub(crate) use pipes::*;
pub(crate) use priority::*;
pub(crate) use process::*;
pub(crate) use shell::*;
pub(crate) use signature::*;
