// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The system actions in the mock: links and folders.

import type { Action } from "@/lib/types"
import { CHANGED, SKIP } from "./state"

/** The system actions, as the launcher answers them; SKIP for another area's action. */
export async function actSystem(action: Action): Promise<unknown> {
  switch (action.type) {
    case "open_link":
      window.open(action.url, "_blank", "noopener")
      break
    default:
      return SKIP
  }
  return CHANGED
}
