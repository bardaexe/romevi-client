// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The overlay in the game, from the launcher's side: its program, started for
//! the running game and answered here.
//!
//! The program is the game package's `romevi-nui.exe`, started with `--social-start`; it locks
//! itself in (romevi-server `crates/romevi-nui/src/launch/social.rs`) and shows one page, the
//! launcher's own overlay (`src/social/`), whose files are in this program. Its two pipes end here
//! ([`words`]): the page's files, its calls ([`calls`], held to the table in
//! [`crate::api::social`]), and "something changed". The game gets the names of the picture and of
//! the input pipe, and nothing of what the overlay shows ([`crate::online::overlay`]).

mod calls;
mod program;
mod words;

use std::sync::{Arc, OnceLock};

use program::Club;

/// The overlay's program, once the window is set up.
static CLUB: OnceLock<Arc<Club>> = OnceLock::new();

/// At start: the games started from now on can have the overlay.
pub(super) fn init(handle: tauri::AppHandle) {
    let club = Arc::new(Club::new(handle));
    crate::online::overlay::set_program(Arc::clone(&club));
    let _ = CLUB.set(club);
}

/// The launcher's state changed: the overlay asks for what it shows again.
pub(super) fn changed() {
    if let Some(club) = CLUB.get() {
        club.changed();
    }
}
