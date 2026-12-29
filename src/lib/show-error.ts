// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { toast } from "sonner"

/** How long the shortest notice stays, in milliseconds: long enough to look over at it. */
const SHORTEST_MS = 4000
/** Until the player has seen the notice and begins to read, in milliseconds. */
const NOTICED_MS = 2000
/** Reading time for each character, in milliseconds: an unhurried 15 characters a second. */
const PER_CHARACTER_MS = 65

/** How long a notice with `text` stays: until it can have been read, in milliseconds. */
export function readableFor(text: string): number {
  return Math.max(SHORTEST_MS, NOTICED_MS + text.length * PER_CHARACTER_MS)
}

/** Tells the player what went wrong, for as long as reading it takes. */
export function showError(text: string) {
  toast.error(text, { duration: readableFor(text) })
}
