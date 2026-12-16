// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Freeing disk space: other caches, never the game folder or a mod's, nor what is running.

use crate::app::job::Job;
use crate::build::uninstall::clear_read_only;
use crate::core::dirs::cache_root;
use crate::core::dirs::workspace;
use crate::core::text::slug;
use crate::fix::diagnose::MIN_FREE_BYTES;
use crate::projects::Project;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;

/// Bytes in a gigabyte (GiB), for the free space the player reads.
const BYTES_PER_GB: f64 = 1024.0 * 1024.0 * 1024.0;

pub(crate) fn free_bytes(dir: &Path) -> Option<u64> {
    crate::platform::free_bytes(dir)
}

/// What freeing space removed and what it left: (removed, skipped with the reason).
pub(crate) type Freed = (Vec<String>, Vec<(String, String)>);

/// Folders other apps keep beside the game, never removed as "caches": Vice Mods VI's
/// `vicemods` (with its journal), mod folders, script and plugin folders.
pub(crate) const NEVER_FREED: &[&str] =
    &["vicemods", "mods", "scripts", "plugins", "update", "data"];

/// Removes the other projects' cache folders under `root`, best effort: a folder whose
/// game runs (`running`) is left alone, and one that cannot be removed (in use, access
/// denied) is skipped and the next one tried. Nothing here stops a program. When the
/// cache folder is the game folder or holds it (a setting pointed there), nothing is
/// removed: its folders are the game's and other apps' (Vice Mods VI's `vicemods`, `mods`).
pub(crate) fn free_other_caches(
    root: &Path,
    game: Option<&Path>,
    keep: &str,
    running: &dyn Fn(&str) -> bool,
    remove: &dyn Fn(&Path) -> std::io::Result<()>,
    log: &dyn Fn(String),
) -> Freed {
    let (mut removed, mut skipped) = (Vec::new(), Vec::new());
    let canonical = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if let Some(game) = game.filter(|dir| !dir.as_os_str().is_empty()) {
        if canonical(game).starts_with(canonical(root)) {
            log(format!(
                "Left the shader cache folder {} alone: it is or holds the game folder.",
                root.display()
            ));
            return (removed, skipped);
        }
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return (removed, skipped);
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| !name.eq_ignore_ascii_case(keep) && name != "agility")
        .filter(|name| {
            !NEVER_FREED
                .iter()
                .any(|folder| name.eq_ignore_ascii_case(folder))
        })
        .collect();
    names.sort();
    for name in names {
        if running(&name) {
            log(format!("Kept the cache of {name}: its game is running."));
            skipped.push((name, "its game is running".to_string()));
            continue;
        }
        let dir = root.join(&name);
        clear_read_only(&dir);
        match remove(&dir) {
            Ok(()) => removed.push(name),
            Err(_) if !dir.exists() => removed.push(name),
            Err(error) => {
                log(format!("Skipped the cache of {name}: {error}"));
                skipped.push((name, error.to_string()));
            }
        }
    }
    (removed, skipped)
}

/// Whether a program runs from `name`'s install or build folder.
pub(crate) fn game_running_from(name: &str) -> bool {
    let workspace_dir = workspace();
    [
        workspace_dir.join("repos").join(name),
        workspace_dir.join("target").join(name),
    ]
    .iter()
    .any(|dir| dir.is_dir() && crate::platform::programs_running_under(dir))
}

pub(crate) fn fix_disk(
    project: &Project,
    job: &Arc<Mutex<Job>>,
    game: &Path,
) -> Result<String, String> {
    let workspace_dir = workspace();
    let (removed, skipped) = free_other_caches(
        &cache_root(),
        Some(game),
        &slug(&project.repo),
        &game_running_from,
        &|dir| std::fs::remove_dir_all(dir),
        &|line| job.lock().unwrap().state.log.push(line),
    );
    disk_fix_outcome(removed.len(), skipped.len(), free_bytes(&workspace_dir))
}

