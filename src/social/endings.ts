// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

/** How long a notice that names no time of its own stays over the game, in milliseconds. */
export const NOTICE_MS = 4000

/** What ending a notice needs to know of it. */
export interface Notice {
  id: string | number
  duration?: number
}

/** Of `notices`, those without a clock in `running`, and after how many milliseconds each ends. */
export function withoutClock(notices: Notice[], running: ReadonlyMap<Notice["id"], unknown>) {
  return notices.filter(({ id, duration }) => duration !== Infinity && !running.has(id)).map(({ id, duration }) => ({ id, after: duration ?? NOTICE_MS }))
}
