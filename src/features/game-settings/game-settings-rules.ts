// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { RuntimeOption } from "@/lib/types"

/**
 * Whether a row says "Applies the next time the game starts": only while the game runs with a
 * runtime that applies changes live, only for an option whose change waits for the next start,
 * and only when its value is not the one the game runs with. Where the game did not say what it
 * runs with, the options changed while it runs (`changed`) count.
 */
export function waitsForStart(option: Pick<RuntimeOption, "key" | "when" | "running" | "value">, running: boolean, live: boolean, changed: ReadonlySet<string>): boolean {
  if (!running || !live || option.when !== "start") return false
  if (option.running !== null) return option.running.toLowerCase() !== option.value.toLowerCase()
  return changed.has(option.key)
}
