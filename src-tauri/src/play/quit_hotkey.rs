// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! The quit hotkey: while a Play's game runs, a key combination (Alt+F4 unless the player
//! changed it in Settings › Shaders and launch, or turned it off) pressed in the game's window
//! closes the game as Stop does, politely first, so larp and VIctory write the pipelines they
//! compiled before ending and the next start doesn't compile them again.
//!
//! The keys are held only while the game (or a program it started) is in front: in any other
//! window they do what they always do. Windows only (platform/windows_bar.rs registers them,
//! as the in-game bar's Ctrl+Shift+H); elsewhere nothing is watched.
//! Adapted from Ignition (zro-zro-zro-zro/Ignition, MIT), QuitHotkey.cs.

use std::fmt;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// How often the window in front is looked at, and the longest wait for the keys.
const POLL: Duration = Duration::from_millis(100);

/// The id the quit hotkey is registered under on its own thread.
const HOTKEY_ID: i32 = 0x5651; // "VQ"

/// Failed registrations in a row after which the player is told the keys are taken.
const FAILURES_BEFORE_WARNING: u32 = 10;

// Windows' virtual-key codes (the "Virtual-Key Codes" page of the Windows docs).
/// The `0` key; the digits follow it up to [`VK_9`].
const VK_0: u16 = 0x30;
/// The `9` key.
const VK_9: u16 = 0x39;
/// The `A` key; the letters follow it up to [`VK_Z`].
const VK_A: u16 = 0x41;
/// The `Z` key.
const VK_Z: u16 = 0x5A;
/// SPACEBAR (`VK_SPACE`).
const VK_SPACE: u16 = 0x20;
/// ENTER (`VK_RETURN`).
const VK_RETURN: u16 = 0x0D;
/// DEL (`VK_DELETE`).
const VK_DELETE: u16 = 0x2E;
/// F1 (`VK_F1`); the function keys follow it up to [`VK_F24`].
const VK_F1: u16 = 0x70;
/// F4 (`VK_F4`).
const VK_F4: u16 = 0x73;
/// F24 (`VK_F24`).
const VK_F24: u16 = 0x87;

/// The keys a combination may end with: their names as saved and shown, and Windows' virtual
/// key codes. Escape, Backspace and Tab are left out: the Settings row uses the first two, and
/// Alt+Tab belongs to the system.
const KEYS: &[(&str, u16)] = &[
    ("Space", 0x20),
    ("Enter", 0x0D),
    ("Pause", 0x13),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("End", 0x23),
    ("Home", 0x24),
    ("Left", 0x25),
    ("Up", 0x26),
    ("Right", 0x27),
    ("Down", 0x28),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
];

/// A key combination: Ctrl, Alt and Shift, and one key (a Windows virtual key code).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: u16,
}

impl Combo {
    /// Alt+F4, the default.
    pub(crate) const ALT_F4: Combo = Combo {
        ctrl: false,
        alt: true,
        shift: false,
        key: VK_F4,
    };

    /// "Alt+F4", "ctrl + shift + q": `None` for "off", an empty text or nonsense.
    pub(crate) fn parse(text: &str) -> Option<Combo> {
        let text = text.trim();
        if text.is_empty() || text.eq_ignore_ascii_case("off") {
            return None;
        }
        let (mut ctrl, mut alt, mut shift, mut key) = (false, false, false, None);
        for part in text.split('+').map(str::trim) {
            let lower = part.to_ascii_lowercase();
            match lower.as_str() {
                "ctrl" | "control" if !ctrl => ctrl = true,
                "alt" if !alt => alt = true,
                "shift" if !shift => shift = true,
                _ if key.is_none() => key = Some(key_code(part)?),
                _ => return None,
            }
        }
        let combo = Combo {
            ctrl,
            alt,
            shift,
            key: key?,
        };
        combo.usable().then_some(combo)
    }

