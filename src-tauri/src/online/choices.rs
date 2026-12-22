// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a game reads from the launcher while it plays, on its pipe (join.rs): whether gameplay
//! telemetry is recorded (once its notice is accepted; not in Developer mode) and the voice settings (Settings › Voice). Set from the saved settings
//! at start and at each change.

use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Whether the player accepted the current notice on what ROME VI records on servers. No server
/// is joined before; until it is known here, the answer is no.
static NOTICE_ACCEPTED: AtomicBool = AtomicBool::new(false);

/// Whether the current notice is accepted, from the saved settings at start and when the player
/// accepts it.
pub(crate) fn set_telemetry_notice(accepted: bool) {
    NOTICE_ACCEPTED.store(accepted, Ordering::Release);
}

/// Whether Developer mode is chosen in the saved settings; it counts only while the account has
/// the developer role ([`gameplay_telemetry`]).
static DEVELOPER_MODE: AtomicBool = AtomicBool::new(false);

/// Developer mode as chosen, from the saved settings at start and at each change: while it is on
/// games send no gameplay telemetry, and a game playing now hears it on its pipe.
pub(crate) fn set_developer_mode(chosen: bool) {
    DEVELOPER_MODE.store(chosen, Ordering::Release);
}

/// Whether games record gameplay telemetry now: part of playing on servers, once its notice is
/// accepted, and never in Developer mode. The role is read each time, so signing out or losing
/// it ends that at once.
pub(super) fn gameplay_telemetry() -> bool {
    telemetry_recorded(
        NOTICE_ACCEPTED.load(Ordering::Acquire),
        DEVELOPER_MODE.load(Ordering::Acquire),
        super::channels::developer_role(),
    )
}

/// Recorded once the notice is `accepted`, unless Developer mode is on: `chosen`, and the
/// account has the `role`.
fn telemetry_recorded(accepted: bool, chosen: bool, role: bool) -> bool {
    accepted && !(chosen && role)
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
    fn nothing_is_recorded_before_the_notice_is_accepted() {
        assert!(!telemetry_recorded(false, false, false));
        assert!(!telemetry_recorded(false, true, true));
        assert!(telemetry_recorded(true, false, false));
    }

    #[test]
    fn developer_mode_records_nothing_only_with_the_role() {
        assert!(!telemetry_recorded(true, true, true));
        assert!(telemetry_recorded(true, true, false));
        assert!(telemetry_recorded(true, false, true));
    }
}
