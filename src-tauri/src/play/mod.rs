// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Starting a game (layer 3).
//!
//! - [`reshade`]: a project's ReShade during a Play.
//! - [`run`]: Play itself.
//! - [`plan`]: how a project is started.
//! - [`env`]: the game's environment and switches.
//! - [`switches`]: the Streamline switches.
//! - [`warm`]: the warm-up.
//! - [`native_nvidia`]: a build's own NVIDIA play.
//! - [`standalone`]: a build that starts without the game.
//! - [`channel`]: a ROME VI channel build's Play.
//! - [`follow`]: following the game while it runs.
//! - [`vicemods`]: Play through Vice Mods VI.
//! - [`own`]: a project's own launcher.
//! - [`server`]: the server a channel build starts into.
//! - [`session`]: what a Play keeps with the job while the game runs.
//! - [`presets`]: the launch presets of a project.
//! - [`linux_runner`]: a Windows build on Linux through Proton or Wine.
//! - [`record`]: the session record of a Play.
//! - [`victory`]: what a VIctory build offers.
//! - [`streamline`]: NVIDIA's Streamline files for DLSS.
//! - [`profile`]: launch profiles: how a runtime other than VIctory starts.

pub(crate) mod channel;
pub(crate) mod env;
pub(crate) mod follow;
pub(crate) mod linux_runner;
pub(crate) mod native_nvidia;
pub(crate) mod own;
pub(crate) mod plan;
pub(crate) mod presets;
pub(crate) mod profile;
pub(crate) mod record;
pub(crate) mod reshade;
pub(crate) mod run;
pub(crate) mod server;
pub(crate) mod session;
pub(crate) mod standalone;
pub(crate) mod streamline;
pub(crate) mod switches;
pub(crate) mod vicemods;
pub(crate) mod victory;
pub(crate) mod warm;

pub(crate) use server::OnlineServer;
pub(crate) use session::PlaySession;