/// What Fix and verify says after freeing space: `removed` caches went,
/// `skipped` were in use, and the install drive has `after` bytes free. It is
/// joined after the problem's title ("The install drive is nearly full."), so
/// each answer is a sentence of its own (#423).
pub(crate) fn disk_fix_outcome(
    removed: usize,
    skipped: usize,
    after: Option<u64>,
) -> Result<String, String> {
    let kept = if skipped == 0 {
        String::new()
    } else {
        format!(" {skipped} in use were left alone.")
    };
    let did = if removed == 0 {
        "There was no other project's shader cache to remove".to_string()
    } else {
        format!("Removed {removed} old shader cache(s)")
    };
    let Some(after) = after else {
        return Ok(format!("{did}.{kept}"));
    };
    let free_gb = after as f64 / BYTES_PER_GB;
    if after < MIN_FREE_BYTES {
        return Err(format!(
            "{did}, and the install drive still has only {free_gb:.1} GB free.{kept} The launcher needs 6 GB there: free space on it, then run Fix and verify again."
        ));
    }
    Ok(format!(
        "{did}; the install drive now has {free_gb:.1} GB free.{kept}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_disk_fix_answer_reads_as_its_own_sentence() {
        /// One GiB, in bytes.
        const GB: u64 = 1024 * 1024 * 1024;
        let error = disk_fix_outcome(0, 0, Some(3 * GB)).unwrap_err();
        assert!(
            error.starts_with("There was no other project's shader cache to remove, and"),
            "{error}"
        );
        assert!(error.contains("only 3.0 GB free."), "{error}");
        let error = disk_fix_outcome(2, 1, Some(GB)).unwrap_err();
        assert!(
            error.starts_with("Removed 2 old shader cache(s), and"),
            "{error}"
        );
        assert!(error.contains(" 1 in use were left alone."), "{error}");
        let done = disk_fix_outcome(3, 0, Some(20 * GB)).unwrap();
        assert_eq!(
            done,
            "Removed 3 old shader cache(s); the install drive now has 20.0 GB free."
        );
        assert_eq!(
            disk_fix_outcome(1, 0, None).unwrap(),
            "Removed 1 old shader cache(s)."
        );
    }

    #[test]
    fn freeing_space_skips_busy_and_running_caches_and_keeps_going() {
        let root = std::env::temp_dir().join(format!("romevi-free-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for name in ["mine", "agility", "busy", "playing", "old"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
            std::fs::write(root.join(name).join("shaders.bin"), b"x").unwrap();
        }
        let lines = Mutex::new(Vec::new());
        let (removed, skipped) = free_other_caches(
            &root,
            None,
            "MINE",
            &|name| name == "playing",
            &|dir| {
                if dir.ends_with("busy") {
                    Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "Access is denied. (os error 5)",
                    ))
                } else {
                    std::fs::remove_dir_all(dir)
                }
            },
            &|line| lines.lock().unwrap().push(line),
        );
        assert_eq!(removed, ["old"]);
        assert_eq!(
            skipped
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            ["busy", "playing"]
        );
        for name in ["mine", "agility", "busy", "playing"] {
            assert!(root.join(name).is_dir(), "{name} must stay");
        }
        assert!(!root.join("old").exists());
        assert_eq!(lines.lock().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn freeing_space_never_touches_the_game_folder_or_mod_folders() {
        let root = std::env::temp_dir().join(format!("romevi-free-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for name in ["vicemods", "mods", "scripts", "old"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
            std::fs::write(root.join(name).join("journal.json"), b"x").unwrap();
        }
        std::fs::write(root.join("menyoo.asi"), b"x").unwrap();
        let remove = |dir: &Path| std::fs::remove_dir_all(dir);
        let log = |_line: String| {};
        // The cache folder set to the game folder, or a folder above it: nothing goes.
        for game in [root.clone(), root.join("old")] {
            let (removed, _) =
                free_other_caches(&root, Some(&game), "x", &|_| false, &remove, &log);
            assert!(removed.is_empty());
        }
        for name in ["vicemods", "mods", "scripts", "old"] {
            assert!(
                root.join(name).join("journal.json").is_file(),
                "{name} must stay"
            );
        }
        // A cache folder beside the game: only build caches go, never mod folders or files.
        let elsewhere = std::env::temp_dir().join("romevi-free-game-elsewhere");
        let (removed, _) =
            free_other_caches(&root, Some(&elsewhere), "x", &|_| false, &remove, &log);
        assert_eq!(removed, ["old"]);
        assert!(root.join("vicemods").is_dir() && root.join("mods").is_dir());
        assert!(root.join("scripts").is_dir() && root.join("menyoo.asi").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }
}
