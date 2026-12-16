// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The PC and a ROME VI build's runtimes.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/system.rs) and answers what it answers.

import { act } from "./backend"
import type { RuntimesView } from "./types/system"

export function openLinkInBrowser(url: string): Promise<null> {
  return act({ area: "system", type: "open_link", url })
}

export function getRuntimes(repo: string): Promise<RuntimesView> {
  return act({ area: "system", type: "runtimes", repo })
}

export function repairRuntimes(repo: string, name?: string | null): Promise<null> {
  return act({ area: "system", type: "repair_runtimes", repo, name })
}

export function openFolder(what: "project_folder" | "backgrounds" | "workspace" | "update" | "cache" | "saves" | "mods" | "bindings" | "logs" | "agent_kit" | "dev_runs" | "harness" | "build_saves" | "runtimes", repo?: string): Promise<null> {
  return act({ area: "system", type: "open", what, repo })
}
