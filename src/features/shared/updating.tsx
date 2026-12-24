// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, useState } from "react"
import { intlLocale, useT } from "@/i18n"
import { cn } from "@/lib/utils"

/** Numbers and states from longer ago than this are not shown as if they were of now, in milliseconds. */
const CURRENT_FOR_MS = 45_000
/** How often a shown page looks whether they became old, in milliseconds. */
const LOOK_MS = 5_000

/** Whether what was so at `at` (milliseconds since 1970; null: nothing is there) is old at `now`. A time to come is no better known. */
export function isOld(at: number | null, now = Date.now()): boolean {
  return at !== null && (now - at > CURRENT_FOR_MS || at > now)
}

/** `isOld`, looked at again as time goes by. */
export function useOld(at: number | null): boolean {
  const [, look] = useState(0)
  useEffect(() => {
    const timer = setInterval(() => look((count) => count + 1), LOOK_MS)
    return () => clearInterval(timer)
  }, [])
  return isOld(at)
}

/** The time of day, with the day when it was another. */
function when(at: number, now = new Date()): string {
  const date = new Date(at)
  const today = date.toDateString() === now.toDateString()
  return new Intl.DateTimeFormat(intlLocale(), today ? { timeStyle: "short" } : { dateStyle: "short", timeStyle: "short" }).format(date)
}

/**
 * The small sign beside data from before: "Updating" while it is asked for, else the time it is
 * from. Draws nothing while the data is current.
 */
export function Updating({ at, busy, className }: { at: number | null; busy: boolean; className?: string }) {
  const t = useT()
  const old = useOld(at)
  if (!old || at === null) return null
  return (
    <span role="status" title={t("common.asOf", { time: when(at) })} className={cn("text-caption whitespace-nowrap text-fg-4", className)}>
      {busy ? t("common.updating") : t("common.asOf", { time: when(at) })}
    </span>
  )
}
