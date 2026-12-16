// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! PS4 and PS5 HID reports, read into an Xbox pad and written for rumble. No system calls:
//! the same on every system, so the tests run everywhere.

/// Sony's USB vendor id.
pub const SONY: u16 = 0x054C;

/// Which pad a HID device is, from its product id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    /// DualSense and DualSense Edge (PS5).
    DualSense,
    /// DualShock 4, both versions, and Sony's wireless adapter (PS4).
    DualShock4,
}

impl Model {
    pub fn from_product(product: u16) -> Option<Model> {
        match product {
            0x0CE6 | 0x0DF2 => Some(Model::DualSense),
            0x05C4 | 0x09CC | 0x0BA0 => Some(Model::DualShock4),
            _ => None,
        }
    }

    /// The feature report that switches a Bluetooth pad from its short report to the full
    /// one (with analog triggers and the rumble channel), and its length with the id.
    pub fn full_report_feature(self) -> (u8, usize) {
        match self {
            Model::DualSense => (0x05, 41),
            Model::DualShock4 => (0x02, 37),
        }
    }
}

// XInput's button bits (XINPUT_GAMEPAD_*). Guide is only reported by the ordinal-100 call.
pub const DPAD_UP: u16 = 0x0001;
pub const DPAD_DOWN: u16 = 0x0002;
pub const DPAD_LEFT: u16 = 0x0004;
pub const DPAD_RIGHT: u16 = 0x0008;
pub const START: u16 = 0x0010;
pub const BACK: u16 = 0x0020;
pub const LEFT_THUMB: u16 = 0x0040;
pub const RIGHT_THUMB: u16 = 0x0080;
pub const LEFT_SHOULDER: u16 = 0x0100;
pub const RIGHT_SHOULDER: u16 = 0x0200;
pub const GUIDE: u16 = 0x0400;
pub const A: u16 = 0x1000;
pub const B: u16 = 0x2000;
pub const X: u16 = 0x4000;
pub const Y: u16 = 0x8000;

/// One reading in XInput's own units (XINPUT_GAMEPAD).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

/// The D-pad hat (low nibble of the first button byte): 0 up, clockwise in eighths,
/// 8 and above centred.
fn hat(value: u8) -> u16 {
    match value & 0x0F {
        0 => DPAD_UP,
        1 => DPAD_UP | DPAD_RIGHT,
        2 => DPAD_RIGHT,
        3 => DPAD_RIGHT | DPAD_DOWN,
        4 => DPAD_DOWN,
        5 => DPAD_DOWN | DPAD_LEFT,
        6 => DPAD_LEFT,
        7 => DPAD_LEFT | DPAD_UP,
        _ => 0,
    }
}

/// The three button bytes, the same on both pads: (byte, bit, Xbox button).
/// Cross is A and circle B, as Sony's pads are laid out like Xbox's; the touchpad click is
/// View like Create/Share, and the PS button is Guide.
const BUTTONS: [(usize, u8, u16); 12] = [
    (0, 0x10, X), // square
    (0, 0x20, A), // cross
    (0, 0x40, B), // circle
    (0, 0x80, Y), // triangle
    (1, 0x01, LEFT_SHOULDER),
    (1, 0x02, RIGHT_SHOULDER),
    (1, 0x10, BACK),  // Share / Create
    (1, 0x20, START), // Options
    (1, 0x40, LEFT_THUMB),
    (1, 0x80, RIGHT_THUMB),
    (2, 0x01, GUIDE), // PS
    (2, 0x02, BACK),  // touchpad click
];

/// What a stick byte is multiplied by to span XInput's 16 bits (255 * 257 = 65535).
const BYTE_TO_AXIS: i32 = 257;
/// The middle of that span, taken off to centre it on 0.
const AXIS_CENTRE: i32 = 32768;

