// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A channel build's mouse and keyboard controls: `<package>\bindings.ini`, which its runtime
//! reads (`LARP_MNK_BINDINGS`, set by the package's `launch.ps1`) and writes with its defaults
//! at the first start. Its rules are the runtime's (`modules/gameinput/mnk.rs` `parse`):
//! `Name = value` lines, `#` starts a comment, `[section]` lines are skipped, names are matched
//! without regard to case and a few have older names. A control's value is a key or several
//! (`Shift, Enter`), or `none`; an option is a number, a switch (`1` / `0`) or a word. A line
//! the runtime cannot read makes it drop the whole file, so the launcher writes only names and
//! values it reads.
//!
//! A change rewrites only the line of the name changed (the first one, under the name it already
//! has; later lines of the same name go, as the runtime's own editor does); comments, unknown
//! names and every other line stay as they are. A package whose `bin\features.json` says
//! `bindings_live` has a runtime that applies a change while it runs; another reads the file at
//! its start only, and may save its own keys over a change made while it runs.
//!
//! The ROME VI framework reads the same file for the keys the game's prompts show:
//! romevi-server's `crates/romevi-prompts/src/bindings.rs` carries a copy of `CONTROLS`, `entry`,
//! `keys`, `key_code` and `key_name`, and a test there compares it with this file. Change both.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// The file, in the package's folder (beside `bin`).
pub(crate) const FILE: &str = "bindings.ini";

/// The file of a package.
pub(crate) fn path(package: &Path) -> PathBuf {
    package.join(FILE)
}

/// One control: its name in the file, older names the runtime also reads, its keys by default,
/// and whether it takes one key only.
pub(crate) struct Control {
    pub key: &'static str,
    pub aliases: &'static [&'static str],
    pub default: &'static [&'static str],
    pub single: bool,
}

const fn many(key: &'static str, default: &'static [&'static str]) -> Control {
    Control {
        key,
        aliases: &[],
        default,
        single: false,
    }
}

const fn one(
    key: &'static str,
    aliases: &'static [&'static str],
    default: &'static [&'static str],
) -> Control {
    Control {
        key,
        aliases,
        default,
        single: true,
    }
}

/// Every control the runtime reads (`mnk::CONTROLS`), in its order.
pub(crate) const CONTROLS: &[Control] = &[
    many("MoveUp", &["W"]),
    many("MoveDown", &["S"]),
    many("MoveLeft", &["A"]),
    many("MoveRight", &["D"]),
    many("Sprint", &[]),
    many("RT", &["Mouse1"]),
    many("LT", &["Mouse2"]),
    many("A", &["Shift", "Enter"]),
    many("B", &["R", "Backspace"]),
    many("X", &["Space", "X"]),
    many("Y", &["F"]),
    many("LB", &["Tab"]),
    many("RB", &["Q", "Mouse5"]),
    many("LS", &["Ctrl"]),
    many("RS", &["C", "Mouse3"]),
    many("Focus", &["CapsLock", "Mouse4"]),
    many("Menu", &["Esc"]),
    many("View", &["V"]),
    many("DpadUp", &["Up"]),
    many("DpadDown", &["Down"]),
    many("DpadLeft", &["Left"]),
    many("DpadRight", &["E", "Right"]),
    one("Handbrake", &[], &["Space"]),
    one("AircraftYawLeft", &["aircraft_yaw_left", "YawLeft"], &["Q"]),
    one(
        "AircraftYawRight",
        &["aircraft_yaw_right", "YawRight"],
        &["E"],
    ),
    one("Headlights", &["headlights"], &["H"]),
    one("QuickThrow", &["quick_throw"], &["G"]),
    one("SwitchShoulder", &["switch_shoulder"], &["X"]),
    one("Dive", &["dive"], &["Ctrl"]),
    one("VehicleAim", &["vehicle_aim"], &["Mouse2"]),
    one("RightStickMouse", &["right_stick_mouse"], &["Alt"]),
    many("LookUp", &["I"]),
    many("LookDown", &["K"]),
    many("LookLeft", &["J"]),
    many("LookRight", &["L"]),
];

/// The aim sensitivity's steps (radians a mouse count), as the runtime's own menu offered.
pub(crate) const AIM_STEPS: &[f64] = &[
    0.0004, 0.0006, 0.0008, 0.0010, 0.0012, 0.0015, 0.0018, 0.0022, 0.0026, 0.0030, 0.0040, 0.0050,
    0.0060,
];

