// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! ReShade's access to the game's depth buffer: off beside the anti-cheat, the player's own choice
//! otherwise.
//!
//! The part of ReShade that reads depth is built into it and is called "Generic Depth". It stays
//! off when `DisabledAddons` in the section `[ADDON]` of ReShade.ini names it. ReShade compares the
//! section, the key and the name to the letter, spaces included, and reads them once, when the game
//! starts (crosire/reshade v6.0.0 to v6.9.1, `source/addon_manager.cpp` `load_addons` and
//! `source/ini_file.cpp`).

use crate::mods::reshade::{ini_get, ini_set, place, read_record, INI};
use std::fs;
use std::path::Path;

const SECTION: &str = "ADDON";
const KEY: &str = "DisabledAddons";
const DEPTH: &str = "Generic Depth";
/// In the launcher's ReShade folder for the build: it was the launcher that switched depth off, so
/// it switches it on again.
const MARK: &str = "depth-off";

/// Whether ReShade.ini's text switches depth off.
fn is_off(ini: &str) -> bool {
    ini_get(ini, SECTION, KEY).is_some_and(|names| names.split(',').any(|name| name == DEPTH))
}

/// The text with depth switched off. The other names stay as they are.
fn off(ini: &str) -> String {
    let names = ini_get(ini, SECTION, KEY).filter(|names| !names.is_empty());
    let names = names.map_or(DEPTH.to_owned(), |names| format!("{names},{DEPTH}"));
    ini_set(ini, SECTION, KEY, &names)
}

/// The text without what [`off`] added.
fn on(ini: &str) -> String {
    let names = ini_get(ini, SECTION, KEY).unwrap_or_default();
    let left: Vec<&str> = names.split(',').filter(|name| *name != DEPTH).collect();
    ini_set(ini, SECTION, KEY, &left.join(","))
}

/// Before a start: switches depth off for the launcher's ReShade in `dir` when the game runs
/// `beside_anti_cheat`, else gives back what the launcher switched off. A choice the player made in
/// ReShade itself stays. Returns a line for the start's log when something is to be said.
pub(crate) fn before_start(dir: &Path, store: &Path, beside_anti_cheat: bool) -> Option<String> {
    let record = read_record(store)?;
    let mark = store.join(MARK);
    let ini = fs::read_to_string(dir.join(INI)).unwrap_or_default();
    let changed = match (beside_anti_cheat, is_off(&ini)) {
        (true, false) if record.on => {
            let marked = fs::write(&mark, "").map_err(|error| error.to_string());
            marked.and_then(|()| place(dir, store, INI, off(&ini).as_bytes()))
        }
        (false, true) if mark.exists() => place(dir, store, INI, on(&ini).as_bytes())
            .and_then(|()| fs::remove_file(&mark).map_err(|error| error.to_string())),
        _ => Ok(()),
    };
    match changed {
        Err(error) => Some(format!(
            "ReShade's depth access could not be changed: {error}"
        )),
        Ok(()) if beside_anti_cheat && record.on => Some(
            "ReShade runs without depth access beside the anti-cheat: effects that need depth do nothing."
                .into(),
        ),
        Ok(()) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What ReShade makes of the text, by its own rules: to the letter, split at each comma.
    fn reshade_reads_off(ini: &str) -> bool {
        let mut section = "";
        ini.lines().map(str::trim).any(|line| {
            if let Some(name) = line.strip_prefix('[') {
                section = name.trim_end_matches(']');
            }
            section == "ADDON"
                && line
                    .strip_prefix("DisabledAddons=")
                    .is_some_and(|names| names.split(',').any(|name| name == "Generic Depth"))
        })
    }

    #[test]
    fn depth_goes_off_and_comes_back_and_nothing_else_changes() {
        for ini in [
            "",
            "[GENERAL]\r\nPerformanceMode=0\r\n",
            "[ADDON]\r\nDisabledAddons=\r\nOverlayCollapsed=\r\n",
            "[ADDON]\r\nDisabledAddons=Effect Runtime Sync\r\n",
            "[ADDON]\r\nDisabledAddons=A,,B,Other@other.addon64\r\n",
        ] {
            assert!(!is_off(ini) && !reshade_reads_off(ini));
            let without = off(ini);
            assert!(is_off(&without) && reshade_reads_off(&without), "{without}");
            let back = on(&without);
            assert!(!reshade_reads_off(&back));
            let names = |ini: &str| ini_get(ini, SECTION, KEY).unwrap_or_default();
            assert_eq!(names(&back), names(ini));
            assert_eq!(
                ini_get(&back, "GENERAL", "PerformanceMode"),
                ini_get(ini, "GENERAL", "PerformanceMode")
            );
        }
    }

    #[test]
    fn only_the_exact_name_counts() {
        for ini in [
            "[ADDON]\nDisabledAddons=generic depth\n",
            "[ADDON]\nDisabledAddons=Effect Runtime Sync, Generic Depth\n",
            "[ADDON]\nDisabledAddons=Generic Depth@ReShade64.dll\n",
        ] {
            assert!(!is_off(ini), "{ini}");
        }
    }

    /// A program folder with the launcher's ReShade, on or off, and the launcher's own folder.
    fn installed(
        name: &str,
        reshade_on: bool,
        ini: &str,
    ) -> (std::path::PathBuf, [std::path::PathBuf; 2]) {
        let root = std::env::temp_dir().join(format!("romevi-depth-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (dir, store) = (root.join("bin"), root.join("reshade"));
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(&store).unwrap();
        fs::write(dir.join(INI), ini).unwrap();
        let record = serde_json::json!({ "version": "6.9.1", "dll_sha256": "", "on": reshade_on });
        fs::write(store.join("record.json"), record.to_string()).unwrap();
        (root, [dir, store])
    }

    #[test]
    fn a_start_beside_the_anti_cheat_switches_it_off_and_the_next_one_back() {
        let (root, [dir, store]) = installed("switch", true, "[GENERAL]\r\nX=1\r\n");
        let read = || fs::read_to_string(dir.join(INI)).unwrap();
        for _ in 0..2 {
            let said = before_start(&dir, &store, true).unwrap();
            assert!(said.contains("without depth access"), "{said}");
            assert!(reshade_reads_off(&read()));
        }
        assert_eq!(before_start(&dir, &store, false), None);
        assert!(!reshade_reads_off(&read()) && !store.join(MARK).exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_players_own_choice_and_a_reshade_that_is_off_or_not_the_launchers_stay() {
        let chosen = "[ADDON]\r\nDisabledAddons=Generic Depth\r\n";
        let (root, [dir, store]) = installed("chosen", true, chosen);
        before_start(&dir, &store, true);
        before_start(&dir, &store, false);
        assert_eq!(fs::read_to_string(dir.join(INI)).unwrap(), chosen);
        fs::remove_file(store.join("record.json")).unwrap();
        fs::write(dir.join(INI), "").unwrap();
        assert_eq!(before_start(&dir, &store, true), None);
        assert_eq!(fs::read_to_string(dir.join(INI)).unwrap(), "");
        fs::remove_dir_all(root).unwrap();

        let (root, [dir, store]) = installed("off", false, "");
        assert_eq!(before_start(&dir, &store, true), None);
        assert_eq!(fs::read_to_string(dir.join(INI)).unwrap(), "");
        fs::remove_dir_all(root).unwrap();
    }
}
