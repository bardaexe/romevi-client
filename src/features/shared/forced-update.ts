// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, useRef } from "react"
import { checkUpdate, updateNow } from "@/api/updater"
import type { Snapshot } from "@/lib/types"
import { useStore } from "@/state/store"
import { nextStep } from "./update-step"

/** How often it is looked whether the updater needs a push. */
const LOOK_MS = 5 * 60 * 1000

/**
 * The launcher always runs its newest release: a newer one is installed as soon as it is found
 * (the update screen downloads it and restarts into it), once no game or job is running, so a
 * session is never cut off. Checked at start only (src-tauri/src/app/library.rs); whatever fails is
 * tried again here every 5 minutes, a few times. Linux opens the release's page instead (no
 * self-update), so there the sidebar card stays.
 */
export function useForcedUpdate() {
  const state = useStore((s) => s.snap?.updater.state)
  const tag = useStore((s) => s.snap?.updater.tag ?? null)
  const self = useStore((s) => !!s.snap?.updater.self_update)
  const busy = useStore((s) => isBusy(s.snap))
  // One ask per release and step: closing the update screen brings it back at the next step.
  const asked = useRef<string | null>(null)

  useEffect(() => {
    // The release is asked for again once a check finds it after a failure.
    if (state === "failed") asked.current = null
    if (!self || busy || !tag || (state !== "available" && state !== "downloaded")) return
    const key = `${tag}:${state}`
    if (asked.current === key) return
    asked.current = key
    void updateNow().catch(() => {
      asked.current = null
    })
  }, [state, tag, self, busy])

  useEffect(() => {
    let tried = 0
    const timer = window.setInterval(() => {
      const snap = useStore.getState().snap
      const step = snap && nextStep(snap.updater, isBusy(snap), tried, Date.now())
      if (step === "check") {
        tried += 1
        void checkUpdate().catch(() => undefined)
      }
      if (step === "install") void updateNow().catch(() => undefined)
    }, LOOK_MS)
    return () => window.clearInterval(timer)
  }, [])
}

function isBusy(snap: Snapshot | null | undefined): boolean {
  return !!snap && (snap.job.running || snap.updater.beside_a_game)
}