/// The stick sensitivity's steps.
pub(crate) const STICK_STEPS: &[f64] = &[0.045, 0.075, 0.100, 0.135, 0.175, 0.220, 0.280, 0.350];

/// Decimals the aim sensitivity is written with.
const AIM_DECIMALS: usize = 4;
/// The aim sensitivity without a line in the file.
const AIM_DEFAULT: f64 = 0.0015;
/// Decimals the stick sensitivity is written with.
const STICK_DECIMALS: usize = 3;
/// The stick sensitivity without a line in the file: the runtime turns slowly.
const STICK_DEFAULT: f64 = 0.045;
/// How far outside its steps' range a number may be and still count as in it (rounding).
const STEP_TOLERANCE: f64 = 1e-9;
/// Bytes a rewritten file may grow by before its text is moved to a larger buffer.
const REWRITE_SLACK_BYTES: usize = 32;

/// What an option takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum OptionKind {
    /// One of these words (the first is the default).
    Word(&'static [&'static str]),
    /// `1` or `0`, with its default.
    Switch(bool),
    /// A number, one of the steps, written with this many decimals; its default.
    Steps(&'static [f64], usize, f64),
}

/// One option of the file.
pub(crate) struct BindingOption {
    pub key: &'static str,
    pub aliases: &'static [&'static str],
    pub kind: OptionKind,
}

const fn opt(
    key: &'static str,
    aliases: &'static [&'static str],
    kind: OptionKind,
) -> BindingOption {
    BindingOption { key, aliases, kind }
}

/// Every option the launcher offers, in the order the window shows them.
pub(crate) const OPTIONS: &[BindingOption] = &[
    opt(
        "AimSensitivity",
        &["MouseSensitivity"],
        OptionKind::Steps(AIM_STEPS, AIM_DECIMALS, AIM_DEFAULT),
    ),
    // Without a line the runtime turns slowly (0.045); its own file has 0.135.
    opt(
        "Sensitivity",
        &[],
        OptionKind::Steps(STICK_STEPS, STICK_DECIMALS, STICK_DEFAULT),
    ),
    opt("InvertY", &[], OptionKind::Switch(false)),
    opt("MenuMouse", &[], OptionKind::Switch(true)),
    opt("NativeAim", &[], OptionKind::Switch(true)),
    opt(
        "SprintMode",
        &[],
        OptionKind::Word(&["tap", "holda", "click", "hold"]),
    ),
    opt(
        "KeyboardDriving",
        &["keyboard_driving"],
        OptionKind::Switch(true),
    ),
    opt(
        "VehicleAutoCenter",
        &["vehicle_auto_center"],
        OptionKind::Word(&["auto", "off", "on"]),
    ),
    opt(
        "NativeActions",
        &["native_actions"],
        OptionKind::Switch(true),
    ),
    opt(
        "WheelWeaponSwitch",
        &["wheel_weapon_switch"],
        OptionKind::Switch(true),
    ),
    opt(
        "Prompts",
        &[],
        OptionKind::Word(&["auto", "keys", "xbox", "playstation"]),
    ),
];

/// The file the runtime writes when it has none, its header naming the launcher; what Reset to
/// defaults writes.
pub(crate) const DEFAULT_TEXT: &str = "\
# Mouse and keyboard keys. Change them in the ROME VI launcher: the build's Game settings, Controls.
# Live hotkeys: F5 = on-foot mode, F6 = cursor lock, F8 = auto-center, [/] = AimSensitivity
Sensitivity = 0.135
NativeAim = 1
AimSensitivity = 0.0015
InvertY = 0
MenuMouse = 1
Prompts = auto
KeyboardDriving = 1
VehicleAutoCenter = auto
NativeActions = 1
WheelWeaponSwitch = 1
Headlights = H
QuickThrow = G
SwitchShoulder = X
Dive = Ctrl
VehicleAim = Mouse2
Handbrake = Space
AircraftYawLeft = Q
AircraftYawRight = E
Focus = CapsLock, Mouse4
RightStickMouse = Alt
MoveUp = W
MoveDown = S
MoveLeft = A
MoveRight = D
Sprint = none
SprintMode = tap
RT = Mouse1
LT = Mouse2
A = Shift, Enter
B = R, Backspace
X = Space, X
Y = F
LB = Tab
RB = Q, Mouse5
LS = Ctrl
RS = C, Mouse3
Menu = Esc
View = V
DpadUp = Up
DpadDown = Down
DpadLeft = Left
DpadRight = E, Right
LookUp = I
LookDown = K
LookLeft = J
LookRight = L
";

