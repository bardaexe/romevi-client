// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's choices a game reads while it plays, on its pipe (join.rs): gameplay telemetry
//! (Settings › Privacy; none in Developer mode) and the voice settings (Settings › Voice). Set from the saved settings
//! at start and at each change.

use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Whether the player allows gameplay telemetry (Settings › Privacy; on by default).
static GAMEPLAY_TELEMETRY: AtomicBool = AtomicBool::new(true);

/// The player's choice, from the saved settings at start and from Settings › Privacy: games
/// started later get it in their environment, and a game playing now on its pipe.
pub(crate) fn set_gameplay_telemetry(on: bool) {
    GAMEPLAY_TELEMETRY.store(on, Ordering::Release);
}

/// Whether Developer mode is chosen in the saved settings; it counts only while the account has
/// the developer role ([`gameplay_telemetry`]).
static DEVELOPER_MODE: AtomicBool = AtomicBool::new(false);

/// Developer mode as chosen, from the saved settings at start and at each change: while it is on
/// games send no gameplay telemetry, and a game playing now hears it on its pipe.
pub(crate) fn set_developer_mode(chosen: bool) {
    DEVELOPER_MODE.store(chosen, Ordering::Release);
}

/// Whether games may record gameplay telemetry now: the player's choice, and never in Developer
/// mode. The role is read each time, so signing out or losing it ends that at once.
pub(super) fn gameplay_telemetry() -> bool {
    telemetry_allowed(
        GAMEPLAY_TELEMETRY.load(Ordering::Acquire),
        DEVELOPER_MODE.load(Ordering::Acquire),
        super::channels::developer_role(),
    )
}

/// The player's `choice`, unless Developer mode is on: `chosen`, and the account has the `role`.
fn telemetry_allowed(choice: bool, chosen: bool, role: bool) -> bool {
    choice && !(chosen && role)
}

/// The player's voice settings as the game reads them (`voice-settings`), and whether voice is
/// on; none until the launcher's settings are read.
static VOICE: Mutex<Option<(Value, bool)>> = Mutex::new(None);

/// The player's voice settings, from the saved settings at start and from Settings › Voice:
/// `answer` is what the game gets on its pipe, read at each of its requests (every second), so
/// a game playing now follows a change at once; `enabled` goes into a new game's environment.
pub(crate) fn set_voice(answer: Value, enabled: bool) {
    if let Ok(mut voice) = VOICE.lock() {
        *voice = Some((answer, enabled));
    }
}

/// What the game gets for `voice-settings`; refused before the settings are read.
pub(super) fn voice_settings() -> Result<Value, String> {
    VOICE
        .lock()
        .ok()
        .and_then(|voice| voice.as_ref().map(|(answer, _)| answer.clone()))
        .ok_or_else(|| msg_str!("The voice settings are not ready yet.").to_owned())
}

/// Whether voice is on for a game starting now (on until the settings are read).
pub(super) fn voice_enabled() -> bool {
    VOICE
        .lock()
        .ok()
        .and_then(|voice| voice.as_ref().map(|(_, enabled)| *enabled))
        .unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn developer_mode_sends_no_telemetry_whatever_the_privacy_switch_says() {
        assert!(!telemetry_allowed(true, true, true));
        assert!(!telemetry_allowed(false, true, true));
        // Without it, the player's choice.
        assert!(telemetry_allowed(true, false, true));
        assert!(!telemetry_allowed(false, false, true));
    }

    #[test]
    fn developer_mode_without_the_role_is_not_on() {
        assert!(telemetry_allowed(true, true, false));
        assert!(!telemetry_allowed(false, true, false));
    }
}
