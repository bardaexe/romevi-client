// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

/** How long the game has run, as the bar says it: under a minute, minutes, then hours and minutes. */
export type Played = { kind: "justStarted" } | { kind: "minutes"; minutes: number } | { kind: "hours"; hours: number; minutes: number }

export function playedFor(startedAt: number, now: number): Played {
  const minutes = Math.floor(Math.max(0, now - startedAt) / 60_000)
  if (minutes < 1) return { kind: "justStarted" }
  if (minutes < 60) return { kind: "minutes", minutes }
  return { kind: "hours", hours: Math.floor(minutes / 60), minutes: minutes % 60 }
}
