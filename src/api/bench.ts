// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Play sessions, their numbers and sharing them.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/bench.rs) and answers what it answers.

import { act, backend } from "./backend"
import type { BenchMine, BenchPreview, BenchSent, CommunityView } from "./types/bench"

export function setShareSessions(value: boolean): Promise<null> {
  return act({ area: "bench", type: "set_share_sessions", value })
}

export function getBenchMine(repo: string): Promise<BenchMine> {
  return act({ area: "bench", type: "bench_mine", repo })
}

export function prepareBenchShare(repo: string, at: number): Promise<BenchPreview> {
  return act({ area: "bench", type: "bench_share", repo, at })
}

export function getBenchCommunity(repo: string): Promise<CommunityView> {
  return act({ area: "bench", type: "bench_community", repo })
}

export function setNeverAskShare(value: boolean): Promise<null> {
  return act({ area: "bench", type: "set_never_ask_share", value })
}

/** Shares a benchmark payload exactly as shown (main.rs bench_send); errors are sentences. */
export async function benchSend(payload: string): Promise<BenchSent> {
  return (await backend()).benchSend(payload)
}
