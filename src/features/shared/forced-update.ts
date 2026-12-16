// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, useRef } from "react"
import { checkUpdate, updateNow } from "@/api/updater"
import { useStore } from "@/state/store"

/** How often a running launcher asks the portal for a newer release. */
const RECHECK_MS = 30 * 60 * 1000

/**
 * The launcher always runs its newest release: a newer one is installed as soon as it is found
 * (the update screen downloads it and restarts into it), once no game or job is running, so a
 * session is never cut off. Checked at start (src-tauri/src/app/auto_check.rs) and every 30 minutes here. Linux opens
 * the release's page instead (no self-update), so there the sidebar card stays.
 */
export function useForcedUpdate() {
  const state = useStore((s) => s.snap?.updater.state)
  const tag = useStore((s) => s.snap?.updater.tag ?? null)
  const self = useStore((s) => !!s.snap?.updater.self_update)
  const busy = useStore((s) => !!s.snap?.job.running)
  // One ask per release and step: closing the update screen brings it back at the next step.
  const asked = useRef<string | null>(null)

  useEffect(() => {
    if (!self || busy || !tag || (state !== "available" && state !== "downloaded")) return
    const key = `${tag}:${state}`
    if (asked.current === key) return
    asked.current = key
    void updateNow().catch(() => {
      asked.current = null
    })
  }, [state, tag, self, busy])

  useEffect(() => {
    const timer = window.setInterval(() => {
      const updater = useStore.getState().snap?.updater
      if (!updater || ["checking", "available", "downloading", "downloaded"].includes(updater.state)) return
      void checkUpdate().catch(() => undefined)
    }, RECHECK_MS)
    return () => window.clearInterval(timer)
  }, [])
}
