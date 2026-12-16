// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's own update.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/updater.rs) and answers what it answers.

import { act } from "./backend"


export function checkUpdate(): Promise<null> {
  return act({ area: "updater", type: "check_update" })
}

export function downloadUpdate(): Promise<null> {
  return act({ area: "updater", type: "download_update" })
}

export function restartToUpdate(): Promise<null> {
  return act({ area: "updater", type: "restart_to_update" })
}

/** Swaps the launcher's window for the update screen, which downloads the update and restarts. */
export function updateNow(): Promise<null> {
  return act({ area: "updater", type: "update_now" })
}

/** Leaves the update screen for the launcher's window; a download goes on. */
export function leaveUpdate(): Promise<null> {
  return act({ area: "updater", type: "leave_update" })
}