/// The virtual key a key name stands for, as the runtime reads it (`mnk.rs` `key`).
pub(crate) fn key_code(name: &str) -> Option<u8> {
    let name = name.trim().to_ascii_uppercase();
    if name.len() == 1 && name.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(name.as_bytes()[0]);
    }
    if let Some(hex) = name.strip_prefix("0X") {
        return u8::from_str_radix(hex, 16)
            .ok()
            .filter(|v| *v > 0 && *v < 255);
    }
    Some(match name.as_str() {
        "MOUSE1" | "LMB" | "LEFTMOUSE" => 1,
        "MOUSE2" | "RMB" | "RIGHTMOUSE" => 2,
        "MOUSE3" | "MMB" => 4,
        "MOUSE4" | "XBUTTON1" => 5,
        "MOUSE5" | "XBUTTON2" => 6,
        "WHEELUP" => 0x0E,
        "WHEELDOWN" => 0x0F,
        "BACKSPACE" | "BACK" => 8,
        "TAB" => 9,
        "ENTER" | "RETURN" => 13,
        "SHIFT" => 16,
        "LSHIFT" | "LEFT_SHIFT" | "LEFTSHIFT" => 0xA0,
        "RSHIFT" | "RIGHT_SHIFT" | "RIGHTSHIFT" => 0xA1,
        "CTRL" | "CONTROL" => 17,
        "LCTRL" | "LCONTROL" | "LEFT_CTRL" | "LEFTCTRL" => 0xA2,
        "RCTRL" | "RCONTROL" | "RIGHT_CTRL" | "RIGHTCTRL" => 0xA3,
        "ALT" | "MENU" => 18,
        "LALT" | "LMENU" | "LEFT_ALT" | "LEFTALT" => 0xA4,
        "RALT" | "RMENU" | "RIGHT_ALT" | "RIGHTALT" => 0xA5,
        "CAPSLOCK" | "CAPS" => 0x14,
        "ESC" | "ESCAPE" => 27,
        "SPACE" | "SPACEBAR" => 32,
        "PAGEUP" | "PGUP" => 0x21,
        "PAGEDOWN" | "PGDN" => 0x22,
        "END" => 0x23,
        "HOME" => 0x24,
        "LEFT" | "ARROW_LEFT" => 37,
        "UP" | "ARROW_UP" => 38,
        "RIGHT" | "ARROW_RIGHT" => 39,
        "DOWN" | "ARROW_DOWN" => 40,
        "INSERT" | "INS" => 0x2D,
        "DELETE" | "DEL" => 0x2E,
        "NUM0" | "NUMPAD0" => 0x60,
        "NUM1" | "NUMPAD1" => 0x61,
        "NUM2" | "NUMPAD2" => 0x62,
        "NUM3" | "NUMPAD3" => 0x63,
        "NUM4" | "NUMPAD4" => 0x64,
        "NUM5" | "NUMPAD5" => 0x65,
        "NUM6" | "NUMPAD6" => 0x66,
        "NUM7" | "NUMPAD7" => 0x67,
        "NUM8" | "NUMPAD8" => 0x68,
        "NUM9" | "NUMPAD9" => 0x69,
        "F1" => 0x70,
        "F2" => 0x71,
        "F3" => 0x72,
        "F4" => 0x73,
        "F5" => 0x74,
        "F6" => 0x75,
        "F7" => 0x76,
        "F8" => 0x77,
        "F9" => 0x78,
        "F10" => 0x79,
        "F11" => 0x7A,
        "F12" => 0x7B,
        "SEMICOLON" => 0xBA,
        "EQUALS" | "PLUS" => 0xBB,
        "COMMA" => 0xBC,
        "MINUS" => 0xBD,
        "PERIOD" | "DOT" => 0xBE,
        "SLASH" => 0xBF,
        "GRAVE" | "TILDE" => 0xC0,
        "LBRACKET" => 0xDB,
        "BACKSLASH" => 0xDC,
        "RBRACKET" => 0xDD,
        "QUOTE" | "APOSTROPHE" => 0xDE,
        _ => return None,
    })
}

