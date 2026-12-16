// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's own update.
// Each function sends one of the launcher's actions (launcher/actions.rs) and answers what it answers.

import { act } from "./backend"


export function checkUpdate(): Promise<unknown> {
  return act({ type: "check_update" })
}

export function downloadUpdate(): Promise<unknown> {
  return act({ type: "download_update" })
}

export function restartToUpdate(): Promise<unknown> {
  return act({ type: "restart_to_update" })
}

/** Swaps the launcher's window for the update screen, which downloads the update and restarts. */
export function updateNow(): Promise<unknown> {
  return act({ type: "update_now" })
}

/** Leaves the update screen for the launcher's window; a download goes on. */
export function leaveUpdate(): Promise<unknown> {
  return act({ type: "leave_update" })
}
