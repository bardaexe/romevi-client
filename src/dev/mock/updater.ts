// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's own update in the mock: ?update=available, fail or limited.

import type { Action, Snapshot } from "@/lib/types"
import { CHANGED, changed, params, SKIP } from "./state"

/** How often the mock download moves, in milliseconds. */
const DOWNLOAD_TICK_MS = 140
/** Ticks with no size yet, as before GitHub answers. */
const WAIT_TICKS = 8
/** Each tick downloads at least this many bytes, and up to this many more at random. */
const MIN_CHUNK_BYTES = 160_000
const EXTRA_CHUNK_BYTES = 360_000

// ?update=available offers a launcher update; ?update=fail makes its download fail halfway;
// ?update=limited shows GitHub limiting requests from the player's network (the check failed).
// ?view=updater&update=available shows the update screen (src/features/updater) on its own.
export const UPDATE_BYTES = 18_400_000
export const update = {
  state: (params.get("update") === "limited" ? "failed" : params.get("update") ? "available" : "current") as Snapshot["updater"]["state"],
  got: 0,
  limited: params.get("update") === "limited",
}
function mockDownload() {
  update.state = "downloading"
  update.got = 0
  // A moment with no size yet, as before GitHub answers, then the bytes.
  let wait = WAIT_TICKS
  const tick = setInterval(() => {
    if (wait-- > 0) return changed()
    update.got = Math.min(UPDATE_BYTES, update.got + MIN_CHUNK_BYTES + Math.random() * EXTRA_CHUNK_BYTES)
    if (params.get("update") === "fail" && update.got > UPDATE_BYTES / 2) {
      update.state = "failed"
      clearInterval(tick)
    } else if (update.got >= UPDATE_BYTES) {
      update.state = "downloaded"
      clearInterval(tick)
    }
    changed()
  }, DOWNLOAD_TICK_MS)
}

/** The updater actions, as the launcher answers them; SKIP for another area's action. */
export async function actUpdater(action: Action): Promise<unknown> {
  switch (action.type) {
    case "update_now":
      if (update.state === "available" || update.state === "failed") mockDownload()
      break
    case "check_update":
      update.state = "available"
      break
    case "download_update":
      mockDownload()
      break
    case "leave_update":
    case "restart_to_update":
      break
    default:
      return SKIP
  }
  return CHANGED
}
