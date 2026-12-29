// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! ROME VI by the VIPortLive team: a community launcher for VIctory-based
//! projects that run an Xbox Series game on PC. Forked from Mandyhub by
//! Zettrox. This is the entry: the command line (cli/) when asked, else the window
//! (window/), a Tauri shell around the web UI in ../src with the launcher (app/) behind the
//! commands of api/commands.rs and window/commands.rs.
//!
//! No game files are included or downloaded: the player supplies their own.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// The package build uses only a part of the launcher (`online/mod_packed.rs`).
#![cfg_attr(
    not(feature = "updater"),
    allow(dead_code, unused_imports, unused_variables)
)]

// First, so its `msg!` and `msg_str!` (core/i18n) are there for every module below.
#[macro_use]
mod core;
mod api;
#[cfg(test)]
mod api_golden_tests;
mod app;
mod bench;
mod build;
mod cli;
mod dev;
mod fix;
mod game_settings;
mod gamefiles;
mod integrations;
mod job;
mod mods;
mod net;
mod online;
mod platform;
mod play;
mod projects;
mod runtime;
mod saves;
#[cfg(feature = "updater")]
mod selfupdate;
mod settings;
mod window;

fn main() {
    // Before anything else: Finder and the Dock give an app a bare PATH, and an
    // AppImage's libraries must not reach the programs the launcher starts.
    crate::core::startup_trace::mark("process");
    platform::init_environment();
    crate::core::startup_trace::mark("environment");
    // Also before any thread: the saved proxy goes in the environment, where ureq,
    // Git and Cargo read it. A changed proxy applies at the next start.
    crate::net::proxy::apply(settings::store::load().proxy_url());
    crate::core::startup_trace::mark("settings and proxy");
    // The command line without a window (cli/): `cli <command>`, and the old flags
    // `--fix`, `--dev-run`, `--runtime-deps` and `--dump-snapshot`. Exits when it ran.
    #[cfg(feature = "updater")]
    cli::run_if_asked();
    crate::core::startup_trace::mark("command line");
    settings::legacy::migrate_old_folders();
    crate::core::startup_trace::mark("old folders");
    let args: Vec<String> = std::env::args().collect();
    match window::companion::asked(&args) {
        Some(asked) => std::process::exit(window::companion::answer(&asked)),
        #[cfg(feature = "updater")]
        None => window::run(),
        #[cfg(not(feature = "updater"))]
        None => window::companion::alone(),
    }
}