/// 0 to 255 with 128 centred to XInput's -32768 to 32767. Down is positive on Sony's pads
/// and negative in XInput, hence `flip` for the Y axes.
fn axis(value: u8, flip: bool) -> i16 {
    let centred = i32::from(value) * BYTE_TO_AXIS - AXIS_CENTRE;
    let signed = if flip { -centred - 1 } else { centred };
    signed.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

/// The pad in one input report (its first byte the report id), `None` for a report of
/// another kind or one too short. `usb` is how the pad is connected.
pub fn parse(report: &[u8], model: Model, usb: bool) -> Option<Pad> {
    // Offsets of the sticks (LX LY RX RY), the triggers (L2 R2) and the three button bytes.
    let (sticks, triggers, buttons) = match (report.first()?, model, usb) {
        // DualSense over USB: its full report.
        (0x01, Model::DualSense, true) => (1, 5, 8),
        // DualSense over Bluetooth, full report.
        (0x31, Model::DualSense, false) => (2, 6, 9),
        // DualShock 4 over Bluetooth, full report.
        (0x11, Model::DualShock4, false) => (3, 10, 7),
        // DualShock 4 over USB, and either pad's short Bluetooth report.
        (0x01, _, _) => (1, 8, 5),
        _ => return None,
    };
    let needed = (sticks + 4).max(triggers + 2).max(buttons + 3);
    if report.len() < needed {
        return None;
    }
    let bytes = &report[buttons..buttons + 3];
    let mut pressed = hat(bytes[0]);
    for (byte, bit, button) in BUTTONS {
        if bytes[byte] & bit != 0 {
            pressed |= button;
        }
    }
    Some(Pad {
        buttons: pressed,
        left_trigger: report[triggers],
        right_trigger: report[triggers + 1],
        thumb_lx: axis(report[sticks], false),
        thumb_ly: axis(report[sticks + 1], true),
        thumb_rx: axis(report[sticks + 2], false),
        thumb_ry: axis(report[sticks + 3], true),
    })
}

/// CRC-32 (IEEE), as Bluetooth output reports carry it.
pub fn crc32(parts: &[&[u8]]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for part in parts {
        for &byte in *part {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
    }
    !crc
}

/// The length of the CRC-32 at the end of a Bluetooth output report, in bytes.
const CRC_LEN: usize = 4;
/// The HID output header the CRC of a Bluetooth output report starts with.
const BLUETOOTH_OUTPUT_HEADER: u8 = 0xA2;
/// The length of the DualShock 4's USB output report, with its id.
const DUALSHOCK4_USB_OUTPUT_LEN: usize = 32;
/// The length of the DualSense's USB output report, with its id.
const DUALSENSE_USB_OUTPUT_LEN: usize = 48;
/// The length of either pad's Bluetooth output report, with its id and CRC.
const BLUETOOTH_OUTPUT_LEN: usize = 78;
/// The DualSense's Bluetooth reports count in the high nibble, 0 to 15.
const SEQUENCE_MASK: u8 = 0x0F;
/// Where the DualSense's third flag byte is, counted from the common block's start.
const DUALSENSE_THIRD_FLAG: usize = 38;

/// Seals a Bluetooth output report: CRC-32 over 0xA2 (the HID output header) and all but
/// the last four bytes, written into those four.
fn seal(report: &mut [u8]) {
    let end = report.len() - CRC_LEN;
    let crc = crc32(&[&[BLUETOOTH_OUTPUT_HEADER], &report[..end]]);
    report[end..].copy_from_slice(&crc.to_le_bytes());
}

/// The output report that sets the rumble motors: `strong` is the left, low-frequency
/// motor (XInput's wLeftMotorSpeed), `weak` the right one, both 0-255. `seq` counts the
/// DualSense's Bluetooth reports (0-15).
pub fn rumble_report(model: Model, usb: bool, strong: u8, weak: u8, seq: u8) -> Vec<u8> {
    match (model, usb) {
        (Model::DualShock4, true) => {
            let mut output = vec![0u8; DUALSHOCK4_USB_OUTPUT_LEN];
            output[0] = 0x05;
            output[1] = 0x01; // rumble only: the light bar keeps its colour
            output[4] = weak;
            output[5] = strong;
            output
        }
        (Model::DualShock4, false) => {
            let mut output = vec![0u8; BLUETOOTH_OUTPUT_LEN];
            output[0] = 0x11;
            output[1] = 0xC0; // HID report with CRC
            output[3] = 0x01;
            output[6] = weak;
            output[7] = strong;
            seal(&mut output);
            output
        }
        (Model::DualSense, usb) => {
            // The common block: two flag bytes, the two motors, and a third flag byte at 38.
            let (mut output, common) = if usb {
                (vec![0u8; DUALSENSE_USB_OUTPUT_LEN], 1)
            } else {
                let mut output = vec![0u8; BLUETOOTH_OUTPUT_LEN];
                output[1] = (seq & SEQUENCE_MASK) << 4;
                output[2] = 0x10;
                (output, 3)
            };
            output[0] = if usb { 0x02 } else { 0x31 };
            // Compatible vibration and haptics select (older firmware); the third flag's
            // compatible vibration 2 for firmware 2.24 and later.
            output[common] = 0x03;
            output[common + 2] = weak;
            output[common + 3] = strong;
            output[common + DUALSENSE_THIRD_FLAG] = 0x04;
            if !usb {
                seal(&mut output);
            }
            output
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_come_from_the_product_id() {
        assert_eq!(Model::from_product(0x0CE6), Some(Model::DualSense));
        assert_eq!(Model::from_product(0x0DF2), Some(Model::DualSense));
        assert_eq!(Model::from_product(0x05C4), Some(Model::DualShock4));
        assert_eq!(Model::from_product(0x09CC), Some(Model::DualShock4));
        assert_eq!(Model::from_product(0x1234), None);
    }

    #[test]
    fn axes_are_centred_and_y_points_up() {
        assert_eq!(axis(0, false), i16::MIN);
        assert_eq!(axis(255, false), i16::MAX);
        assert_eq!(axis(0, true), i16::MAX);
        assert_eq!(axis(255, true), i16::MIN);
        assert!(axis(128, false).abs() < 300);
        assert!(axis(128, true).abs() < 300);
    }

    fn idle(len: usize) -> Vec<u8> {
        let mut r = vec![0u8; len];
        r[0] = 0x01;
        r
    }

    #[test]
    fn dualsense_usb_report() {
        let mut r = idle(64);
        r[1..5].copy_from_slice(&[128, 0, 255, 128]);
        r[5] = 200; // L2
        r[6] = 10; // R2
        r[8] = 0x20 | 0x02; // cross, D-pad right
        r[9] = 0x20 | 0x01; // Options, L1
        r[10] = 0x01; // PS
        let pad = parse(&r, Model::DualSense, true).unwrap();
        assert_eq!(pad.buttons, A | DPAD_RIGHT | START | LEFT_SHOULDER | GUIDE);
        assert_eq!((pad.left_trigger, pad.right_trigger), (200, 10));
        assert_eq!(pad.thumb_ly, i16::MAX);
        assert_eq!(pad.thumb_rx, i16::MAX);
    }

    #[test]
    fn dualsense_bluetooth_full_report() {
        let mut r = vec![0u8; 78];
        r[0] = 0x31;
        r[2..6].copy_from_slice(&[128, 128, 128, 255]);
        r[6] = 255;
        r[9] = 0x80 | 0x08; // triangle, centred hat
        let pad = parse(&r, Model::DualSense, false).unwrap();
        assert_eq!(pad.buttons, Y);
        assert_eq!(pad.left_trigger, 255);
        assert_eq!(pad.thumb_ry, i16::MIN);
    }

    #[test]
    fn dualshock4_usb_and_short_bluetooth_reports() {
        let mut r = idle(64);
        r[1..5].copy_from_slice(&[0, 128, 128, 128]);
        r[5] = 0x40 | 0x08; // circle
        r[6] = 0x80; // R3
        r[7] = 0x02; // touchpad click
        r[8] = 5;
        r[9] = 250;
        for usb in [true, false] {
            let pad = parse(&r, Model::DualShock4, usb).unwrap();
            assert_eq!(pad.buttons, B | RIGHT_THUMB | BACK);
            assert_eq!((pad.left_trigger, pad.right_trigger), (5, 250));
            assert_eq!(pad.thumb_lx, i16::MIN);
        }
        // The DualSense's short Bluetooth report has the same layout.
        assert!(parse(&r, Model::DualSense, false).is_some());
    }

    #[test]
    fn dualshock4_bluetooth_full_report() {
        let mut r = vec![0u8; 78];
        r[0] = 0x11;
        r[3..7].copy_from_slice(&[128, 128, 128, 128]);
        r[7] = 0x10 | 0x06; // square, D-pad left
        r[10] = 77;
        let pad = parse(&r, Model::DualShock4, false).unwrap();
        assert_eq!(pad.buttons, X | DPAD_LEFT);
        assert_eq!(pad.left_trigger, 77);
    }

    #[test]
    fn other_and_short_reports_are_skipped() {
        assert_eq!(parse(&[], Model::DualSense, true), None);
        assert_eq!(parse(&[0x01, 1, 2], Model::DualSense, true), None);
        assert_eq!(parse(&[0x05; 64], Model::DualShock4, true), None);
        assert_eq!(parse(&[0x31; 78], Model::DualSense, true), None);
    }

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(&[b"123456789"]), 0xCBF4_3926);
        assert_eq!(crc32(&[b"1234", b"56789"]), 0xCBF4_3926);
    }

    #[test]
    fn rumble_reports_carry_the_motors() {
        let r = rumble_report(Model::DualShock4, true, 200, 50, 0);
        assert_eq!((r.len(), r[0], r[4], r[5]), (32, 0x05, 50, 200));
        let r = rumble_report(Model::DualSense, true, 200, 50, 0);
        assert_eq!(
            (r.len(), r[0], r[3], r[4], r[39]),
            (48, 0x02, 50, 200, 0x04)
        );
        for (model, id) in [(Model::DualSense, 0x31), (Model::DualShock4, 0x11)] {
            let r = rumble_report(model, false, 9, 8, 3);
            assert_eq!((r.len(), r[0]), (78, id));
            let crc = crc32(&[&[0xA2], &r[..74]]);
            assert_eq!(r[74..], crc.to_le_bytes());
        }
    }
}
