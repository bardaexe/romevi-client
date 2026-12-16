// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { create } from "zustand"
import { useStore } from "@/state/store"

/** Milliseconds in a minute. */
const MS_PER_MINUTE = 60_000
/** Minutes in an hour. */
const MINUTES_PER_HOUR = 60
/** Minutes in a day. */
const MINUTES_PER_DAY = 1440
/** Under this many hours online, the time is said in hours; then in days. */
const MOST_HOURS = 48

/** The server whose page Servers shows (null: the list). The friends list opens one too. */
interface OpenServer {
  id: string | null
  show(id: string): void
  close(): void
}

export const useOpenServer = create<OpenServer>((set) => ({
  id: null,
  show: (id) => {
    set({ id })
    useStore.getState().setView("servers")
  },
  close: () => set({ id: null }),
}))

/** How long a server has been online, the window's way ("3 hours"): no "ago", as the portal shows it. */
export function onlineFor(since: string | null, locale: string, now = Date.now()): string | null {
  if (!since) return null
  const start = Date.parse(since)
  if (Number.isNaN(start)) return null
  const minutes = Math.max(0, Math.floor((now - start) / MS_PER_MINUTE))
  const [value, unit] = minutes < MINUTES_PER_HOUR ? [Math.max(1, minutes), "minute"] : minutes < MOST_HOURS * MINUTES_PER_HOUR ? [Math.floor(minutes / MINUTES_PER_HOUR), "hour"] : [Math.floor(minutes / MINUTES_PER_DAY), "day"]
  return new Intl.NumberFormat(locale, { style: "unit", unit, unitDisplay: "long" }).format(value)
}