/// A virtual key's name as the runtime writes it (`mnk.rs` `vk_name`).
pub(crate) fn key_name(vk: u8) -> String {
    if vk.is_ascii_uppercase() || vk.is_ascii_digit() {
        return (vk as char).to_string();
    }
    match vk {
        1 => "Mouse1",
        2 => "Mouse2",
        4 => "Mouse3",
        5 => "Mouse4",
        6 => "Mouse5",
        0x0E => "WheelUp",
        0x0F => "WheelDown",
        8 => "Backspace",
        9 => "Tab",
        13 => "Enter",
        16 => "Shift",
        0xA0 => "LShift",
        0xA1 => "RShift",
        17 => "Ctrl",
        0xA2 => "LCtrl",
        0xA3 => "RCtrl",
        18 => "Alt",
        0xA4 => "LAlt",
        0xA5 => "RAlt",
        0x14 => "CapsLock",
        27 => "Esc",
        32 => "Space",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x23 => "End",
        0x24 => "Home",
        37 => "Left",
        38 => "Up",
        39 => "Right",
        40 => "Down",
        0x2D => "Insert",
        0x2E => "Delete",
        0x60..=0x69 => return format!("Num{}", vk - 0x60),
        0x70..=0x7B => return format!("F{}", vk - 0x6F),
        0xBA => "Semicolon",
        0xBB => "Equals",
        0xBC => "Comma",
        0xBD => "Minus",
        0xBE => "Period",
        0xBF => "Slash",
        0xC0 => "Grave",
        0xDB => "LBracket",
        0xDC => "Backslash",
        0xDD => "RBracket",
        0xDE => "Quote",
        _ => return format!("0x{vk:02X}"),
    }
    .to_owned()
}

/// A value that means no key, as the runtime reads it.
fn unbound(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "" | "none" | "unbound" | "off"
    )
}

/// A line's name and value, as the runtime reads them: the part before `#`, split at `=`.
fn entry(line: &str) -> Option<(&str, &str)> {
    let code = line.trim_start_matches('\u{FEFF}');
    let code = code.split('#').next().unwrap_or("").trim();
    if code.is_empty() || (code.starts_with('[') && code.ends_with(']')) {
        return None;
    }
    let (name, value) = code.split_once('=')?;
    Some((name.trim(), value.trim()))
}

/// Whether a name in the file is `key` or one of its older names.
fn names(name: &str, key: &str, aliases: &[&str]) -> bool {
    name.eq_ignore_ascii_case(key) || aliases.iter().any(|a| name.eq_ignore_ascii_case(a))
}

/// The values of every line of `key` (or an older name), in the file's order.
fn values<'a>(text: &'a str, key: &str, aliases: &[&str]) -> Vec<&'a str> {
    text.lines()
        .filter_map(entry)
        .filter(|(name, _)| names(name, key, aliases))
        .map(|(_, value)| value)
        .collect()
}

/// The keys of a control, as the runtime reads them (each line adds its keys, `none` adds
/// none), by the names the runtime writes; None when the file has no line for it.
pub(crate) fn keys(text: &str, control: &Control) -> Option<Vec<String>> {
    let found = values(text, control.key, control.aliases);
    if found.is_empty() {
        return None;
    }
    let mut keys = Vec::new();
    for value in found {
        if unbound(value) {
            if control.single {
                keys.clear();
            }
            continue;
        }
        let read: Vec<String> = if control.single {
            key_code(value).map(key_name).into_iter().collect()
        } else {
            value
                .split(',')
                .filter_map(key_code)
                .map(key_name)
                .collect()
        };
        if control.single {
            keys = read;
        } else {
            keys.extend(read);
        }
    }
    let mut seen = Vec::new();
    keys.retain(|key| {
        let new = !seen.contains(key);
        seen.push(key.clone());
        new
    });
    Some(keys)
}

