// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The game runtimes the launcher can start the game with (layer 2): one description each
//! ([`Runtime`]), and all that is particular to one. **Nothing outside this folder names a runtime**
//! or asks which one it is; it asks the description what the runtime can do
//! (`scripts/check-runtime-names.mjs` fails on a new name elsewhere).
//!
//! - [`start`]: one start of the game, and the line each runtime is started by.
//! - [`profile`]: a runtime started by its own program, as data.
//! - `larp`: larp and its forks, VODKA among them.
//! - [`options_file`]: the settings file they read, and what each option offers.
//! - [`log`]: what a runtime's output says.
//! - [`own_build`]: the client package of ROME VI's channels, started by its script.
//!
//! VIctory and its forks are built from source by the launcher and have modules of their own
//! (`play/victory.rs` and others); they have no description here and are not asked.

mod larp;
pub(crate) mod log;
pub(crate) mod options_file;
mod options_left_out;
pub(crate) mod own_build;
pub(crate) mod profile;
#[cfg(test)]
mod stand_in_tests;
pub(crate) mod start;

use std::path::{Path, PathBuf};

/// What is known of the problems a runtime's output shows, and their ids.
pub(crate) mod problems {
    pub(crate) use super::larp::{known_crash, CRASH_ID, STALL_ID, WATER_TARGET_ID};
    /// What the output says when the game stopped on an exception nothing took.
    pub(crate) const CRASHED: &str = super::larp::LOG.crashed;
}

/// How Vice Mods VI's contract names runtimes, and what a launcher profile carries for it.
pub(crate) mod mods {
    pub(crate) use super::larp::{
        mods_name, plays_with_mods, CACHE_VARIABLE, DATA_VARIABLE, MODS_NAMES, MODS_OPTIONS,
        REPLACEMENTS_VARIABLE,
    };
}

/// Where a runtime started on its own keeps its saves.
pub(crate) mod own_saves {
    pub(crate) use super::larp::{
        is_a_forks_folder, own_data, DATA_VARIABLE, NAMED_SAVES, OWN_SAVES,
    };
}

/// Whether a program of this name (lower case, without its ending) is a runtime described here.
pub(crate) fn is_program_name(stem: &str) -> bool {
    larp::PROGRAMS.contains(&stem)
}

pub(crate) use profile::{Folders, Options, Profile};
pub(crate) use start::{Start, StartLine};

/// The file the launcher of `program`'s runtime keeps locked while a game or an update of it runs, when
/// it has one and has made it ([`crate::play::install_lock`]).
pub(crate) fn install_lock(program: &Path) -> Option<PathBuf> {
    let lock = program.with_file_name(larp::install_lock(program)?);
    lock.is_file().then_some(lock)
}

/// What the launcher knows of one runtime.
#[derive(Debug)]
pub(crate) struct Runtime {
    /// What starts the game.
    pub start: StartLine,
    /// Its single player has ROME VI in it, idle: the overlay, and a way to a server.
    pub romevi_in_single_player: bool,
}

/// The runtime of ROME VI's own builds.
pub(crate) const OWN: &Runtime = &own_build::RUNTIME;

/// The runtime `program` is and its launch profile, when it is one the launcher starts by its own
/// program; None for a VIctory build, or a program that is no runtime.
pub(crate) fn of_program(program: &Path) -> Option<(&'static Runtime, &'static Profile)> {
    let found = profile::for_program(program)?;
    larp::ALL.iter().find_map(|runtime| match runtime.start {
        StartLine::Program(profile) if std::ptr::eq(profile, found) => Some((*runtime, profile)),
        _ => None,
    })
}

/// The launch profile of `program`'s runtime.
pub(crate) fn profile_of(program: &Path) -> Option<&'static Profile> {
    profile::for_program(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_of_a_described_runtime_is_found_and_no_other() {
        let (larp, profile) = of_program(Path::new("x/larp.exe")).expect("larp");
        assert_eq!(profile.program, "larp");
        // Neither has ROME VI in its single player yet.
        assert!(!larp.romevi_in_single_player && !OWN.romevi_in_single_player);
        assert!(of_program(Path::new("x/victory.exe")).is_none());
    }

    #[test]
    fn only_a_lock_the_runtimes_own_launcher_made_is_taken() {
        let folder =
            std::env::temp_dir().join(format!("romevi-runtime-lock-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("VODKA.exe");
        assert_eq!(install_lock(&program), None, "it was never started there");
        let lock = folder.join(".vodka-install.lock");
        std::fs::write(&lock, "").unwrap();
        assert_eq!(install_lock(&program), Some(lock));
        for other in ["larp.exe", "victory-amd.exe", "larp-znver5.exe"] {
            assert_eq!(install_lock(&folder.join(other)), None, "{other}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
