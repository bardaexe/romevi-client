// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { toast } from "sonner"
import { showError } from "@/lib/show-error"
import { useStore } from "./store"

let queued = false
let inFlight = false
let again = false
/**
 * Asks for a new snapshot on the next frame, once however many changes came in. One is asked
 * at a time: while the launcher is slow to answer (a drive that stopped responding), changes
 * wait for that answer and then ask once more, so requests do not pile up or land out of order.
 */
export function scheduleRefresh() {
  if (inFlight) {
    again = true
    return
  }
  if (queued) return
  queued = true
  requestAnimationFrame(() => {
    queued = false
    inFlight = true
    void useStore
      .getState()
      .refresh()
      .catch(() => {})
      .finally(() => {
        inFlight = false
        if (again) {
          again = false
          scheduleRefresh()
        }
      })
  })
}

/**
 * Waits for an action sent through src/api (`run(installProject(repo))`); a refusal shows as a
 * toast and comes back as undefined. Either way the window asks for a new snapshot.
 */
export async function run<T>(call: Promise<T>, success?: string): Promise<T | undefined> {
  try {
    const value = await call
    if (success) toast.success(success)
    scheduleRefresh()
    return value
  } catch (error) {
    showError(String(error))
    scheduleRefresh()
    return undefined
  }
}
