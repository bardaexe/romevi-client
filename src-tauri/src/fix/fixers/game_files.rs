// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixing the game folder: copying the missing files back or finding the folder again.

use crate::gamefiles::check::game_not_found;
use crate::gamefiles::check::missing_game_files;
use crate::gamefiles::search::game_search_places;
use crate::gamefiles::search::game_search_start;
use crate::gamefiles::search::search_for_game;
use crate::play::plan::Launch;
use std::path::PathBuf;
/// Finds the game folder again: in the chosen folder, under it, on another drive under
/// the same path, else in the home folder and on every drive. Accepts only a folder with
/// every file. With no folder chosen (#365, #367, #368, #373) the search starts at the home
/// folder and the drives.
pub(crate) fn fix_game_files(launch: &mut Launch, log: &dyn Fn(String)) -> Result<String, String> {
    let places = game_search_places(
        &launch.game_dir,
        crate::platform::home_folder(),
        crate::platform::game_search_roots(),
    );
    fix_game_files_in(launch, &places, log)
}

/// [`fix_game_files`] searching `places` after the chosen folder.
pub(crate) fn fix_game_files_in(
    launch: &mut Launch,
    places: &[PathBuf],
    log: &dyn Fn(String),
) -> Result<String, String> {
    let chosen = launch.game_dir.clone();
    if chosen.is_dir() {
        let missing = missing_game_files(&chosen);
        if !missing.is_empty() {
            log(format!("Not in the chosen folder: {}.", missing.join(", ")));
        }
    }
    log(game_search_start(&chosen, places));
    let search = search_for_game(&chosen, places);
    if let Some(found) = search.complete {
        launch.game_dir = found.clone();
        log(format!("Every required file is in {}.", found.display()));
        return Ok(format!(
            "Found the game in {} and checked every required file.",
            found.display()
        ));
    }
    Err(game_not_found(&search, places))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamefiles::check::game_files_ok;
    use crate::gamefiles::required::REQUIRED;
    use crate::gamefiles::EXE_NAME;
    #[cfg(test)]
    use crate::play::plan::test_launch;
    use std::sync::Mutex;

    #[test]
    fn the_game_folder_is_found_again_with_every_file() {
        let root = std::env::temp_dir().join(format!("romevi-find-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let real = root.join("real");
        std::fs::create_dir_all(&real).unwrap();
        for name in REQUIRED {
            std::fs::write(real.join(name), b"file").unwrap();
        }
        let mut launch = test_launch(root.clone());
        assert!(!game_files_ok(&launch.game_dir));
        fix_game_files(&mut launch, &|_| {}).unwrap();
        assert_eq!(launch.game_dir, real);
        assert!(game_files_ok(&launch.game_dir));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_partial_copy_does_not_hide_the_whole_game_folder() {
        // #213, #218, #240: a folder with the program but not every file came first and stopped
        // the search; the log now says which files the chosen folder lacks.
        let root = std::env::temp_dir().join(format!("romevi-partial-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let partial = root.join("a-partial");
        let real = root.join("b-real");
        std::fs::create_dir_all(&partial).unwrap();
        std::fs::create_dir_all(&real).unwrap();
        std::fs::write(partial.join(EXE_NAME), b"file").unwrap();
        for name in REQUIRED {
            std::fs::write(real.join(name), b"file").unwrap();
        }
        assert_eq!(missing_game_files(&real), Vec::<&str>::new());
        assert_eq!(missing_game_files(&partial).len(), REQUIRED.len() - 1);
        let mut launch = test_launch(partial.clone());
        let lines = Mutex::new(Vec::new());
        let error = fix_game_files_in(&mut launch, &[], &|line| lines.lock().unwrap().push(line))
            .unwrap_err();
        assert!(lines.lock().unwrap()[0].contains("shaders.rpf"));
        // Nothing whole was found: the message names the partial copy and what it lacks.
        assert!(error.contains(&partial.display().to_string()));
        assert!(error.contains("shaders.rpf"));
        let mut launch = test_launch(root.clone());
        fix_game_files(&mut launch, &|_| {}).unwrap();
        assert_eq!(launch.game_dir, real);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_game_is_found_four_folders_down_in_a_searched_place() {
        // A copy unpacked as <home>/Downloads/<copy>/<title>: three folders down from the home
        // folder, four from a drive's root. The old three-level walk from the drives missed it.
        let root =
            std::env::temp_dir().join(format!("romevi-search-places-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        let game = home.join("Downloads").join("copy").join("title");
        std::fs::create_dir_all(&game).unwrap();
        for name in REQUIRED {
            std::fs::write(game.join(name), b"file").unwrap();
        }
        let drive = root.join("drive");
        let partial = drive.join("a").join("b").join("c");
        std::fs::create_dir_all(&partial).unwrap();
        std::fs::write(partial.join(EXE_NAME), b"file").unwrap();
        let mut launch = test_launch(PathBuf::new());
        let lines = Mutex::new(Vec::new());
        fix_game_files_in(&mut launch, &[home.clone(), drive.clone()], &|line| {
            lines.lock().unwrap().push(line)
        })
        .unwrap();
        assert_eq!(launch.game_dir, game);
        assert!(lines.lock().unwrap()[0].starts_with("No game folder is chosen. Searching"));
        // Only the partial copy on the drive: named, with what it lacks.
        let mut launch = test_launch(PathBuf::new());
        let error =
            fix_game_files_in(&mut launch, std::slice::from_ref(&drive), &|_| {}).unwrap_err();
        assert!(error.contains(&partial.display().to_string()), "{error}");
        assert!(error.contains("MicrosoftGame.Config"), "{error}");
        // Nothing at all: where it looked, never an empty place.
        let empty = root.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let error =
            fix_game_files_in(&mut launch, std::slice::from_ref(&empty), &|_| {}).unwrap_err();
        assert!(
            error.contains(&format!("was found in {}, 4 folders down", empty.display())),
            "{error}"
        );
        assert_eq!(
            fix_game_files_in(&mut launch, &[], &|_| {}).unwrap_err(),
            "There was no drive to search. Choose your game folder with Browse."
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