/// An option's value as the window shows it: the word, `on` / `off`, or the number; the
/// option's default when the file has none, or one the runtime would not read.
pub(crate) fn option_value(text: &str, option: &BindingOption) -> String {
    let last = values(text, option.key, option.aliases).last().copied();
    match option.kind {
        OptionKind::Word(words) => last
            .map(|value| value.to_ascii_lowercase())
            .and_then(|value| word(option.key, &value).filter(|known| words.contains(known)))
            .unwrap_or(words[0])
            .to_owned(),
        OptionKind::Switch(default) => {
            let on = last.and_then(flag).unwrap_or(default);
            if on { "on" } else { "off" }.to_owned()
        }
        OptionKind::Steps(_, places, default) => {
            let number = last
                .and_then(|value| value.parse::<f64>().ok())
                .filter(|number| number.is_finite() && *number > 0.0)
                .unwrap_or(default);
            format!("{number:.places$}")
        }
    }
}

/// A switch as the runtime reads it.
fn flag(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// A word option's value in the window's words, from any spelling the runtime reads.
fn word(key: &str, value: &str) -> Option<&'static str> {
    let key = key.to_ascii_lowercase();
    Some(match (key.as_str(), value) {
        ("sprintmode", "tap" | "tapa") => "tap",
        ("sprintmode", "holda") => "holda",
        ("sprintmode", "click") => "click",
        ("sprintmode", "hold" | "holdls") => "hold",
        ("vehicleautocenter", "0" | "off" | "false" | "no" | "never") => "off",
        ("vehicleautocenter", "auto" | "delay" | "pc") => "auto",
        ("vehicleautocenter", "1" | "on" | "true" | "yes" | "stock") => "on",
        ("prompts", "auto") => "auto",
        ("prompts", "keys" | "keycaps" | "keyboard" | "kb") => "keys",
        ("prompts", "xbox") => "xbox",
        ("prompts", "playstation" | "ps" | "dualsense") => "playstation",
        _ => return None,
    })
}

/// The file with `key = value` in place of the first line of `key` or an older name (keeping
/// that line's own name, inline comment and line ending), later ones of it removed; at the end
/// when it has none. Every other line stays byte for byte.
fn upsert(text: &str, key: &str, aliases: &[&str], value: &str) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = String::with_capacity(text.len() + REWRITE_SLACK_BYTES);
    let mut done = false;
    for line in text.split_inclusive('\n') {
        let Some((name, _)) = entry(line).filter(|(name, _)| names(name, key, aliases)) else {
            out.push_str(line);
            continue;
        };
        if done {
            continue;
        }
        done = true;
        let body = line.trim_end_matches(['\r', '\n']);
        let end = &line[body.len()..];
        let comment = body
            .find('#')
            .map(|at| format!(" {}", body[at..].trim_end()))
            .unwrap_or_default();
        let bom = if body.starts_with('\u{FEFF}') {
            "\u{FEFF}"
        } else {
            ""
        };
        out.push_str(&format!("{bom}{name} = {value}{comment}{end}"));
    }
    if !done {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str(newline);
        }
        out.push_str(&format!("{key} = {value}{newline}"));
    }
    out
}

/// Why a change is refused.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    UnknownName,
    UnknownValue,
}

/// The control a name stands for.
pub(crate) fn control(name: &str) -> Option<&'static Control> {
    CONTROLS
        .iter()
        .find(|control| names(name, control.key, control.aliases))
}

/// The option a name stands for.
pub(crate) fn option(name: &str) -> Option<&'static BindingOption> {
    OPTIONS
        .iter()
        .find(|option| names(name, option.key, option.aliases))
}

