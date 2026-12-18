// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's choices a game reads while it plays, on its pipe (join.rs): gameplay telemetry
//! (Settings › Privacy). Set from the saved settings at start and at each change.

use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the player allows gameplay telemetry (Settings › Privacy; on by default).
static GAMEPLAY_TELEMETRY: AtomicBool = AtomicBool::new(true);

/// The player's choice, from the saved settings at start and from Settings › Privacy: games
/// started later get it in their environment, and a game playing now on its pipe.
pub(crate) fn set_gameplay_telemetry(on: bool) {
    GAMEPLAY_TELEMETRY.store(on, Ordering::Release);
}

pub(super) fn gameplay_telemetry() -> bool {
    GAMEPLAY_TELEMETRY.load(Ordering::Acquire)
}
