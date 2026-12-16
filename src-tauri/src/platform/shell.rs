// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The desktop: opening links and folders, the registry, local time, the home folder.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Opens an `https` link in the player's browser.
pub(crate) fn open_url(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        super::windows::open_url(url).map_err(|error| msg!("Could not open the link: {error}"))
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::open_url(url)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|error| msg!("Could not open the link: {error}"))
    }
}

/// A string value from the Windows registry, under the current user's hive or, with `machine`,
/// the machine's: `value` None reads the key's default value. None when the key or value is
/// missing or is not a string, and always on other systems (they have no registry).
pub(crate) fn registry_string(machine: bool, key: &str, value: Option<&str>) -> Option<String> {
    #[cfg(windows)]
    {
        super::windows::registry_string(machine, key, value)
    }
    #[cfg(not(windows))]
    {
        let _ = (machine, key, value);
        None
    }
}

/// Opens a folder in the system's file manager.
pub(crate) fn open_folder(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("explorer")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| msg!("Could not open {path}: {error}", path = path.display()))
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::open_folder(path)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| msg!("Could not open {path}: {error}", path = path.display()))
    }
}

/// Shows a file or folder selected in the file manager (Finder: "Reveal").
pub(crate) fn reveal(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        super::macos::reveal(path)
    }
    #[cfg(windows)]
    {
        // Explorer selects with `/select,`; a folder itself is opened.
        if path.is_dir() {
            open_folder(path)
        } else {
            Command::new("explorer")
                .arg(format!("/select,{}", path.display()))
                .spawn()
                .map(|_| ())
                .map_err(|error| msg!("Could not show {path}: {error}", path = path.display()))
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // File managers have no common "select" option: open the folder holding it.
        match path.parent().filter(|_| !path.is_dir()) {
            Some(parent) => open_folder(parent),
            None => open_folder(path),
        }
    }
}

/// A time as the player's clock shows it. `None` where it cannot be read.
pub(crate) fn local_time(seconds: u64) -> Option<String> {
    #[cfg(windows)]
    {
        crate::projects::build_activity::local_time(seconds)
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::local_time(seconds)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = seconds;
        None
    }
}

/// The player's home folder: `%USERPROFILE%` on Windows, `$HOME` elsewhere.
pub(crate) fn home_folder() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var)
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .filter(|home| home.is_dir())
}
