// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's own update.

/** What the window can ask the launcher to do about the launcher's own update (the `act` command). */
export type UpdaterAction =
  | { type: "check_update" }
  | { type: "download_update" }
  | { type: "restart_to_update" }
  /** Swaps the launcher's window for the update screen, which downloads the update and restarts. */
  | { type: "update_now" }
  /** Leaves the update screen for the launcher's window; a download goes on. */
  | { type: "leave_update" }
