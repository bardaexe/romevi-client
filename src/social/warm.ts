// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The overlay's code beyond its first picture: loaded where it is needed, and quietly ahead, one file
// after another, once the first picture is on the screen. The overlay's engine has no
// requestIdleCallback, so each waits for a turn in which nothing else ran.

import { loadDialog } from "@/components/ui/dialog"
import { ENGLISH, getLocale } from "@/i18n"

export const loadGame = () => import("./game-tab")
export const loadSettings = () => import("./settings-tab")
export const loadProfile = () => import("./profile")
export const loadServerPage = () => import("@/features/servers/server-page")
const loadFaces = () => import("./fonts-more.css")

/** How long after the first picture the first of them loads, and the pause between two, in milliseconds. */
const FIRST_AFTER_MS = 1200
const PAUSE_MS = 200

/** Other languages are written with letters the first two faces have not. */
if (getLocale() !== ENGLISH) void loadFaces()

const pause = (ms: number) => new Promise((done) => setTimeout(done, ms))
let begun = false

/** Loads what the first picture did without. One that fails is loaded again when it is needed. */
export async function warm() {
  if (begun) return
  begun = true
  await pause(FIRST_AFTER_MS)
  for (const load of [loadFaces, loadSettings, loadGame, loadDialog, loadServerPage, loadProfile]) {
    await load().catch(() => undefined)
    await pause(PAUSE_MS)
  }
}
