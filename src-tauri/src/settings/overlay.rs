// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What opens the overlay in the game (the overlay: friends, messages, servers, settings).
//! Saved under `overlay` in settings.json; the game asks for it every second
//! (`online/overlay.rs`), so a change reaches a running game at once.

use serde::{Deserialize, Serialize};

use super::voice::{KEY, MAX_KEY_NAME};

/// Home: the key that opens the overlay unless the player chose another.
pub(crate) const DEFAULT_KEY: u32 = 0x24;
pub(crate) const DEFAULT_KEY_NAME: &str = "Home";
/// A pad's two sticks pressed in, in the bits the game's runtime gives a pad's buttons.
pub(crate) const BOTH_STICKS: u32 = 0x3000;

/// What opens and closes the overlay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct OverlaySettings {
    /// The key's Windows virtual-key code, and its name as the window showed it.
    pub(crate) key: u32,
    pub(crate) key_name: String,
    /// Holding both of a pad's sticks pressed for a moment opens it too.
    pub(crate) pad: bool,
    /// It hangs from the top as a panel, with the game clear around it, instead of over the whole
    /// screen.
    pub(crate) compact: bool,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            key: DEFAULT_KEY,
            key_name: DEFAULT_KEY_NAME.to_owned(),
            pad: true,
            compact: false,
        }
    }
}

impl OverlaySettings {
    /// These settings when the game would take them, or why not.
    pub(crate) fn checked(self) -> Result<Self, String> {
        // 1 to 6 are the mouse's buttons: one of them would open the overlay with every shot.
        const MOUSE: std::ops::RangeInclusive<u32> = 1..=6;
        let named =
            !self.key_name.trim().is_empty() && self.key_name.chars().count() <= MAX_KEY_NAME;
        if !KEY.contains(&self.key) || MOUSE.contains(&self.key) || !named {
            return Err(msg_str!("That key cannot open the overlay.").into());
        }
        Ok(self)
    }

    /// The pad's buttons that open it when held together; 0 for none.
    pub(crate) fn pad_buttons(&self) -> u32 {
        if self.pad {
            BOTH_STICKS
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_opens_it_by_default_and_a_mouse_button_never_does() {
        let settings = OverlaySettings::default().checked().unwrap();
        assert_eq!((settings.key, settings.pad_buttons()), (0x24, 0x3000));
        for key in [0, 1, 6, 255] {
            let changed = OverlaySettings {
                key,
                ..OverlaySettings::default()
            };
            assert!(changed.checked().is_err(), "{key}");
        }
        let nameless = OverlaySettings {
            key_name: " ".into(),
            ..OverlaySettings::default()
        };
        assert!(nameless.checked().is_err());
    }
}
