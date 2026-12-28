// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The end of a game another launcher started, and what waits for it: ROME VI's first DLL in its mods
//! folders, which the game holds, and this launcher's own restart.

use std::path::PathBuf;

use super::{now, Attached};

/// Whether such a game runs, or is being started again.
pub(crate) fn playing() -> bool {
    let now = now();
    now.game.is_some() || now.restarting
}

pub(super) fn folders_of(game: Option<&Attached>) -> Vec<PathBuf> {
    game.map(|game| game.game.mods_folders.clone())
        .unwrap_or_default()
}

/// The first DLL in the mods folders of the last game is brought to the newest version's, unless a
/// game runs, which holds it.
pub(in crate::online) fn renew_first_dll() {
    let folders = {
        let now = now();
        if now.game.is_some() || now.restarting {
            return;
        }
        now.mods_folders.clone()
    };
    crate::online::mod_feed::renew_first_dll(folders);
}

/// Closes the game as its window's close button does; false without one.
pub(crate) fn close() -> bool {
    let pid = now().game.as_ref().map(|game| game.pid);
    if let Some(pid) = pid {
        crate::platform::close_program(pid);
    }
    pid.is_some()
}
