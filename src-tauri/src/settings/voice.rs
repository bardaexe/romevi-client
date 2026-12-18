// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Settings › Voice: how the player talks and hears on servers with voice. Saved under `voice`
//! in settings.json; the game asks for them every second (`voice-settings` on its pipe,
//! online/join.rs), so a change reaches a running game at once.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// The microphone's volume, in percent of what the device gives.
pub(crate) const MICROPHONE_PERCENT: std::ops::RangeInclusive<u16> = 50..=150;
/// How loud other players are, in percent.
pub(crate) const VOLUME_PERCENT: std::ops::RangeInclusive<u16> = 0..=150;
/// Windows virtual-key codes a talk key may have (mouse buttons are 1 to 6).
pub(crate) const KEY: std::ops::RangeInclusive<u32> = 1..=254;
/// N: the default talk key, free in the game's default bindings.
pub(crate) const DEFAULT_TALK_KEY: u32 = 0x4E;
pub(crate) const DEFAULT_TALK_KEY_NAME: &str = "N";
/// The longest key name and device id and name the game takes.
pub(crate) const MAX_KEY_NAME: usize = 32;
pub(crate) const MAX_DEVICE_ID: usize = 512;
pub(crate) const MAX_DEVICE_NAME: usize = 256;
/// The volumes as they come.
const FULL_PERCENT: u16 = 100;

/// A microphone or speakers the player chose: Windows' endpoint id, and its name for when the
/// id is not found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Device {
    pub(crate) id: String,
    pub(crate) name: String,
}

/// The player's voice settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct VoiceSettings {
    /// Off: no voice on any server.
    pub(crate) enabled: bool,
    /// Speech goes out whenever the player speaks; off (the default): while the talk key is held.
    pub(crate) open_microphone: bool,
    /// The talk key's Windows virtual-key code, and its name as the window showed it.
    pub(crate) key: u32,
    pub(crate) key_name: String,
    /// None: Windows' default device.
    pub(crate) input: Option<Device>,
    pub(crate) output: Option<Device>,
    pub(crate) microphone: u16,
    pub(crate) volume: u16,
    pub(crate) noise_suppression: bool,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            open_microphone: false,
            key: DEFAULT_TALK_KEY,
            key_name: DEFAULT_TALK_KEY_NAME.to_owned(),
            input: None,
            output: None,
            microphone: FULL_PERCENT,
            volume: FULL_PERCENT,
            noise_suppression: true,
        }
    }
}

fn device_fits(device: &Option<Device>) -> bool {
    device.as_ref().is_none_or(|device| {
        !device.id.is_empty()
            && device.id.len() <= MAX_DEVICE_ID
            && device.name.len() <= MAX_DEVICE_NAME
    })
}

impl VoiceSettings {
    /// These settings when the game would take them, or why not.
    pub(crate) fn checked(self) -> Result<Self, String> {
        if !KEY.contains(&self.key) {
            return Err(msg!("That key cannot be the talk key."));
        }
        if self.key_name.trim().is_empty() || self.key_name.chars().count() > MAX_KEY_NAME {
            return Err(msg!("The talk key needs a short name."));
        }
        if !MICROPHONE_PERCENT.contains(&self.microphone) || !VOLUME_PERCENT.contains(&self.volume)
        {
            return Err(msg!("That volume is out of range."));
        }
        if !device_fits(&self.input) || !device_fits(&self.output) {
            return Err(msg!("That device cannot be chosen."));
        }
        Ok(self)
    }

    /// What the game gets for `voice-settings` (romevi-server `crates/romevi-client/src/voice/settings.rs`).
    pub(crate) fn answer(&self) -> Value {
        json!({
            "enabled": self.enabled,
            "mode": if self.open_microphone { "open" } else { "push" },
            "key": self.key,
            "keyName": self.key_name,
            "input": self.input,
            "output": self.output,
            "microphone": self.microphone,
            "volume": self.volume,
            "noiseSuppression": self.noise_suppression,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_talk_on_n_and_the_game_gets_its_words() {
        let settings = VoiceSettings::default().checked().unwrap();
        assert_eq!(
            settings.answer(),
            json!({
                "enabled": true, "mode": "push", "key": 78, "keyName": "N",
                "input": null, "output": null,
                "microphone": 100, "volume": 100, "noiseSuppression": true,
            })
        );
        let open = VoiceSettings {
            open_microphone: true,
            output: Some(Device {
                id: "{0.0.0.00000000}.{guid}".into(),
                name: "Headset".into(),
            }),
            ..VoiceSettings::default()
        };
        let answer = open.answer();
        assert_eq!(answer["mode"], "open");
        assert_eq!(answer["output"]["name"], "Headset");
    }

    #[test]
    fn settings_out_of_bounds_are_refused() {
        let base = VoiceSettings::default();
        let refused = [
            VoiceSettings {
                key: 0,
                ..base.clone()
            },
            VoiceSettings {
                key: 255,
                ..base.clone()
            },
            VoiceSettings {
                key_name: " ".into(),
                ..base.clone()
            },
            VoiceSettings {
                microphone: 49,
                ..base.clone()
            },
            VoiceSettings {
                volume: 151,
                ..base.clone()
            },
            VoiceSettings {
                input: Some(Device {
                    id: String::new(),
                    name: "x".into(),
                }),
                ..base.clone()
            },
        ];
        for settings in refused {
            assert!(settings.clone().checked().is_err(), "{settings:?}");
        }
        let quiet = VoiceSettings {
            volume: 0,
            microphone: 150,
            key: 2,
            ..base
        };
        assert!(quiet.checked().is_ok());
    }

    #[test]
    fn saved_settings_missing_a_field_keep_its_default() {
        let saved: VoiceSettings = serde_json::from_value(json!({ "volume": 40 })).unwrap();
        assert_eq!(saved.volume, 40);
        assert_eq!(saved.key, DEFAULT_TALK_KEY);
        assert!(saved.enabled && saved.noise_suppression && !saved.open_microphone);
    }
}
