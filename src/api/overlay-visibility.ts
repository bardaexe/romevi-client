// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The overlay's page stays loaded while the overlay is closed, for the game's whole run, and its engine
// calls it visible all the time. So the page is told what a hidden browser tab is told: what polls
// stops, what is old is asked for once when it opens again, and a message that comes meanwhile is not
// marked read.

import { onOverlayShown, overlayShown } from "./social-link"

/** Makes `page` hidden while `shown` says so; returns the way to stop. */
export function hideWhileClosed(page: Document, shown = overlayShown, onShown = onOverlayShown): () => void {
  Object.defineProperty(page, "visibilityState", { configurable: true, get: () => (shown() ? "visible" : "hidden") })
  Object.defineProperty(page, "hidden", { configurable: true, get: () => !shown() })
  let was = shown()
  return onShown(() => {
    // It is told of a new shape too.
    if (shown() === was) return
    was = shown()
    page.dispatchEvent(new Event("visibilitychange", { bubbles: true }))
  })
}
