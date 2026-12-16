// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Fixing problems: Fix and verify, reports, storage.

/** Everything the window can ask the launcher to do (src-tauri/src/launcher/actions.rs). */
/** A problem report: the full text, what a ticket to ROME VI support carries, and the project's
 *  GitHub issue link (src-tauri/src/report.rs). */
export interface ReportView {
  title: string
  text: string
  ticket: string
  build_url: string | null
}

/** A report sent to ROME VI support: the ticket's number and its page on the portal. */
export interface ReportSent {
  number: number
  url: string
}

/** Disk use of the workspace (src-tauri/src/storage.rs). Sizes are in bytes. */
export interface StorageView {
  total_bytes: number
  other_bytes: number
  free_bytes: number | null
  projects: {
    slug: string
    /** The repo to pass back to clear_cache / clear_previous. */
    repo: string
    label: string
    sources: number
    builds: number
    previous: number
    cache: number
    /** Saves and profiles: kept, never cleared. */
    saves: number
  }[]
}

/** What the window can ask the launcher to do about fixing problems: Fix and verify, reports, storage (the `act` command). */
export type FixAction =
  | { type: "report"; repo: string }
  | { type: "send_report"; repo: string; note: string }
  | { type: "diagnostic_summary"; repo: string }
  | { type: "fix"; repo: string }
  | { type: "clear_shader_cache"; repo: string }
  | { type: "set_shader_heap"; repo: string }
  | { type: "install_tools" }
  | { type: "set_game_dir"; path: string }
  | { type: "find_game_files" }
  | { type: "export_log"; path: string; repo?: string }
  | { type: "storage_scan" }
  | { type: "clear_cache"; repo: string }
