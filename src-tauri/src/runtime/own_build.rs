// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The client package of ROME VI's channels: its files, and the script that starts it. The runtime
//! in it is a fork of VODKA with ROME VI's framework beside it.

use std::path::{Path, PathBuf};

use super::start::{Script, StartLine};
use super::Runtime;

pub(crate) const RUNTIME: Runtime = Runtime {
    start: StartLine::Script(&SCRIPT),
    romevi_in_single_player: false,
};

/// The runtime's program in the package, without its ending: the process the game runs as.
pub(crate) const PROGRAM: &str = "larp-multiplayer";
/// The program, the start script and the framework, in the package, with `/`.
const PROGRAM_FILE: &str = "bin/larp-multiplayer.exe";
const START_SCRIPT: &str = "bin/launch.ps1";
const FRAMEWORK: &str = "framework/romevi-client.dll";
/// Prepares the shaders without starting the game, unless the package names another.
pub(crate) const PREPARE_SCRIPT: &str = "bin/prepare-shaders.ps1";
/// Where the script writes the game's output.
const LOG: &str = "logs/play.log";
/// Names the shader cache its channel's builds share to the script.
pub(crate) const CACHE_VARIABLE: &str = "ROMEVI_CACHE_DIR";

/// `launch.ps1`: into a server the program with the framework; in single player the same program
/// without it, as the plain game.
const SCRIPT: Script = Script {
    file: START_SCRIPT,
    into_server: "-Multiplayer",
    single_player: "-SinglePlayer",
    series_s: "-SeriesS",
    // It skips the intro movies unless told.
    with_intro: "-Intro",
    cache_variable: CACHE_VARIABLE,
};

fn file(package: &Path, name: &str) -> PathBuf {
    name.split('/')
        .fold(package.to_path_buf(), |path, part| path.join(part))
}

/// What a folder lacks to be such a package: the first file missing, or None.
pub(crate) fn missing_from(folder: &Path) -> Option<&'static str> {
    [START_SCRIPT, PROGRAM_FILE, FRAMEWORK]
        .into_iter()
        .find(|name| !file(folder, name).is_file())
}

/// The program of the package in `folder`.
pub(crate) fn program_in(folder: &Path) -> PathBuf {
    file(folder, PROGRAM_FILE)
}

/// The package the program `exe` is in: the folder above its `bin`, with the start script.
pub(crate) fn package_of(exe: &Path) -> Option<PathBuf> {
    exe.parent()
        .and_then(Path::parent)
        .filter(|folder| file(folder, START_SCRIPT).is_file())
        .map(Path::to_path_buf)
}

/// The game's output of the last start of the package in `folder`.
pub(crate) fn log_in(folder: &Path) -> PathBuf {
    file(folder, LOG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_is_known_by_its_three_files_and_found_from_its_program() {
        let root = std::env::temp_dir().join(format!("romevi-own-build-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(missing_from(&root), Some(START_SCRIPT));
        assert_eq!(package_of(&program_in(&root)), None);
        for name in [START_SCRIPT, PROGRAM_FILE, FRAMEWORK] {
            let at = file(&root, name);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, "").unwrap();
        }
        assert_eq!(missing_from(&root), None);
        assert_eq!(package_of(&program_in(&root)), Some(root.clone()));
        std::fs::remove_file(file(&root, FRAMEWORK)).unwrap();
        assert_eq!(missing_from(&root), Some(FRAMEWORK));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
