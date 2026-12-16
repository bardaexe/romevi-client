// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Installing, updating and removing builds, and the queue.

export type BulkKind = "install" | "update" | "warm" | "uninstall"

/** What the window can ask the launcher to do about installing, updating and removing builds, and the queue (the `act` command). */
export type InstallAction =
  | { type: "install"; repo: string }
  | { type: "start_bulk"; kind: BulkKind; repos: string[] }
  | { type: "stop_bulk" }
  | { type: "move_queued"; repo: string; up: boolean }
  | { type: "unqueue"; repo: string }
  | { type: "rollback"; repo: string }
  | { type: "install_version"; repo: string; version: string }
  | { type: "uninstall"; repo: string }
  | { type: "set_project_branch"; repo: string; value: string | null }
  | { type: "clear_previous"; repo: string }
