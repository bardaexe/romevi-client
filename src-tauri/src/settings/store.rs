// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's settings on disk: `%APPDATA%\romevi\settings.json`.
//! The first time, the settings of the launcher's earlier versions are read
//! instead (eframe kept them in `data\app.ron`; `migrate_old_folders`
//! copied Mandyhub's folder over).

use crate::settings::legacy::legacy;
use crate::settings::Saved;
use std::path::PathBuf;

pub(crate) fn folder() -> PathBuf {
    crate::core::dirs::settings_folder()
}

pub(crate) fn file() -> PathBuf {
    folder().join("settings.json")
}

pub fn load() -> Saved {
    let mut saved = std::fs::read_to_string(file())
        .ok()
        .and_then(|text| serde_json::from_str::<Saved>(&text).ok())
        .or_else(legacy)
        .unwrap_or_default();
    saved.retire_old_channels();
    saved
}

/// Writes the settings when they changed since the last write (a new file, then a rename).
pub fn save(saved: &Saved, last: &mut String) {
    let Ok(json) = serde_json::to_string_pretty(saved) else {
        return;
    };
    if json == *last {
        return;
    }
    let _ = std::fs::create_dir_all(folder());
    let temporary = file().with_extension("json.tmp");
    if std::fs::write(&temporary, &json)
        .and_then(|_| crate::platform::rename_when_free(&temporary, &file()))
        .is_ok()
    {
        *last = json;
    }
}
