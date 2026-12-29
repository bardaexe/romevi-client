// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

/** The controls the runtime reads (mnk_bindings.rs CONTROLS): key, default keys, one key only. */
export const CONTROLS: [string, string[], boolean?][] = [
  ["MoveUp", ["W"]], ["MoveDown", ["S"]], ["MoveLeft", ["A"]], ["MoveRight", ["D"]], ["Sprint", []],
  ["RT", ["Mouse1"]], ["LT", ["Mouse2"]], ["A", ["Shift", "Enter"]], ["B", ["R", "Backspace"]], ["X", ["Space", "X"]], ["Y", ["F"]],
  ["LB", ["Tab"]], ["RB", ["Q", "Mouse5"]], ["LS", ["Ctrl"]], ["RS", ["C", "Mouse3"]], ["Focus", ["CapsLock", "Mouse4"]],
  ["Menu", ["Esc"]], ["View", ["V"]], ["DpadUp", ["Up"]], ["DpadDown", ["Down"]], ["DpadLeft", ["Left"]], ["DpadRight", ["E", "Right"]],
  ["Handbrake", ["Space"], true], ["AircraftYawLeft", ["Q"], true], ["AircraftYawRight", ["E"], true], ["Headlights", ["H"], true],
  ["QuickThrow", ["G"], true], ["SwitchShoulder", ["X"], true], ["Dive", ["Ctrl"], true], ["VehicleAim", ["Mouse2"], true],
  ["RightStickMouse", ["Alt"], true], ["LookUp", ["I"]], ["LookDown", ["K"]], ["LookLeft", ["J"]], ["LookRight", ["L"]],
]

/** The mouse and keyboard options (mnk_bindings.rs OPTIONS) and their values in the runtime's default file. */
export const BINDING_OPTIONS: [string, string[] | number[] | null, string][] = [
  ["AimSensitivity", [0.0004, 0.0006, 0.0008, 0.001, 0.0012, 0.0015, 0.0018, 0.0022, 0.0026, 0.003, 0.004, 0.005, 0.006], "0.0015"],
  ["Sensitivity", [0.045, 0.075, 0.1, 0.135, 0.175, 0.22, 0.28, 0.35], "0.135"],
  ["InvertY", null, "off"],
  ["MenuMouse", null, "on"],
  ["NativeAim", null, "on"],
  ["SprintMode", ["tap", "holda", "click", "hold"], "tap"],
  ["KeyboardDriving", null, "on"],
  ["VehicleAutoCenter", ["auto", "off", "on"], "auto"],
  ["NativeActions", null, "on"],
  ["WheelWeaponSwitch", null, "on"],
  ["Prompts", ["auto", "keys", "xbox", "playstation"], "auto"],
]

/** The controls and options only newer builds read (bindings_newer.rs). */
export const NEWER_CONTROLS: typeof CONTROLS = [
  ["Horn", ["N"]], ["AircraftPitchForward", ["Shift"], true], ["AircraftPitchBack", ["Ctrl"], true], ["AircraftRollLeft", [], true],
  ["AircraftRollRight", [], true], ["AircraftFire", [], true], ["AircraftGear", ["G"], true],
]
export const NEWER_BINDING_OPTIONS: typeof BINDING_OPTIONS = [
  ["AutoPadLayout", null, "on"],
  ["GasRiseMs", [0, 300, 500, 700, 1000, 1500], "0"],
  ["AircraftBumperYaw", null, "off"],
  ["AircraftTenkeyless", null, "off"],
]
