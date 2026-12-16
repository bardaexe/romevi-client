// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

/** Milliseconds in a minute. */
const MS_PER_MINUTE = 60_000
/** Minutes in an hour. */
const MINUTES_PER_HOUR = 60

/** How long the game has run, as the bar says it: under a minute, minutes, then hours and minutes. */
export type Played = { kind: "justStarted" } | { kind: "minutes"; minutes: number } | { kind: "hours"; hours: number; minutes: number }

export function playedFor(startedAt: number, now: number): Played {
  const minutes = Math.floor(Math.max(0, now - startedAt) / MS_PER_MINUTE)
  if (minutes < 1) return { kind: "justStarted" }
  if (minutes < MINUTES_PER_HOUR) return { kind: "minutes", minutes }
  return { kind: "hours", hours: Math.floor(minutes / MINUTES_PER_HOUR), minutes: minutes % MINUTES_PER_HOUR }
}