    /// Whether the combination can be a quit hotkey: a letter, digit, Space or Enter needs Ctrl
    /// or Alt (alone or with Shift it is typing), and Ctrl+Alt+Delete is the system's.
    fn usable(&self) -> bool {
        let typed = matches!(self.key, VK_0..=VK_9 | VK_A..=VK_Z | VK_SPACE | VK_RETURN);
        if typed && !self.ctrl && !self.alt {
            return false;
        }
        !(self.ctrl && self.alt && self.key == VK_DELETE)
    }
}

/// "Ctrl+Alt+Shift+Key", as saved and as Settings shows it.
impl fmt::Display for Combo {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if on {
                formatter.write_str(name)?;
            }
        }
        formatter.write_str(&key_name(self.key))
    }
}

/// A key's virtual key code from its name: "Q", "5", "F4", "PageUp" (any case).
fn key_code(name: &str) -> Option<u16> {
    let upper = name.to_ascii_uppercase();
    let mut chars = upper.chars();
    if let (Some(only), None) = (chars.next(), chars.next()) {
        if only.is_ascii_uppercase() || only.is_ascii_digit() {
            return Some(only as u16);
        }
    }
    if let Some(number) = upper
        .strip_prefix('F')
        .and_then(|digits| digits.parse::<u16>().ok())
    {
        return (1..=VK_F24 - VK_F1 + 1)
            .contains(&number)
            .then_some(VK_F1 - 1 + number);
    }
    KEYS.iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name))
        .map(|(_, code)| *code)
}

fn key_name(code: u16) -> String {
    match code {
        VK_0..=VK_9 | VK_A..=VK_Z => char::from(code as u8).to_string(),
        VK_F1..=VK_F24 => format!("F{}", code - VK_F1 + 1),
        _ => KEYS
            .iter()
            .find(|(_, known)| *known == code)
            .map_or_else(|| format!("0x{code:02X}"), |(name, _)| (*name).to_string()),
    }
}

/// The saved setting: a combination, or none (off). Saved as its text ("Alt+F4", "off");
/// missing from an older settings file, or unreadable, it is Alt+F4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Setting(pub Option<Combo>);

impl Default for Setting {
    fn default() -> Self {
        Self(Some(Combo::ALT_F4))
    }
}

impl fmt::Display for Setting {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(combo) => combo.fmt(formatter),
            None => formatter.write_str("off"),
        }
    }
}

impl Setting {
    /// The text Settings sends: "off", or a combination that can be used. `None` for anything else.
    pub(crate) fn from_text(text: &str) -> Option<Self> {
        if text.trim().eq_ignore_ascii_case("off") {
            return Some(Self(None));
        }
        Combo::parse(text).map(|combo| Self(Some(combo)))
    }
}

impl Serialize for Setting {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Setting {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(value.as_str().and_then(Self::from_text).unwrap_or_default())
    }
}

/// The keys in use now: Settings changes them while the game runs, and the watch follows.
static CURRENT: Mutex<Option<Combo>> = Mutex::new(Some(Combo::ALT_F4));

/// Sets the keys the watch holds (from Play's settings, and when the player changes them).
pub(crate) fn set_current(setting: Setting) {
    *CURRENT.lock().unwrap() = setting.0;
}

fn current() -> Option<Combo> {
    *CURRENT.lock().unwrap()
}

/// Watches for the keys while process `pid` runs (`running` says so). `pressed` runs once
/// when they are pressed in the game's window: the caller closes the game as Stop does. A
/// line for the job's log goes to `log`. Returns at once.
pub(crate) fn follow(
    pid: u32,
    running: impl Fn() -> bool + Send + 'static,
    log: impl Fn(String) + Send + 'static,
    pressed: impl FnOnce(Combo) + Send + 'static,
) {
    if !cfg!(windows) {
        return;
    }
    std::thread::spawn(move || watch(pid, &running, &log, pressed));
}

