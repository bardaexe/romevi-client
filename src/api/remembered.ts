// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// What the launcher remembers from before (src-tauri/src/online/remembered/): shown at once, while the
// same is asked for again.

import { backend } from "./backend"
import type { Remembered } from "./types/social"

/** The last known account, friends, conversations, tickets, own profile and servers. Asks the portal nothing. */
export async function lastRemembered(): Promise<Remembered> {
  return (await backend()).remembered()
}
