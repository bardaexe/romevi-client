// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One start of the game: the same question for every runtime ([`Start`]), and the line each is
//! started by ([`Runtime::command`]). `tests/golden/start-lines.txt` holds every line.

use std::path::Path;
use std::process::Command;

use super::{Folders, Options, Profile, Runtime};
use crate::platform::hide_window;

/// What a start is asked for. A runtime leaves aside what it has no use for.
pub(crate) struct Start<'a> {
    /// The runtime's program, or the package it is in for one started by a script.
    pub at: &'a Path,
    /// The game's program; a package reads the game's folder from a file of its own.
    pub game: &'a Path,
    /// Into a server; else single player.
    pub into_server: bool,
    /// The console model the game sees is the smaller one.
    pub series_s: bool,
    /// The card's video memory, in GB, when the launcher knows it.
    pub vram_gb: Option<f64>,
    pub options: Options,
    pub folders: Folders<'a>,
    /// The player's own `NAME=value` lines, and arguments.
    pub switches: &'a str,
    pub arguments: &'a [String],
    /// What ROME VI in the game is told.
    pub told: &'a [(&'static str, String)],
}

/// How a runtime is started.
#[derive(Debug)]
pub(crate) enum StartLine {
    /// By its own program, as its table says.
    Program(&'static Profile),
    /// By a PowerShell script in its package.
    Script(&'static Script),
}

/// A package's start script and its arguments.
#[derive(Debug)]
pub(crate) struct Script {
    /// In the package, with `/`.
    pub file: &'static str,
    pub into_server: &'static str,
    pub single_player: &'static str,
    pub series_s: &'static str,
    pub with_intro: &'static str,
    /// Names the shader cache, for a package that takes one.
    pub cache_variable: &'static str,
}

impl Script {
    fn command(&self, start: &Start) -> Command {
        let mut command = Command::new("powershell.exe");
        hide_window(&mut command);
        let script = self
            .file
            .split('/')
            .fold(start.at.to_path_buf(), |path, part| path.join(part));
        command
            .current_dir(start.at)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(script)
            .arg(if start.into_server {
                self.into_server
            } else {
                self.single_player
            });
        if start.series_s {
            command.arg(self.series_s);
        }
        if !start.options.skip_intro {
            command.arg(self.with_intro);
        }
        if let Some(cache) = start.folders.cache {
            command.env(self.cache_variable, cache);
        }
        command
    }
}

impl Runtime {
    /// What starts the game with this runtime.
    pub(crate) fn command(&self, start: &Start) -> Command {
        let mut command = match self.start {
            StartLine::Program(profile) => profile.command(start),
            StartLine::Script(script) => script.command(start),
        };
        for (name, value) in start.told {
            command.env(name, value);
        }
        command
    }
}
