// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checking a game folder before a start: the game program, LARP's files, and what is missing.

use crate::gamefiles::required::REQUIRED;
use crate::gamefiles::search::listed_places;
use crate::gamefiles::search::GameSearch;
use crate::gamefiles::search::GAME_SEARCH_DEPTH;
use crate::gamefiles::EXE_NAME;
use std::path::Path;
use std::path::PathBuf;

/// Every required game file is in `dir`.
/// The game's program must be a Windows program, which starts with "MZ". A damaged copy, or
/// another file under the game's name, does not; the game's loader then fails with
/// "malformed image". Returns the message for the player when it does not. A missing file
/// is left to the file check.
/// The first bytes of every Windows program ("MZ").
const WINDOWS_PROGRAM_MAGIC: &[u8; 2] = b"MZ";

pub(crate) fn game_program_problem(dir: &Path) -> Option<String> {
    let path = dir.join(EXE_NAME);
    let mut magic = [0u8; WINDOWS_PROGRAM_MAGIC.len()];
    let read = std::fs::File::open(&path)
        .and_then(|mut file| std::io::Read::read_exact(&mut file, &mut magic));
    match read {
        Ok(()) if &magic == WINDOWS_PROGRAM_MAGIC => None,
        Ok(()) => Some(format!(
            "The game's program {} is not a Windows program, so the game cannot load it. Copy the game files again from your own copy, then press Play.",
            path.display()
        )),
        // Listed in the folder but not readable (#320): the build would stop at once with
        // "reading …game_scarlett_master.exe" and exit code 1. A missing file is left to the
        // file check.
        Err(error) if path.is_file() => Some(game_program_unreadable(&path, &error)),
        Err(_) => None,
    }
}

/// The size of the graphics texture database in the retail game (larpcity/larp,
/// docs/setup-and-quickstart.md).
pub(crate) const TTDB_GRAPHICS_SIZE: u64 = 34_411_776;

/// What larp's makers found stops it in an incomplete game copy (larpcity/larp,
/// GPL-3.0-or-later, docs/troubleshooting-and-crashes.md): no `appdata0.rpf` beside the
/// game's program (a stop within a second, +0x2237178), or a `data\ttdb` folder without
/// `graphics\ttdb_graphics.ttpf` (a stop entering the world, +0x3e42541). The stop, if any,
/// and lines for the log: a database of another size, or no `data\ttdb` at all, is only
/// noted, as another version of the game may differ.
pub(crate) fn larp_game_folder_problem(dir: &Path) -> (Option<String>, Vec<String>) {
    let mut notes = Vec::new();
    if !dir.join(EXE_NAME).is_file() {
        // The file check names a missing program.
        return (None, notes);
    }
    if !dir.join("appdata0.rpf").is_file() {
        let renamed = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .find(|name| {
                let lower = name.to_ascii_lowercase();
                lower.starts_with("appdata0") && lower.ends_with(".rpf")
            });
        let folder = dir.display();
        return (
            Some(match renamed {
                Some(name) => msg!(
                    "The game folder {folder} has {name} but no appdata0.rpf, so the game would stop within a second. Rename {name} to appdata0.rpf, then press Play."
                ),
                None => msg!(
                    "The game folder {folder} has no appdata0.rpf beside game_scarlett_master.exe, so the game would stop within a second. Choose the folder that holds the game's program together with its .rpf files, or copy appdata0.rpf from your own copy of the game, then press Play."
                ),
            }),
            notes,
        );
    }
    let ttdb = dir.join("data").join("ttdb");
    let graphics = ttdb.join("graphics").join("ttdb_graphics.ttpf");
    match std::fs::metadata(&graphics) {
        Ok(meta) if meta.len() != TTDB_GRAPHICS_SIZE => notes.push(format!(
            "{} is {} bytes, not the {TTDB_GRAPHICS_SIZE} of the retail game: if the game stops a few seconds after the title screen, copy it again from your own copy.",
            graphics.display(),
            meta.len()
        )),
        Ok(_) => {}
        Err(_) if ttdb.is_dir() => {
            let folder = dir.display();
            return (
                Some(msg!(
                    "The game folder {folder} has data\\ttdb but not data\\ttdb\\graphics\\ttdb_graphics.ttpf, so the game would stop as it enters the world. Copy that file from your own complete copy of the game into the same place, then press Play."
                )),
                notes,
            );
        }
        Err(_) => notes.push(format!(
            "{} was not found: if the game stops a few seconds after the title screen, the game copy is incomplete.",
            graphics.display()
        )),
    }
    (None, notes)
}

