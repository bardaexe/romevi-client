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
//! - [`game_start`]: what its game runtime is started by, into a server or in single player.
//! - [`follow`]: following the game while it runs.
//! - [`vicemods`]: Play through Vice Mods VI.
//! - [`own`]: a project's own launcher.
//! - [`server`]: the server a channel build starts into.
//! - [`online_play`]: the server a running game plays on, and its switch.
//! - [`session`]: what a Play keeps with the job while the game runs.
//! - [`presets`]: the launch presets of a project.
//! - [`linux_runner`]: a Windows build on Linux through Proton or Wine.
//! - [`record`]: the session record of a Play.
//! - [`victory`]: what a VIctory build offers.
//! - [`streamline`]: NVIDIA's Streamline files for DLSS.
//! - [`env_preset`]: a project's shell env presets.
//! - [`script_preset`]: a project's script presets.
//! - [`switch_guide`]: a build's own list of launch switches.
//! - [`fullscreen`]: borderless fullscreen for a game's window.
//! - [`options`]: a channel build's launch options.
//! - [`own_launcher`]: a project's own launcher.
//! - [`pad_bridge`]: PS4 and PS5 pads as Xbox pads.
//! - [`quit_hotkey`]: the quit hotkey.
//! - [`proton`]: Proton on Linux.
//! - [`runner`]: Windows builds on a Mac or on Linux.
//! - [`shader_cache`]: the shader cache a project keeps.
//! - [`second_start`]: no second game while one runs.
//! - [`release_check`]: whether the channel build about to start is an official one.
//! - [`guard`]: the anti-cheat's program beside the game.
//! - [`attached_start`]: a start of a game another launcher started, into a server and back.
//! - [`channel_crashes`]: a channel build's crash log after a failed run.

pub(crate) mod asset_ask;
pub(crate) mod attached_start;
pub(crate) mod channel;
pub(crate) mod channel_crashes;
pub(crate) mod env;
pub(crate) mod env_preset;
pub(crate) mod follow;
pub(crate) mod fullscreen;
mod game_start;
pub(crate) mod guard;
pub(crate) mod install_lock;
pub(crate) mod linux_runner;
pub(crate) mod native_nvidia;
pub(crate) mod online_play;
pub(crate) mod options;
pub(crate) mod own;
pub(crate) mod own_launcher;
pub(crate) mod pad_bridge;
pub(crate) mod plan;
pub(crate) mod presets;
pub(crate) mod proton;
pub(crate) mod quit_hotkey;
pub(crate) mod record;
pub(crate) mod release_check;
pub(crate) mod reshade;
pub(crate) mod run;
pub(crate) mod runner;
pub(crate) mod script_preset;
pub(crate) mod second_start;
pub(crate) mod server;
pub(crate) mod session;
pub(crate) mod shader_cache;
pub(crate) mod standalone;
#[cfg(test)]
mod start_line_tests;
pub(crate) mod start_record;
pub(crate) mod streamline;
pub(crate) mod switch_guide;
pub(crate) mod switches;
pub(crate) mod vicemods;
pub(crate) mod victory;
pub(crate) mod warm;

pub(crate) use server::OnlineServer;
pub(crate) use session::PlaySession;