/// `text` with a control's keys set (none: `none`). Every key must be one the runtime reads;
/// a one-key control takes one.
pub(crate) fn set_keys(text: &str, name: &str, keys: &[String]) -> Result<String, Refused> {
    let found = control(name).ok_or(Refused::UnknownName)?;
    let mut names: Vec<String> = Vec::new();
    for key in keys {
        let virtual_key = key_code(key).ok_or(Refused::UnknownValue)?;
        let name = key_name(virtual_key);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if found.single && names.len() > 1 {
        return Err(Refused::UnknownValue);
    }
    let value = if names.is_empty() {
        "none".to_owned()
    } else {
        names.join(", ")
    };
    Ok(upsert(text, found.key, found.aliases, &value))
}

/// `text` with an option set: a word it offers, `on` / `off` for a switch, or a number within
/// its steps' range for a sensitivity (written as the runtime writes it).
pub(crate) fn set_option(text: &str, name: &str, value: &str) -> Result<String, Refused> {
    let found = option(name).ok_or(Refused::UnknownName)?;
    let value = value.trim().to_ascii_lowercase();
    let written = match found.kind {
        OptionKind::Word(words) => word(found.key, &value)
            .filter(|known| words.contains(known))
            .ok_or(Refused::UnknownValue)?
            .to_owned(),
        OptionKind::Switch(_) => if flag(&value).ok_or(Refused::UnknownValue)? {
            "1"
        } else {
            "0"
        }
        .to_owned(),
        OptionKind::Steps(steps, places, _) => {
            let number = value.parse::<f64>().map_err(|_| Refused::UnknownValue)?;
            let (low, high) = (steps[0], steps[steps.len() - 1]);
            if !number.is_finite()
                || number < low - STEP_TOLERANCE
                || number > high + STEP_TOLERANCE
            {
                return Err(Refused::UnknownValue);
            }
            format!("{number:.places$}")
        }
    };
    Ok(upsert(text, found.key, found.aliases, &written))
}

/// One control as the window shows it.
#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ControlView {
    pub key: &'static str,
    pub keys: Vec<String>,
    pub default: Vec<&'static str>,
    pub single: bool,
}

/// One option as the window shows it.
#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct OptionView {
    pub key: &'static str,
    /// The words offered (empty for a switch or a number).
    pub choices: Vec<&'static str>,
    /// A sensitivity's steps.
    pub steps: Vec<f64>,
    pub value: String,
}

/// The controls as the window shows them.
#[derive(Debug, Serialize)]
pub(crate) struct View {
    /// Whether the file exists (the runtime writes it at the first start; until then the
    /// defaults show, and a change writes the default file with it).
    pub exists: bool,
    /// Whether the build's game runs.
    pub running: bool,
    /// Whether its runtime applies a change while it runs.
    pub live: bool,
    pub options: Vec<OptionView>,
    pub controls: Vec<ControlView>,
}