/// What to do when the game's program at `path` is listed but cannot be opened.
pub(crate) fn game_program_unreadable(path: &Path, error: &std::io::Error) -> String {
    let path = path.display();
    msg!(
        "The game's program {path} is in the game folder but cannot be opened ({error}), so the build cannot start the game. Copy the game files from your own copy into a folder of your own (a game installed by the Xbox app or the Microsoft Store keeps its files closed to other programs), choose that folder in Settings, then press Play."
    )
}

pub(crate) fn game_files_ok(dir: &Path) -> bool {
    missing_game_files(dir).is_empty()
}

/// The required game files `dir` lacks, for the log: which one is missing says whether the
/// copy is partial or another kind of package.
pub(crate) fn missing_game_files(dir: &Path) -> Vec<&'static str> {
    REQUIRED
        .iter()
        .copied()
        .filter(|name| !dir.join(name).is_file())
        .collect()
}

/// Why the search found no game folder, and what to do.
pub(crate) fn game_not_found(search: &GameSearch, places: &[PathBuf]) -> String {
    if let Some((dir, missing)) = &search.partial {
        return format!(
            "The game's program is in {}, but that folder lacks {}. Copy every game file from your own copy into one folder, then choose it with Browse.",
            dir.display(),
            missing.join(", ")
        );
    }
    if places.is_empty() {
        return "There was no drive to search. Choose your game folder with Browse.".to_string();
    }
    format!(
        "No folder with every required game file ({EXE_NAME}, MicrosoftGame.Config and the .rpf archives) was found in {}, {GAME_SEARCH_DEPTH} folders down. Choose your game folder with Browse.",
        listed_places(places)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_incomplete_game_copy_is_named_before_larp_starts() {
        let dir = std::env::temp_dir().join(format!("vil-larp-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // No program: left to the file check.
        assert_eq!(larp_game_folder_problem(&dir), (None, vec![]));
        std::fs::write(dir.join(EXE_NAME), b"MZ").unwrap();
        // A renamed package is named.
        std::fs::write(dir.join("appdata0 (1).rpf"), b"x").unwrap();
        let (stop, _) = larp_game_folder_problem(&dir);
        assert!(stop.is_some_and(|stop| stop.contains("Rename appdata0 (1).rpf")));
        std::fs::remove_file(dir.join("appdata0 (1).rpf")).unwrap();
        let (stop, _) = larp_game_folder_problem(&dir);
        assert!(stop.is_some_and(|stop| stop.contains("no appdata0.rpf")));
        std::fs::write(dir.join("appdata0.rpf"), b"x").unwrap();
        // No ttdb folder at all: only noted.
        let (stop, notes) = larp_game_folder_problem(&dir);
        assert_eq!(stop, None);
        assert_eq!(notes.len(), 1);
        // A ttdb folder without the graphics database: stopped.
        std::fs::create_dir_all(dir.join("data/ttdb/graphics")).unwrap();
        let (stop, _) = larp_game_folder_problem(&dir);
        assert!(stop.is_some_and(|stop| stop.contains("ttdb_graphics.ttpf")));
        // Another size: only noted.
        std::fs::write(dir.join("data/ttdb/graphics/ttdb_graphics.ttpf"), b"short").unwrap();
        let (stop, notes) = larp_game_folder_problem(&dir);
        assert_eq!(stop, None);
        assert!(notes[0].contains("not the 34411776"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
