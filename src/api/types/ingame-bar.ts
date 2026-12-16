// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The in-game bar: the small window over the game (src-tauri/src/ingame_bar.rs).

/** What the in-game bar shows (src-tauri/src/ingame_bar.rs `Info`); null once the game has ended. */
export interface BarInfo {
  name: string
  build: string | null
  /** When Play started the game, in milliseconds since 1970. */
  started_at: number
  stopping: boolean
  /** Ctrl+Shift+H works: no other program holds those keys. */
  hotkey: boolean
}
