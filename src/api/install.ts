// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Installing, updating and removing builds, and the queue.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/install.rs) and answers what it answers.

import { act } from "./backend"
import type { BulkKind } from "./types/install"

export function installProject(repo: string): Promise<null> {
  return act({ area: "install", type: "install", repo })
}

export function startBulk(kind: BulkKind, repos: string[]): Promise<null> {
  return act({ area: "install", type: "start_bulk", kind, repos })
}

export function stopBulk(): Promise<null> {
  return act({ area: "install", type: "stop_bulk" })
}

export function moveQueued(repo: string, up: boolean): Promise<null> {
  return act({ area: "install", type: "move_queued", repo, up })
}

export function unqueue(repo: string): Promise<null> {
  return act({ area: "install", type: "unqueue", repo })
}

export function rollbackProject(repo: string): Promise<null> {
  return act({ area: "install", type: "rollback", repo })
}

export function installVersion(repo: string, version: string): Promise<null> {
  return act({ area: "install", type: "install_version", repo, version })
}

export function uninstallProject(repo: string): Promise<null> {
  return act({ area: "install", type: "uninstall", repo })
}

export function setProjectBranch(repo: string, value: string | null): Promise<null> {
  return act({ area: "install", type: "set_project_branch", repo, value })
}

export function clearPrevious(repo: string): Promise<null> {
  return act({ area: "install", type: "clear_previous", repo })
}
