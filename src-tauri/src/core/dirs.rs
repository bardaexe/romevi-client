// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's folders: the workspace (install folder), the shader cache and the shared
//! saves folder the player chose, and each project's folders in them. The chosen folders are
//! process-wide, set from the settings ([`apply`], and one setter each for Settings › Storage).

use super::brand;
use super::sync::lock;
use super::text::{project_key, slug};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub(crate) fn repo_dir(repo: &str) -> PathBuf {
    workspace().join("repos").join(slug(repo))
}

pub(crate) fn target_dir(repo: &str) -> PathBuf {
    workspace().join("target").join(slug(repo))
}

/// Where the launcher keeps repos it downloads: `%LOCALAPPDATA%\romevi` unless moved.
pub(crate) fn workspace() -> PathBuf {
    lock(&INSTALL_DIR).clone().unwrap_or_else(default_workspace)
}

/// `%LOCALAPPDATA%\romevi`: where projects go unless the player chose
/// another folder (Settings: Install folder).
pub(crate) fn default_workspace() -> PathBuf {
    brand::local_base().join(brand::FOLDER)
}

/// The install folder the player chose, if any.
static INSTALL_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

pub(crate) fn set_install_dir(dir: &str) {
    let trimmed = dir.trim();
    *lock(&INSTALL_DIR) = (!trimmed.is_empty()).then(|| PathBuf::from(trimmed));
}

/// Points the workspace at `dir`, for tests outside this module that run in a process of their
/// own (api_golden_tests.rs).
#[cfg(test)]
pub(crate) fn set_workspace_for_tests(dir: &Path) {
    set_install_dir(dir.to_str().unwrap());
}

/// The shader cache folder the player chose, if any (Settings: Shader cache folder).
static CACHE_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The shared saves folder the player chose, if any (Settings: Saves folder).
static SAVES_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The save folders of builds found on this PC (found_programs), by project key: the `data`
/// folder beside the program, where the build and its own launcher keep its saves. Kept in step
/// with the list by `use_found_programs`.
static FOUND_DATA: Mutex<std::collections::BTreeMap<String, PathBuf>> =
    Mutex::new(std::collections::BTreeMap::new());

pub(crate) fn set_cache_dir(dir: &str) {
    let trimmed = dir.trim();
    *lock(&CACHE_DIR) = (!trimmed.is_empty()).then(|| PathBuf::from(trimmed));
}

pub(crate) fn set_saves_dir(dir: &str) {
    let trimmed = dir.trim();
    *lock(&SAVES_DIR) = (!trimmed.is_empty()).then(|| PathBuf::from(trimmed));
}

pub(crate) fn cache_root() -> PathBuf {
    lock(&CACHE_DIR)
        .clone()
        .unwrap_or_else(|| workspace().join("cache"))
}

/// The build's shader cache (`VICTORY_CACHE_DIR`).
pub(crate) fn project_cache(repo: &str) -> PathBuf {
    cache_root().join(slug(repo))
}

/// The shared saves folder, when the player chose one.
pub(crate) fn shared_saves() -> Option<PathBuf> {
    lock(&SAVES_DIR).clone()
}

/// The folder a build plays from (`VICTORY_DATA_DIR` / `LARP_DATA_DIR`, its save profiles): the
/// shared saves folder when one is set; for a build found on this PC, the `data` folder beside
/// its program, so Continue plays the save it already has; else `<workspace>\data\<build>`.
pub(crate) fn project_data(repo: &str) -> PathBuf {
    shared_saves()
        .or_else(|| lock(&FOUND_DATA).get(&project_key(repo)).cloned())
        .unwrap_or_else(|| project_state(repo))
}

/// The launcher's own notes on a build (`last-run.txt`): always `<workspace>\data\<build>`,
/// so builds that share a saves folder still keep their own.
pub(crate) fn project_state(repo: &str) -> PathBuf {
    workspace().join("data").join(slug(repo))
}

/// The folders the player chose in Settings › Storage (empty: the default).
pub(crate) struct Folders<'a> {
    pub install: &'a str,
    pub cache: &'a str,
    pub saves: &'a str,
}

/// Uses the chosen folders from now on.
pub(crate) fn apply(folders: &Folders) {
    set_install_dir(folders.install);
    set_cache_dir(folders.cache);
    set_saves_dir(folders.saves);
}

/// The save folders of builds found on this PC, by project key (see [`project_data`]).
pub(crate) fn set_found_data(data: std::collections::BTreeMap<String, PathBuf>) {
    *lock(&FOUND_DATA) = data;
}

/// The settings folder: `%APPDATA%\romevi` on Windows, the system's data folder elsewhere.
pub(crate) fn settings_folder() -> PathBuf {
    brand::roaming_base().join(brand::FOLDER)
}

/// The parts of an install folder that belong to projects.
pub(crate) const PROJECT_PARTS: &[&str] = &[
    "repos",
    "target",
    "cache",
    "data",
    "checkpoints",
    "deleted-saves",
];

/// Whether `dir` holds any installed project.
pub(crate) fn has_projects(dir: &Path) -> bool {
    std::fs::read_dir(dir.join("repos"))
        .map(|mut d| d.next().is_some())
        .unwrap_or(false)
}

/// Moves a folder: a rename on the same drive, else a copy and a delete.
pub(crate) fn move_dir(from: &Path, to: &Path, log: &dyn Fn(String)) -> std::io::Result<()> {
    if !from.exists() {
        return Ok(());
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if !to.exists() && std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_dir(from, to, log)?;
    std::fs::remove_dir_all(from)
}

pub(crate) fn copy_dir(from: &Path, to: &Path, log: &dyn Fn(String)) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target, log)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    log(format!("copied {}", from.display()));
    Ok(())
}
