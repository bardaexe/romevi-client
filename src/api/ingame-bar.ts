// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The in-game bar's own commands (main.rs ingame_bar_info, ingame_bar_do).

import { backend } from "./backend"
import type { BarInfo } from "./types/ingame-bar"

/** The bar's info from the launcher; in the browser mock, a game started 47 minutes ago (?view=ingame-bar). */
export async function barInfo(): Promise<BarInfo | null> {
  return (await backend()).ingameBarInfo()
}

/** The bar's two buttons (main.rs ingame_bar_do): bring the launcher back, or stop the game as the launcher's Stop does. */
export async function barDo(what: "launcher" | "stop"): Promise<void> {
  return (await backend()).ingameBarDo(what)
}
