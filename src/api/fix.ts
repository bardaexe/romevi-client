// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Fixing problems: Fix and verify, reports, storage.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/fix.rs) and answers what it answers.

import { act } from "./backend"
import type { ReportSent, ReportView, StorageView } from "./types/fix"

export function prepareReport(repo: string): Promise<ReportView> {
  return act({ area: "fix", type: "report", repo })
}

export function sendReport(repo: string, note: string): Promise<ReportSent> {
  return act({ area: "fix", type: "send_report", repo, note })
}

export function getDiagnosticSummary(repo: string): Promise<string> {
  return act({ area: "fix", type: "diagnostic_summary", repo })
}

export function fixProject(repo: string): Promise<null> {
  return act({ area: "fix", type: "fix", repo })
}

export function clearShaderCache(repo: string): Promise<null> {
  return act({ area: "fix", type: "clear_shader_cache", repo })
}

export function setShaderHeap(repo: string): Promise<null> {
  return act({ area: "fix", type: "set_shader_heap", repo })
}

export function installTools(): Promise<null> {
  return act({ area: "fix", type: "install_tools" })
}

export function setGameDir(path: string): Promise<null> {
  return act({ area: "fix", type: "set_game_dir", path })
}

export function findGameFiles(): Promise<null> {
  return act({ area: "fix", type: "find_game_files" })
}

export function exportLog(path: string, repo?: string): Promise<null> {
  return act({ area: "fix", type: "export_log", path, repo })
}

export function scanStorage(): Promise<StorageView> {
  return act({ area: "fix", type: "storage_scan" })
}

export function clearCache(repo: string): Promise<null> {
  return act({ area: "fix", type: "clear_cache", repo })
}
