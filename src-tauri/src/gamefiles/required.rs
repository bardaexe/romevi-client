// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files a game folder must hold, and how long a check of them is trusted.

pub(crate) const EXE_NAME: &str = "game_scarlett_master.exe";

/// What a game folder must hold: the executable, its config and the main archives.
pub(crate) const REQUIRED: &[&str] = &[
    EXE_NAME,
    "MicrosoftGame.Config",
    "common.rpf",
    "data.rpf",
    "levels.rpf",
    "script.rpf",
    "shaders.rpf",
    "textures.rpf",
];

/// How long the game files are trusted before they are looked at again.
pub(crate) const FILES_RECHECK: std::time::Duration = std::time::Duration::from_secs(3);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamefiles::check::game_program_problem;

    #[test]
    fn the_game_program_must_start_like_a_windows_program() {
        let root = std::env::temp_dir().join(format!("vl-game-magic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        assert!(
            game_program_problem(&root).is_none(),
            "a missing file is not this check's"
        );
        std::fs::write(root.join(EXE_NAME), b"PKzip archive").unwrap();
        let problem = game_program_problem(&root).expect("a zip under the game's name");
        assert!(problem.contains("not a Windows program"));
        std::fs::write(root.join(EXE_NAME), b"MZ\x90\x00").unwrap();
        assert!(game_program_problem(&root).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
}
