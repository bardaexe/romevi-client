// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

// The in-game bar in the browser mock (?view=ingame-bar, src/features/overlay): a game started
// 47 minutes ago. ?hotkey=0 shows the tooltip for Ctrl+Shift+H held by another program; Stop
// says "Stopping…" until the page is reloaded.
import type { BarInfo } from "@/features/overlay/bar"

const params = new URLSearchParams(typeof location === "undefined" ? "" : location.search)
const startedAt = Date.now() - 47 * 60_000
let stopping = false

export function mockBarInfo(): BarInfo | null {
  return { name: "AvatarManz", build: "4f9c2e1", started_at: startedAt, stopping, hotkey: params.get("hotkey") !== "0" }
}

export function mockBarDo(what: "launcher" | "stop"): void {
  if (what === "stop") stopping = true
}
