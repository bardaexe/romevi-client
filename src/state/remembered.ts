// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// What the launcher remembered when this page started, for the account it is of alone.

import { lastRemembered } from "@/api/remembered"
import type { Remembered } from "@/lib/types"

let asked: Promise<Remembered | null> | null = null
let start: Remembered | null = null

/** What was remembered at the start, asked for once; null when the launcher does not say. */
export function rememberedStart(): Promise<Remembered | null> {
  asked ??= lastRemembered()
    .then((last) => (start = last))
    .catch(() => null)
  return asked
}

/** The part of the account `id`, once it is here; null for any other account. */
export function rememberedOf(id: string): Remembered | null {
  return id !== "" && start?.account?.id === id ? start : null
}

/** The account `id` is signed in now (none: nobody): what was remembered of another is gone for good. */
export function keepOnlyOf(id: string | undefined) {
  if (start && start.account?.id !== id) start = null
}
