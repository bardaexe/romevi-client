// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

// The in-game bar over the running game (src/features/overlay, src-tauri/src/ingame_bar.rs).
export default {
  /** The bar itself (src/features/overlay/ingame-bar.tsx). */
  bar: {
    label: "In-game bar",
    /** How long the game has run. */
    justStarted: "Just started",
    minutes: "{minutes} min",
    hours: "{hours} h {minutes} min",
    showLauncher: "Show launcher",
    stop: "Stop",
    stopping: "Stopping…",
    /** The bar's tooltip. */
    hint: "Ctrl+Shift+H hides or shows this bar.",
    hintNoKey: "Another program is using Ctrl+Shift+H, so this bar can't be hidden with it now.",
  },
  /** Its row in Settings › Shaders and launch. */
  settings: {
    label: "In-game bar",
    hint: "A thin bar at the top of the screen while you play: the build, the time played, Show launcher and Stop. It shows only while the game is in front, and Ctrl+Shift+H hides it.",
  },
  /** Its row in Settings › Shaders and launch, beside the bar's (src/features/overlay/quit-hotkey-row.tsx, src-tauri/src/quit_hotkey.rs). */
  quitKey: {
    label: "Quit hotkey",
    hint: "Pressed in the game, these keys close it the way Stop does, so the shaders it compiled are kept and the next start is quicker. Click, then press the keys: Esc keeps the ones you have, Backspace turns it off.",
    /** The button while it waits for keys. */
    press: "Press the keys…",
    /** A letter, digit, Space or Enter was pressed alone. */
    addModifier: "Add Ctrl or Alt…",
    off: "Off",
    /** Back to Alt+F4. */
    reset: "Default",
    /** The modifier keys' names on the button. */
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
  },
} as const
