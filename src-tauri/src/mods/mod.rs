// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Mods (layer 3). This file: the mods folder of VIctory-NVIDIA (PR #1892, release v2026.11.29.01 on).
//!
//! At every start, `victory` loads each `*.dll` in `<home>\mods`, by name, before the title runs;
//! `<home>` is `VICTORY_HOME`, else `%LOCALAPPDATA%\victory` (the same home as the F1 menu's
//! `victory-settings.txt`). The folder is the runtime's, so it is shared by every build of it.
//! Here the player can see what is in it, add a DLL, turn one off (renamed to `<name>.dll.off`,
//! which the runtime does not load), turn it on again, or remove it. Mods load with
//! `LoadLibrary`, so the folder is a Windows one; elsewhere there is none.
//!
//! A mod is native code run inside the game with the player's rights. The launcher only moves
//! files here: it never runs a mod itself, and what it downloads for a server ([`crate::online::server_mods`])
//! never goes into this folder.
//!
//! - [`reshade`]: ReShade, offered on a larp build's Graphics tab.
//! - [`reshade_depth`]: ReShade without the depth buffer beside the anti-cheat.
//! - [`vicemods_bridge`]: the launcher's side of the contract with Vice Mods VI.
//! - [`vicemods_status`]: Vice Mods VI's status file.
//! - [`vice_mods`]: Vice Mods VI, the mod manager the Mods tab offers.
//! - [`addons`]: add-ons: optional features for a VIctory project.

pub(crate) mod addons;
pub(crate) mod reshade;
pub(crate) mod reshade_depth;
mod reshade_signature;
pub(crate) mod vice_mods;
pub(crate) mod vicemods_bridge;
pub(crate) mod vicemods_status;

use std::path::{Path, PathBuf};

/// The suffix a turned-off mod gets after `.dll`.
const OFF: &str = ".off";
/// What a mod DLL's file name ends with.
const DLL: &str = ".dll";
/// What a turned-off mod DLL's file name ends with.
const DLL_OFF: &str = ".dll.off";

/// One mod in the folder.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub(crate) struct Mod {
    /// The DLL's name as the runtime loads it (`example.dll`), also when it is off.
    pub file: String,
    /// Its name in the folder now (`example.dll`, or `example.dll.off` when off). The actions
    /// take it, so a mod that is there both on and off is two rows, each acting on its own file.
    pub entry: String,
    pub on: bool,
    pub bytes: u64,
}

/// The runtime's home: `VICTORY_HOME`, else `%LOCALAPPDATA%\victory`. None off Windows, in
/// tests (they never touch the player's own), and with neither variable.
pub(crate) fn victory_home() -> Option<PathBuf> {
    if cfg!(test) || !cfg!(windows) {
        return None;
    }
    std::env::var_os("VICTORY_HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("victory")))
}

/// The mods folder (it may not exist yet).
pub(crate) fn folder() -> Option<PathBuf> {
    victory_home().map(|home| home.join("mods"))
}

/// The DLL name of a folder entry, and whether it is on: `x.dll` on, `x.dll.off` off.
fn parse_name(name: &str) -> Option<(String, bool)> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(DLL) && name.len() > DLL.len() {
        return Some((name.to_owned(), true));
    }
    if lower.ends_with(DLL_OFF) && name.len() > DLL_OFF.len() {
        return Some((name[..name.len() - OFF.len()].to_owned(), false));
    }
    None
}

/// Every mod in `dir`, by name (the order the runtime loads them in), the one on first when a
/// name is there twice. A folder that does not exist has none.
pub(crate) fn list(dir: &Path) -> Vec<Mod> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut mods: Vec<Mod> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let (file, on) = parse_name(&name)?;
            let bytes = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
            Some(Mod {
                file,
                entry: name,
                on,
                bytes,
            })
        })
        .collect();
    mods.sort_by(|left, right| left.file.cmp(&right.file).then(right.on.cmp(&left.on)));
    mods
}

/// A plain file name of a DLL: no folder, no `..`, ends in `.dll`.
fn checked_name(file: &str) -> Result<&str, String> {
    let plain = !file.is_empty()
        && !file.contains(['/', '\\', ':'])
        && file != "."
        && file != ".."
        && Path::new(file).file_name().is_some_and(|name| name == file);
    if !plain || !file.to_ascii_lowercase().ends_with(DLL) || file.len() <= DLL.len() {
        return Err(msg!("{file} is not the name of a mod DLL."));
    }
    Ok(file)
}

/// Whether a mod named `file` is in `dir`, on or off.
fn present(dir: &Path, file: &str) -> bool {
    dir.join(file).is_file() || dir.join(format!("{file}{OFF}")).is_file()
}

/// A folder entry the window names (`x.dll` or `x.dll.off`): its DLL name, whether it is on,
/// and its path. Err for a name with a folder in it, another kind of file, or one not there.
fn checked_entry(dir: &Path, entry: &str) -> Result<(String, bool, PathBuf), String> {
    let parsed = parse_name(entry).filter(|(file, _)| checked_name(file).is_ok());
    let Some((file, on)) = parsed else {
        return Err(msg!("{file} is not the name of a mod DLL.", file = entry));
    };
    let path = dir.join(entry);
    if !path.is_file() {
        return Err(msg!("The mod {file} is not in the mods folder."));
    }
    Ok((file, on, path))
}

