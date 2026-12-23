// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, useRef } from "react"
import { closeOverlay, overlayShown } from "@/api/social-link"
import { useStore } from "@/state/store"

/** Whether the game's cover went up between two looks (null: nothing is known yet). */
export function wentUp(before: boolean | null, now: boolean | null): boolean {
  return before === false && now === true
}

/**
 * Closes the overlay when the game covers its screen for a switch of servers: the player sees where
 * they go. Opened again under the cover, it stays.
 */
export function useGiveWay() {
  const covered = useStore((s) => (s.snap ? !!s.snap.play?.covered : null))
  const before = useRef<boolean | null>(null)
  useEffect(() => {
    if (wentUp(before.current, covered) && overlayShown()) void closeOverlay()
    before.current = covered
  }, [covered])
}
