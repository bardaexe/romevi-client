// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Snapshot } from "@/lib/types"

type Updater = Snapshot["updater"]

/** A running launcher asks the portal for a newer release every this many looks (30 minutes). */
const LOOKS_PER_CHECK = 6

/**
 * What the updater needs at a look: after a failed check or download, another check (it finds the
 * release again and downloads it), but not before the portal's own time; an update that is in but
 * was not put in place, another try; else now and then a check. `busy`: a game or a job runs.
 */
export function nextStep(updater: Updater, busy: boolean, look: number, now: number): "check" | "install" | null {
  if (updater.state === "failed") return updater.limited_until && updater.limited_until > now ? null : "check"
  if (updater.state === "downloaded") return updater.self_update && !busy ? "install" : null
  if (updater.state === "idle" || updater.state === "current") return look % LOOKS_PER_CHECK === 0 ? "check" : null
  return null
}
