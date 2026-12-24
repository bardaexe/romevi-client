// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, useLayoutEffect, useSyncExternalStore } from "react"
import { onOverlayShown, overlayCompact, overlayHasCompact, setOverlayCompact } from "@/api/social-link"
import { setSettings } from "@/api/settings"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/** The panel's part of the page's look (overlay.css), on <html>. */
const PANEL = "panel"

/**
 * The overlay's two shapes: over the whole screen, or a panel that hangs from the top with the game
 * clear around it. The program and the game give the panel its size and move it; the page fills what
 * it is given. The launcher keeps which one the player chose (src-tauri/src/settings/overlay.rs).
 */
export function useCompact() {
  const compact = useSyncExternalStore(onOverlayShown, overlayCompact)
  const able = useSyncExternalStore(onOverlayShown, overlayHasCompact)
  return { compact, able }
}

/** Follows the launcher's setting, also when its window changes it, and puts the shape on <html>. */
export function useSavedShape(shown: boolean) {
  const saved = useStore((s) => s.snap?.settings.overlay.compact)
  const { compact } = useCompact()
  useEffect(() => {
    if (saved !== undefined && saved !== overlayCompact()) void setOverlayCompact(saved)
  }, [saved])
  // Before the first picture: the panel's sides are narrower.
  useLayoutEffect(() => {
    // Closed, its notices are drawn over the whole screen in either shape.
    document.documentElement.toggleAttribute(`data-${PANEL}`, compact && shown)
  }, [compact, shown])
}

/** From one shape to the other, at once; the launcher keeps it for the next time. */
export function switchShape() {
  const compact = !overlayCompact()
  void setOverlayCompact(compact)
  const overlay = useStore.getState().snap?.settings.overlay
  if (overlay) void run(setSettings({ overlay: { ...overlay, compact } }))
}
