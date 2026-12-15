// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! ROME VI's pad bridge: an `xinput1_4.dll` that a project's program loads from its own
//! folder instead of the system's. Xbox pads go straight to the system's XInput; PS4 and
//! PS5 pads (DualShock 4, DualSense, DualSense Edge, over USB or Bluetooth) are read from
//! HID and given to the game in the XInput slots no Xbox pad uses, with their rumble.
//! No driver, no Steam Input or DS4Windows: it lives only beside the program the launcher
//! starts, and the launcher puts it back there at every Play.

pub mod report;

/// Found in the file by the launcher, which only replaces or removes a DLL that has it.
#[used]
#[no_mangle]
pub static ROMEVI_PAD_BRIDGE: [u8; 20] = *b"ROMEVI-PAD-BRIDGE/1\0";

#[cfg(windows)]
mod bridge;
