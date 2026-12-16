// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding the game folder: in the places it usually is, on every drive, and again after it
//! moved.

use crate::gamefiles::check::missing_game_files;
use crate::gamefiles::EXE_NAME;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;

/// A folder from what the player typed or picked: quotes and spaces off, and
/// the folder of a file if a file was given (the game's exe, say).
pub(crate) fn normalize_dir(s: &str) -> PathBuf {
    let t = s.trim().trim_matches('"').trim();
    let p = PathBuf::from(t);
    if p.is_file() {
        p.parent().map(Path::to_path_buf).unwrap_or(p)
    } else {
        p
    }
}

/// The folder holding the game's exe: `dir` itself or a folder under it, at
/// most `depth` levels down.
pub(crate) fn find_game_in(dir: &Path, depth: u32) -> Option<PathBuf> {
    find_game_where(dir, depth, &|_| true)
}

/// [`find_game_in`], taking only a folder `accept` agrees to: a folder with the game's program
/// but not every file (a partial copy) does not hide a whole one further on.
pub(crate) fn find_game_where(
    dir: &Path,
    depth: u32,
    accept: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    walk_for_game(dir, depth, accept, &[])
}

/// [`find_game_where`], not going into the folders in `skip` (searched already).
pub(crate) fn walk_for_game(
    dir: &Path,
    depth: u32,
    accept: &dyn Fn(&Path) -> bool,
    skip_folders: &[PathBuf],
) -> Option<PathBuf> {
    if dir.join(EXE_NAME).is_file() && accept(dir) {
        return Some(dir.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_lowercase();
        // Not worth walking into.
        let skip = [
            "windows",
            "program files",
            "program files (x86)",
            "programdata",
            "appdata",
            // macOS
            "library",
            "system",
            "private",
            "applications",
            "volumes",
        ];
        if name.starts_with('$') || name.starts_with('.') || skip.contains(&name.as_str()) {
            continue;
        }
        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            let path = e.path();
            if skip_folders.iter().any(|done| same_folder(done, &path)) {
                continue;
            }
            if let Some(found) = walk_for_game(&path, depth - 1, accept, skip_folders) {
                return Some(found);
            }
        }
    }
    None
}

/// How many folders down the search for the game walks under the home folder and each
/// drive's root: deep enough for `D:\Games\Xbox\<title>\Content` and
/// `<home>\Downloads\<copy>\<title>`.
pub(crate) const GAME_SEARCH_DEPTH: u32 = 4;

/// Where the search for the game looks after the chosen folder, in order: the player's home
/// folder (a copy unpacked in Downloads, on the Desktop or in Documents), then the root of
/// every drive or disk. Each place once, and not the chosen folder, which is searched first.
pub(crate) fn game_search_places(
    chosen: &Path,
    home: Option<PathBuf>,
    roots: Vec<PathBuf>,
) -> Vec<PathBuf> {
    let mut places: Vec<PathBuf> = Vec::new();
    for place in home.into_iter().chain(roots) {
        if place.as_os_str().is_empty()
            || same_folder(&place, chosen)
            || places.iter().any(|known| same_folder(known, &place))
        {
            continue;
        }
        places.push(place);
    }
    places
}

/// Whether two paths name the same folder, ignoring a trailing separator (and case on
/// Windows). An empty path is no folder.
pub(crate) fn same_folder(a: &Path, b: &Path) -> bool {
    fn text(path: &Path) -> Option<String> {
        let text = path.to_string_lossy();
        if text.is_empty() {
            return None;
        }
        let trimmed = text.trim_end_matches(['\\', '/']);
        let trimmed = if trimmed.is_empty() {
            &text[..1]
        } else {
            trimmed
        };
        Some(if cfg!(windows) {
            trimmed.to_lowercase()
        } else {
            trimmed.to_string()
        })
    }
    matches!((text(a), text(b)), (Some(a), Some(b)) if a == b)
}

