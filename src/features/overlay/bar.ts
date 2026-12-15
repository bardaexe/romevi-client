// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { inTauri } from "@/lib/api"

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

/** How long the game has run, as the bar says it: under a minute, minutes, then hours and minutes. */
export type Played = { kind: "justStarted" } | { kind: "minutes"; minutes: number } | { kind: "hours"; hours: number; minutes: number }

export function playedFor(startedAt: number, now: number): Played {
  const minutes = Math.floor(Math.max(0, now - startedAt) / 60_000)
  if (minutes < 1) return { kind: "justStarted" }
  if (minutes < 60) return { kind: "minutes", minutes }
  return { kind: "hours", hours: Math.floor(minutes / 60), minutes: minutes % 60 }
}

/** The bar's info from the launcher; in the browser mock, a game started 47 minutes ago (?view=ingame-bar). */
export async function barInfo(): Promise<BarInfo | null> {
  if (!inTauri) return (await import("@/dev/mock-overlay")).mockBarInfo()
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<BarInfo | null>("ingame_bar_info")
}

/** The bar's two buttons (main.rs ingame_bar_do): bring the launcher back, or stop the game as the launcher's Stop does. */
export async function barDo(what: "launcher" | "stop"): Promise<void> {
  if (!inTauri) return (await import("@/dev/mock-overlay")).mockBarDo(what)
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("ingame_bar_do", { what })
}
