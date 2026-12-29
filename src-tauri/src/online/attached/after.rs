// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The end of a game another launcher started, and what waits for it: ROME VI's first DLL in its mods
//! folders, which the game holds, and this launcher's own restart.

use std::path::{Path, PathBuf};

use super::{now, Attached};
#[cfg(feature = "updater")]
pub(super) use crate::online::mod_feed::{update, Update};

/// A packed version ([`crate::online::mod_packed`]) looks for no other.
#[cfg(not(feature = "updater"))]
pub(super) type Update = ();

#[cfg(not(feature = "updater"))]
pub(super) fn update() -> Option<Update> {
    None
}

/// Newer versions than the one in `folder`, which a game runs, are looked for; not in a package.
pub(super) fn follow(folder: &Path) {
    #[cfg(feature = "updater")]
    crate::online::mod_feed::follow(folder, super::changed, playing);
}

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
    #[cfg(feature = "updater")]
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
