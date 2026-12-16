// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { motion, useReducedMotion } from "motion/react"
import { formatNumber, t } from "@/i18n"
import type { JobProgress, ProgressPhase } from "@/lib/types"
import { cn } from "@/lib/utils"

/** A whole, in %: shares are rounded down to whole percents. */
const PERCENT = 100

/** Git's phases count objects, which mean nothing to a player: they are shown as a share. */
const AS_SHARE: readonly ProgressPhase[] = ["receiving", "resolving", "checking_out"]

/** How much of the stage is done, 0 to 1; null while its total is unknown. */
export function progressShare(progress: JobProgress | null | undefined): number | null {
  if (!progress?.total) return null
  return Math.min(1, Math.max(0, progress.done / progress.total))
}

/** "Building · 120 of 340" or "Downloading · 42%" in the current language; null when the job's tools said nothing. */
export function progressLabel(progress: JobProgress | null | undefined): string | null {
  if (!progress) return null
  const phase = t(`progress.phase.${progress.phase}`)
  const share = progressShare(progress)
  if (share !== null && progress.total) {
    if (AS_SHARE.includes(progress.phase)) return t("progress.percent", { phase, percent: formatNumber(Math.floor(share * PERCENT) / PERCENT, { style: "percent" }) })
    return t("progress.count", { phase, done: progress.done, total: progress.total })
  }
  return progress.done > 0 ? t("progress.counted", { phase, done: progress.done }) : phase
}

/**
 * A thin bar under a job: filled as far as the stage is when its total is known, a short
 * stripe moving across while it is not. `tone` "light" is for the inside of the main button.
 */
export function JobBar({ progress, tone = "accent", className }: { progress: JobProgress | null | undefined; tone?: "accent" | "light"; className?: string }) {
  const still = useReducedMotion()
  const share = progressShare(progress)
  const fill = tone === "light" ? "bg-white/70" : "bg-accent"
  return (
    <div
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={share === null ? undefined : 100}
      aria-valuenow={share === null ? undefined : Math.round(share * 100)}
      className={cn("h-1 overflow-hidden rounded-full", tone === "light" ? "bg-white/15" : "bg-fill-3", className)}
    >
      {share !== null ? (
        <div className={cn("h-full rounded-full transition-[width] duration-300 ease-out motion-reduce:transition-none", fill)} style={{ width: `${share * 100}%` }} />
      ) : still ? (
        <div className={cn("h-full w-full rounded-full opacity-50", fill)} />
      ) : (
        <motion.div className={cn("h-full w-1/3 rounded-full", fill)} animate={{ x: ["-100%", "300%"] }} transition={{ duration: 1.6, repeat: Infinity, ease: "easeInOut" }} />
      )}
    </div>
  )
}
