// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Snapshot } from "@/lib/types"

type Updater = Snapshot["updater"]

/** How often a check or a download that failed is tried again until the launcher's next start. */
export const MOST_TRIES = 6

/**
 * What the updater needs at a look: after a failed check or download, another check (it finds the
 * release again and downloads it), but not before the portal's own time and only [MOST_TRIES] times;
 * an update that is in but was not put in place, another try. Nothing else: a newer release is looked
 * for at the launcher's start only. `busy`: a game or a job runs; `tried`: the checks asked for here.
 */
export function nextStep(updater: Updater, busy: boolean, tried: number, now: number): "check" | "install" | null {
  if (updater.state === "failed") return tried >= MOST_TRIES || (updater.limited_until && updater.limited_until > now) ? null : "check"
  if (updater.state === "downloaded") return updater.self_update && !busy ? "install" : null
  return null
}
