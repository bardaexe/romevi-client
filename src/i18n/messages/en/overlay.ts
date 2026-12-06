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
} as const