/// The view of a file (None: none yet, the defaults show).
pub(crate) fn view(text: Option<&str>, running: bool, live: bool) -> View {
    let shown = text.unwrap_or(DEFAULT_TEXT);
    View {
        exists: text.is_some(),
        running,
        live,
        options: OPTIONS
            .iter()
            .map(|option| OptionView {
                key: option.key,
                choices: match option.kind {
                    OptionKind::Word(words) => words.to_vec(),
                    _ => Vec::new(),
                },
                steps: match option.kind {
                    OptionKind::Steps(steps, ..) => steps.to_vec(),
                    _ => Vec::new(),
                },
                value: option_value(shown, option),
            })
            .collect(),
        controls: CONTROLS
            .iter()
            .map(|control| ControlView {
                key: control.key,
                keys: keys(shown, control).unwrap_or_else(|| {
                    control
                        .default
                        .iter()
                        .map(|key| (*key).to_owned())
                        .collect()
                }),
                default: control.default.to_vec(),
                single: control.single,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINE: &str = "# my keys\r\n[keys]\r\nAimSensitivity = 0.0022 # fast\r\nMoveUp = W\r\nMoveUp = Up\r\nheadlights = J\r\nMyMod = 3\r\nSprint = none\r\n";

    #[test]
    fn a_round_trip_keeps_comments_and_unknown_lines() {
        let changed = set_keys(MINE, "MoveUp", &["W".into(), "Mouse4".into()]).unwrap();
        assert_eq!(
            changed,
            "# my keys\r\n[keys]\r\nAimSensitivity = 0.0022 # fast\r\nMoveUp = W, Mouse4\r\nheadlights = J\r\nMyMod = 3\r\nSprint = none\r\n"
        );
        // An older name keeps its own spelling; the inline comment stays.
        let changed = set_keys(&changed, "Headlights", &["h".into()]).unwrap();
        assert!(changed.contains("\r\nheadlights = H\r\n"));
        let changed = set_option(&changed, "AimSensitivity", "0.003").unwrap();
        assert!(changed.contains("\r\nAimSensitivity = 0.0030 # fast\r\n"));
        // A name the file lacks goes at the end.
        let changed = set_option(&changed, "InvertY", "on").unwrap();
        assert!(changed.ends_with("Sprint = none\r\nInvertY = 1\r\n"));
        assert!(changed.contains("MyMod = 3"));
    }

    #[test]
    fn keys_and_options_read_as_the_runtime_reads_them() {
        let moves = control("MoveUp").unwrap();
        assert_eq!(keys(MINE, moves).unwrap(), ["W", "Up"]);
        assert_eq!(keys(MINE, control("Headlights").unwrap()).unwrap(), ["J"]);
        assert_eq!(
            keys(MINE, control("Sprint").unwrap()).unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(keys(MINE, control("RT").unwrap()), None);
        let aim = option("AimSensitivity").unwrap();
        assert_eq!(option_value(MINE, aim), "0.0022");
        assert_eq!(option_value(MINE, option("InvertY").unwrap()), "off");
        assert_eq!(
            option_value("SprintMode = holdls\n", option("SprintMode").unwrap()),
            "hold"
        );
        assert_eq!(
            option_value("Prompts = ps\n", option("Prompts").unwrap()),
            "playstation"
        );
        assert_eq!(
            option_value("", option("VehicleAutoCenter").unwrap()),
            "auto"
        );
    }

    #[test]
    fn only_names_and_values_the_runtime_reads_are_written() {
        assert_eq!(
            set_keys(MINE, "Jump", &["Space".into()]),
            Err(Refused::UnknownName)
        );
        assert_eq!(
            set_keys(MINE, "RT", &["Banana".into()]),
            Err(Refused::UnknownValue)
        );
        // A one-key control takes one key.
        assert_eq!(
            set_keys(MINE, "Dive", &["Ctrl".into(), "C".into()]),
            Err(Refused::UnknownValue)
        );
        assert!(set_keys(MINE, "Dive", &[]).unwrap().contains("Dive = none"));
        assert_eq!(
            set_option(MINE, "SprintMode", "run"),
            Err(Refused::UnknownValue)
        );
        assert_eq!(
            set_option(MINE, "AimSensitivity", "1"),
            Err(Refused::UnknownValue)
        );
        assert_eq!(
            set_option(MINE, "Sensitivity", "0.2"),
            Ok(upsert(MINE, "Sensitivity", &[], "0.200"))
        );
        assert_eq!(set_option(MINE, "Nope", "1"), Err(Refused::UnknownName));
    }

    #[test]
    fn every_control_and_the_default_file_parse_as_the_runtime_reads_them() {
        for control in CONTROLS {
            assert_eq!(
                keys(DEFAULT_TEXT, control).unwrap(),
                control
                    .default
                    .iter()
                    .map(|key| (*key).to_owned())
                    .collect::<Vec<_>>(),
                "{}",
                control.key
            );
            for key in control.default {
                let virtual_key = key_code(key).unwrap_or_else(|| panic!("{key}"));
                assert_eq!(key_name(virtual_key), *key);
            }
        }
        for option in OPTIONS {
            let found = values(DEFAULT_TEXT, option.key, option.aliases);
            assert_eq!(found.len(), 1, "{}", option.key);
        }
        let shown = view(None, false, false);
        assert!(!shown.exists);
        let aim = shown
            .options
            .iter()
            .find(|option| option.key == "AimSensitivity")
            .unwrap();
        assert_eq!(aim.value, "0.0015");
        assert_eq!(aim.steps.len(), 13);
    }

    #[test]
    fn every_key_name_the_window_captures_is_read() {
        // The names src/features/library/key-capture.ts gives (its own test lists the same).
        for name in [
            "A",
            "Z",
            "0",
            "9",
            "Backspace",
            "Tab",
            "Enter",
            "Shift",
            "Ctrl",
            "Alt",
            "CapsLock",
            "Space",
            "PageUp",
            "PageDown",
            "End",
            "Home",
            "Left",
            "Up",
            "Right",
            "Down",
            "Insert",
            "Num0",
            "Num9",
            "F1",
            "F9",
            "F10",
            "F12",
            "Semicolon",
            "Equals",
            "Comma",
            "Minus",
            "Period",
            "Slash",
            "Grave",
            "LBracket",
            "Backslash",
            "RBracket",
            "Quote",
            "Mouse1",
            "Mouse2",
            "Mouse3",
            "Mouse4",
            "Mouse5",
            "WheelUp",
            "WheelDown",
        ] {
            let virtual_key = key_code(name).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(key_name(virtual_key), name);
        }
    }
}