/// What a search for the game found: a folder with every required file, else the first folder
/// with the game's program that lacks some (a partial copy) and what it lacks.
pub(crate) struct GameSearch {
    pub(crate) complete: Option<PathBuf>,
    pub(crate) partial: Option<(PathBuf, Vec<&'static str>)>,
}

/// Looks for a folder with every required game file: in `chosen` and under it, under the same
/// path on a drive that changed letter, then in each of `places` ([`game_search_places`]).
pub(crate) fn search_for_game(chosen: &Path, places: &[PathBuf]) -> GameSearch {
    let partial = std::cell::RefCell::new(None);
    let complete = |dir: &Path| {
        let missing = missing_game_files(dir);
        if missing.is_empty() {
            return true;
        }
        partial
            .borrow_mut()
            .get_or_insert_with(|| (dir.to_path_buf(), missing));
        false
    };
    let mut found = None;
    let mut walked: Vec<PathBuf> = Vec::new();
    if chosen.is_dir() {
        found = find_game_where(chosen, 3, &complete);
        walked.push(chosen.to_path_buf());
    }
    if found.is_none() {
        found = find_moved_game(chosen).filter(|dir| complete(dir));
    }
    for place in places {
        if found.is_some() {
            break;
        }
        found = walk_for_game(place, GAME_SEARCH_DEPTH, &complete, &walked);
        walked.push(place.clone());
    }
    GameSearch {
        complete: found,
        partial: partial.into_inner(),
    }
}

/// The places a search walks, for the log: `C:\Users\me, C:\, D:\`.
pub(crate) fn listed_places(places: &[PathBuf]) -> String {
    places
        .iter()
        .map(|place| place.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The part of a saved folder after its drive: `Games\Scarlett` for `E:\Games\Scarlett`.
pub(crate) fn folder_tail(saved: &Path) -> Option<PathBuf> {
    let tail: PathBuf = saved
        .components()
        .skip_while(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
        .collect();
    (!tail.as_os_str().is_empty()).then_some(tail)
}

/// The same folder on another connected drive or volume that holds the game,
/// for when the drive letter or volume name changed (an external SSD that
/// came back as F: instead of E:, a volume that remounted under another name).
pub(crate) fn find_moved_game(saved: &Path) -> Option<PathBuf> {
    let tail = folder_tail(saved)?;
    crate::platform::moved_folder_candidates(saved, &tail)
        .into_iter()
        .find(|candidate| candidate.join(EXE_NAME).is_file())
}

pub(crate) fn drive_connected(dir: &Path) -> bool {
    crate::platform::drive_connected(dir)
}

/// The home folder, then every drive's or volume's folders, four levels down, for the game: a
/// folder with every required file, else the first with the game's program (the file list
/// then shows what it lacks).
pub(crate) fn search_drives() -> Result<String, String> {
    let places = game_search_places(
        Path::new(""),
        crate::platform::home_folder(),
        crate::platform::game_search_roots(),
    );
    let search = search_for_game(Path::new(""), &places);
    match search.complete.or(search.partial.map(|(dir, _)| dir)) {
        Some(found) => Ok(found.display().to_string()),
        None => Err(msg_str!(
            "The game was not found on any drive. Choose its folder with Browse."
        )
        .into()),
    }
}

/// The log's line on where the search for the game looks.
pub(crate) fn game_search_start(chosen: &Path, places: &[PathBuf]) -> String {
    let chosen_text = chosen.display().to_string();
    match (chosen_text.is_empty(), places.is_empty()) {
        (true, true) => "No game folder is chosen and there is no drive to search.".to_string(),
        (true, false) => format!(
            "No game folder is chosen. Searching for the game files in {}, {GAME_SEARCH_DEPTH} folders down.",
            listed_places(places)
        ),
        (false, true) => format!("Searching for the game files from {chosen_text} onwards."),
        (false, false) => format!(
            "Searching for the game files from {chosen_text} onwards, then in {}, {GAME_SEARCH_DEPTH} folders down.",
            listed_places(places)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamefiles::check::game_files_ok;
    use crate::gamefiles::required::REQUIRED;
    use crate::launcher::fix_game_files;
    use crate::launcher::fix_game_files_in;
    #[cfg(test)]
    use crate::play::plan::test_launch;
    use crate::Mutex;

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
    fn with_no_game_folder_chosen_the_search_starts_at_home_and_the_drives() {
        // #365, #367, #368, #373: no folder chosen, and the log said "from  onwards".
        let home = PathBuf::from(if cfg!(windows) {
            r"C:\Users\me"
        } else {
            "/home/me"
        });
        let roots: Vec<PathBuf> = if cfg!(windows) {
            vec![r"C:\".into(), r"D:\".into(), r"c:\".into()]
        } else {
            vec![
                "/media/me/SSD".into(),
                "/mnt/games".into(),
                "/media/me/SSD/".into(),
            ]
        };
        let places = game_search_places(Path::new(""), Some(home.clone()), roots.clone());
        // The home folder first, then each drive once.
        assert_eq!(
            places,
            vec![home.clone(), roots[0].clone(), roots[1].clone()]
        );
        let line = game_search_start(Path::new(""), &places);
        assert!(line.starts_with("No game folder is chosen. Searching for the game files in "));
        assert!(line.contains(&home.display().to_string()));
        assert!(!line.contains(" onwards"));
        // A chosen folder is searched on its own first, not again among the places.
        let places = game_search_places(&home, Some(home.clone()), roots.clone());
        assert_eq!(places, vec![roots[0].clone(), roots[1].clone()]);
        let line = game_search_start(&home, &places);
        assert!(line.contains(&format!("from {} onwards, then in ", home.display())));
        // No home and no drive: said plainly, no empty list.
        assert!(game_search_places(Path::new(""), None, Vec::new()).is_empty());
        assert_eq!(
            game_search_start(Path::new(""), &[]),
            "No game folder is chosen and there is no drive to search."
        );
    }

    #[test]
    fn same_folder_ignores_a_trailing_separator() {
        assert!(same_folder(Path::new("/home/me/"), Path::new("/home/me")));
        assert!(same_folder(Path::new("/"), Path::new("/")));
        assert!(!same_folder(Path::new(""), Path::new("")));
        assert!(!same_folder(Path::new("/home/me"), Path::new("/home/meg")));
        if cfg!(windows) {
            assert!(same_folder(
                Path::new(r"C:\Users\Me"),
                Path::new(r"c:\users\me\")
            ));
        }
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

    #[cfg(all(test, windows))]
    #[test]
    fn a_moved_game_folder_keeps_its_path_under_the_drive() {
        assert_eq!(
            folder_tail(Path::new(r"E:\Games\Scarlett")),
            Some(PathBuf::from(r"Games\Scarlett"))
        );
        assert_eq!(folder_tail(Path::new(r"E:\")), None);
        assert!(drive_connected(Path::new(r"C:\")));
        assert!(drive_connected(Path::new("relative")));
        assert_eq!(
            drive_connected(Path::new(r"Z:\Games\Scarlett")),
            Path::new(r"Z:\").exists()
        );
    }
}
