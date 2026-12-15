// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { formatNumber, intlLocale, t } from "@/i18n"
import type { SessionRecord } from "@/lib/types"

/** A number with one decimal at most, the language's way. */
export const num1 = (value: number) => formatNumber(value, { maximumFractionDigits: 1 })

export const fps = (value: number) => t("bench.unit.fps", { value: num1(value) })
export const gb = (value: number) => t("bench.unit.gb", { value: num1(value) })
export const percent = (share: number) => t("bench.unit.percent", { value: formatNumber(Math.round(share * 100)) })

/** Seconds as "45 s", "12 min" or "2 h 5 min". */
export function duration(seconds: number): string {
  if (seconds < 60) return t("bench.unit.seconds", { value: formatNumber(Math.round(seconds)) })
  const minutes = Math.round(seconds / 60)
  if (minutes < 60) return t("bench.unit.minutes", { value: formatNumber(minutes) })
  return t("bench.unit.hoursMinutes", { hours: formatNumber(Math.floor(minutes / 60)), minutes: formatNumber(minutes % 60) })
}

/** "git:3f9c2e1…" as "3f9c2e1"; "zip:ab12…" as "ZIP ab12cd3". */
export function buildShort(build: string): string | null {
  const [kind, hash] = build.split(":")
  if (!hash) return null
  // i18n-ignore: a fingerprint's kind, not a word
  return kind === "zip" ? `ZIP ${hash.slice(0, 7)}` : hash.slice(0, 7)
}

/** When a session started, in the language's short date and time. */
export function sessionWhen(at: number): string {
  return new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(at * 1000))
}

/** The pipeline cache's share of pipelines loaded rather than made; null when the build said neither. */
export function cacheHitRate(s: SessionRecord): number | null {
  if (!s.tel) return null
  const { pmade, ploaded } = s.tel
  if (pmade == null || ploaded == null || pmade + ploaded === 0) return null
  return ploaded / (pmade + ploaded)
}

/** The band names, highest first, in play_stats.rs BANDS order. */
export const BANDS = ["b60", "b30", "b20", "b10", "b5", "b0"] as const
