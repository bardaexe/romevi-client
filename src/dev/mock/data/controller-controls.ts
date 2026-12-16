// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The controls VIctory reads from the keyboard, as src-tauri/src/controller_keys.rs lists them.
export const CONTROLLER_CONTROLS: { id: string; label: string; default_key: number }[] = [
  { id: "menu", label: "Menu", default_key: 0x1b }, { id: "view", label: "View", default_key: 0x09 },
  { id: "a", label: "A", default_key: 0x0d }, { id: "b", label: "B", default_key: 0x08 },
  { id: "x", label: "X", default_key: 0x58 }, { id: "y", label: "Y", default_key: 0x59 },
  { id: "up", label: "D-pad up", default_key: 0x26 }, { id: "down", label: "D-pad down", default_key: 0x28 },
  { id: "left", label: "D-pad left", default_key: 0x25 }, { id: "right", label: "D-pad right", default_key: 0x27 },
  { id: "left_shoulder", label: "Left shoulder", default_key: 0x51 }, { id: "right_shoulder", label: "Right shoulder", default_key: 0x45 },
  { id: "left_stick_click", label: "Left stick click", default_key: 0x46 }, { id: "right_stick_click", label: "Right stick click", default_key: 0x48 },
  { id: "left_stick_up", label: "Left stick up", default_key: 0x57 }, { id: "left_stick_left", label: "Left stick left", default_key: 0x41 },
  { id: "left_stick_down", label: "Left stick down", default_key: 0x53 }, { id: "left_stick_right", label: "Left stick right", default_key: 0x44 },
  { id: "right_stick_up", label: "Right stick up", default_key: 0x49 }, { id: "right_stick_left", label: "Right stick left", default_key: 0x4a },
  { id: "right_stick_down", label: "Right stick down", default_key: 0x4b }, { id: "right_stick_right", label: "Right stick right", default_key: 0x4c },
  { id: "left_trigger", label: "Left trigger", default_key: 0x5a }, { id: "right_trigger", label: "Right trigger", default_key: 0x43 },
]