/// Turns the mod at folder entry `entry` on or off. Nothing changes when it already is.
pub(crate) fn set_on(dir: &Path, entry: &str, on: bool) -> Result<(), String> {
    let (file, is_on, path) = checked_entry(dir, entry)?;
    if is_on == on {
        return Ok(());
    }
    let to = if on {
        dir.join(&file)
    } else {
        dir.join(format!("{file}{OFF}"))
    };
    if to.exists() {
        return Err(msg!(
            "{file} is in the mods folder twice (on and off): remove one."
        ));
    }
    std::fs::rename(&path, &to).map_err(|e| msg!("Could not rename {file}: {e}"))
}

/// Copies the DLL at `source` into `dir`, on. Refuses another file kind, and a name already
/// there (on or off), so a mod is never overwritten. Returns the name it has there.
pub(crate) fn add(dir: &Path, source: &Path) -> Result<String, String> {
    let file = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    checked_name(&file)?;
    if !source.is_file() {
        return Err(msg!("{file} is not a file."));
    }
    if present(dir, &file) {
        return Err(msg!("A mod named {file} is already in the mods folder."));
    }
    std::fs::create_dir_all(dir).map_err(|e| msg!("Could not make the mods folder: {e}"))?;
    std::fs::copy(source, dir.join(&file)).map_err(|e| msg!("Could not copy {file}: {e}"))?;
    Ok(file)
}

/// Deletes the folder entry `entry` (a mod, on or off) from `dir`.
pub(crate) fn remove(dir: &Path, entry: &str) -> Result<(), String> {
    let (file, _, path) = checked_entry(dir, entry)?;
    std::fs::remove_file(&path).map_err(|e| msg!("Could not remove {file}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("romevi-mods-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn one(file: &str, entry: &str, on: bool, bytes: u64) -> Mod {
        Mod {
            file: file.into(),
            entry: entry.into(),
            on,
            bytes,
        }
    }

    #[test]
    fn lists_on_and_off_mods_by_name_and_nothing_else() {
        let dir = temp("list");
        std::fs::write(dir.join("b.dll"), b"bb").unwrap();
        std::fs::write(dir.join("A.DLL.off"), b"a").unwrap();
        std::fs::write(dir.join("notes.txt"), b"").unwrap();
        std::fs::write(dir.join(".dll"), b"").unwrap();
        std::fs::create_dir(dir.join("folder.dll")).unwrap();
        assert_eq!(
            list(&dir),
            vec![
                one("A.DLL", "A.DLL.off", false, 1),
                one("b.dll", "b.dll", true, 2)
            ]
        );
        assert!(list(&dir.join("missing")).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn turning_off_renames_so_the_runtime_skips_it_and_on_brings_it_back() {
        let dir = temp("toggle");
        std::fs::write(dir.join("x.dll"), b"x").unwrap();
        set_on(&dir, "x.dll", false).unwrap();
        assert!(!dir.join("x.dll").exists() && dir.join("x.dll.off").is_file());
        // The runtime loads files whose extension is dll: this one's is "off".
        assert_eq!(Path::new("x.dll.off").extension().unwrap(), "off");
        set_on(&dir, "x.dll.off", false).unwrap();
        set_on(&dir, "x.dll.off", true).unwrap();
        assert!(dir.join("x.dll").is_file() && !dir.join("x.dll.off").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_mod_there_on_and_off_is_two_rows_each_acting_on_its_own_file() {
        let dir = temp("twice");
        std::fs::write(dir.join("x.dll"), b"new").unwrap();
        std::fs::write(dir.join("x.dll.off"), b"old").unwrap();
        let rows = list(&dir);
        assert_eq!(
            rows,
            vec![
                one("x.dll", "x.dll", true, 3),
                one("x.dll", "x.dll.off", false, 3)
            ]
        );
        // Neither copy overwrites the other.
        assert!(set_on(&dir, "x.dll.off", true).is_err());
        assert!(set_on(&dir, "x.dll", false).is_err());
        // Removing the off row removes the off copy, never the one that loads.
        remove(&dir, "x.dll.off").unwrap();
        assert_eq!(std::fs::read(dir.join("x.dll")).unwrap(), b"new");
        assert!(!dir.join("x.dll.off").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn adds_a_dll_without_overwriting_and_removes_it() {
        let dir = temp("add");
        let from = temp("add-source");
        std::fs::write(from.join("m.dll"), b"mod").unwrap();
        std::fs::write(from.join("m.exe"), b"no").unwrap();
        let mods = dir.join("mods");
        assert_eq!(add(&mods, &from.join("m.dll")).unwrap(), "m.dll");
        assert_eq!(std::fs::read(mods.join("m.dll")).unwrap(), b"mod");
        assert!(add(&mods, &from.join("m.dll")).is_err(), "already there");
        set_on(&mods, "m.dll", false).unwrap();
        assert!(
            add(&mods, &from.join("m.dll")).is_err(),
            "already there, off"
        );
        assert!(add(&mods, &from.join("m.exe")).is_err(), "not a DLL");
        remove(&mods, "m.dll.off").unwrap();
        assert!(list(&mods).is_empty());
        assert!(remove(&mods, "m.dll").is_err());
        std::fs::remove_dir_all(dir).unwrap();
        std::fs::remove_dir_all(from).unwrap();
    }

    #[test]
    fn names_with_folders_are_refused() {
        let dir = temp("names");
        std::fs::create_dir(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub").join("x.dll"), b"x").unwrap();
        for bad in [
            "../x.dll",
            "sub/x.dll",
            "sub\\x.dll",
            "C:x.dll",
            "x.exe",
            ".dll",
            ".dll.off",
            "",
        ] {
            assert!(set_on(&dir, bad, false).is_err(), "{bad}");
            assert!(remove(&dir, bad).is_err(), "{bad}");
        }
        assert!(dir.join("sub").join("x.dll").is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tests_never_see_the_players_own_folder() {
        assert!(folder().is_none());
    }
}
