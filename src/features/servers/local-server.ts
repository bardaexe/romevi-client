// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect } from "react"
import { create } from "zustand"
import { localServer } from "@/api/servers"
import type { LocalServer } from "@/lib/types"

/** How often Servers looks for a server on this PC while it shows. */
export const LOCAL_POLL_MS = 3_000

/**
 * The ROME VI server running on this PC (romevi/local.rs), for Servers' "On this PC" entry. The
 * launcher looks at 127.0.0.1:46060 with a short timeout, off the window's thread; null when
 * nothing answers there, or not as a ROME VI server that takes accounts.
 */
interface LocalServerState {
  server: LocalServer | null
  probe(): Promise<void>
}

let probing: Promise<void> | null = null

export const useLocalServer = create<LocalServerState>((set) => ({
  server: null,
  probe: () => {
    // One look at a time: a timer and a window opening at once look once.
    probing ??= localServer()
      .then((server) => set({ server }))
      .catch(() => set({ server: null }))
      .finally(() => {
        probing = null
      })
    return probing
  },
}))

/** Looks now, then every `every` ms while the window is visible; returns the way to stop. */
export function watchLocalServer(probe: () => Promise<void>, every = LOCAL_POLL_MS): () => void {
  void probe()
  const timer = setInterval(() => {
    if (typeof document === "undefined" || document.visibilityState === "visible") void probe()
  }, every)
  return () => clearInterval(timer)
}

/** While Servers shows: keeps the entry current, so it comes and goes with the server. */
export function useLocalServerPolling() {
  const probe = useLocalServer((s) => s.probe)
  useEffect(() => watchLocalServer(probe), [probe])
}