fn watch(
    pid: u32,
    running: &impl Fn() -> bool,
    log: &impl Fn(String),
    pressed: impl FnOnce(Combo),
) {
    // The registration is this thread's: taken while the game is in front, given back otherwise.
    let mut held: Option<(Combo, crate::platform::Hotkey)> = None;
    let mut refused: Option<Combo> = None;
    // An F1 restart's earlier watch may hold the keys for a moment: only a refusal that lasts
    // a second is another program's.
    let mut failures = 0u32;
    while running() {
        let wanted = current().filter(|_| crate::platform::tree_in_front(pid));
        if held.as_ref().map(|(combo, _)| *combo) != wanted {
            held = None;
            if let Some(combo) = wanted {
                held = crate::platform::Hotkey::combo(
                    HOTKEY_ID,
                    combo.ctrl,
                    combo.alt,
                    combo.shift,
                    combo.key,
                )
                .map(|keys| (combo, keys));
                failures = if held.is_some() { 0 } else { failures + 1 };
                if failures >= FAILURES_BEFORE_WARNING && refused != Some(combo) {
                    log(format!(
                        "The quit hotkey ({combo}) is in use by another program, so it does not close the game."
                    ));
                    refused = Some(combo);
                }
            } else {
                failures = 0;
            }
        }
        let hit = match &held {
            Some((combo, keys)) => keys.pressed(POLL).then_some(*combo),
            None => {
                std::thread::sleep(POLL);
                None
            }
        };
        if let Some(combo) = hit {
            // The keys are given back as this returns.
            pressed(combo);
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combinations_read_and_write_as_settings_shows_them() {
        for text in [
            "Alt+F4",
            "Ctrl+Shift+Q",
            "Ctrl+Alt+End",
            "F12",
            "Shift+F1",
            "Ctrl+5",
            "Alt+PageDown",
        ] {
            let combo = Combo::parse(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(combo.to_string(), text);
        }
        assert_eq!(Combo::parse("alt + f4"), Some(Combo::ALT_F4));
        assert_eq!(
            Combo::parse("shift+control+q"),
            Some(Combo {
                ctrl: true,
                alt: false,
                shift: true,
                key: u16::from(b'Q'),
            })
        );
        assert_eq!(
            Combo::parse("Ctrl+Shift+Q").map(|character| character.to_string()),
            Some("Ctrl+Shift+Q".into())
        );
    }

    #[test]
    fn off_and_nonsense_are_no_combination() {
        for text in [
            "off",
            "OFF",
            "",
            "  ",
            "Alt",
            "Ctrl+Shift",
            "Alt+F4+F5",
            "Alt+Alt+F4",
            "Alt+F25",
            "Alt+F0",
            "Alt+Escape",
            "Alt+Tab",
            "Alt+Backspace",
            "Win+Q",
            "Alt+?",
        ] {
            assert_eq!(Combo::parse(text), None, "{text:?}");
        }
        // Typing keys need Ctrl or Alt; Ctrl+Alt+Delete is the system's.
        for text in [
            "Q",
            "Shift+Q",
            "5",
            "Space",
            "Shift+Enter",
            "Ctrl+Alt+Delete",
        ] {
            assert_eq!(Combo::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_setting_is_alt_f4_until_changed_and_can_be_off() {
        assert_eq!(Setting::default().to_string(), "Alt+F4");
        assert_eq!(Setting::from_text("off"), Some(Setting(None)));
        assert_eq!(Setting(None).to_string(), "off");
        assert_eq!(Setting::from_text("Q"), None);
        let saved = serde_json::to_string(&Setting::from_text("ctrl+shift+q").unwrap()).unwrap();
        assert_eq!(saved, "\"Ctrl+Shift+Q\"");
        let read = |json: &str| serde_json::from_str::<Setting>(json).unwrap();
        assert_eq!(read("\"off\"").0, None);
        assert_eq!(read("\"Ctrl+Shift+Q\"").to_string(), "Ctrl+Shift+Q");
        // Something unreadable is the default again.
        assert_eq!(read("\"nonsense\""), Setting::default());
        assert_eq!(read("7"), Setting::default());
    }
}
