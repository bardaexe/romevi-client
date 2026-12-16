// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Settings and folders of the launcher's earlier versions: eframe's app.ron, the settings folder
//! under an old name, an install folder under an old name.

use crate::core::brand;
use crate::core::dirs::{copy_dir, has_projects};
use crate::settings::backgrounds::folder;
use crate::settings::Saved;
use std::path::PathBuf;

/// The launcher had other names before (Mandyhub, ROME VI). On the first
/// start, the newest of their settings folders is copied, not moved, so the
/// old launcher keeps working beside this one. Projects are not copied: see
/// `legacy_workspace`.
pub(crate) fn migrate_old_folders() {
    let base = brand::roaming_base();
    let new = base.join(brand::FOLDER);
    if new.exists() {
        return;
    }
    if let Some(old) = brand::LEGACY_FOLDERS
        .iter()
        .map(|name| base.join(name))
        .find(|old| old.is_dir())
    {
        if copy_dir(&old, &new, &|_| {}).is_err() {
            let _ = std::fs::remove_dir_all(&new);
        }
    }
}

/// An install folder of the launcher's earlier names that holds projects:
/// used in place of a new, empty one, so nothing has to be built again.
pub(crate) fn legacy_workspace() -> Option<PathBuf> {
    let base = brand::local_base();
    brand::LEGACY_FOLDERS
        .iter()
        .map(|name| base.join(name))
        .find(|dir| has_projects(dir))
}

/// eframe's store: a RON map whose "app" entry is the settings, as RON text.
pub(crate) fn legacy() -> Option<Saved> {
    for path in [
        folder().join("data").join("app.ron"),
        folder().join("app.ron"),
    ] {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let map: std::collections::HashMap<String, String> = ron::from_str(&text).ok()?;
        return ron::from_str(map.get("app")?).ok();
    }
    None
}
