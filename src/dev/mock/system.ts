// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The System page in the mock: links, folders and a ROME VI build's runtimes.

import type { Action, RuntimeComponent, RuntimesView } from "@/lib/types"
import { MOCK_RUNTIMES } from "./data/runtimes"
import { CHANGED, changed, mockProgress, params, SKIP, state } from "./state"

/**
 * A ROME VI build's runtimes (actions.rs runtimes): ?larp=vodka is a package that lists them, every
 * required one verified and Ray Reconstruction not installed; ?runtimes=broken has a Streamline file
 * changed and one missing. Another package lists none.
 */
export function runtimesOf(repo: string): RuntimeComponent[] {
  const known = state.runtimes.get(repo)
  if (known) return known
  const broken = params.get("runtimes") === "broken"
  const list = MOCK_RUNTIMES.map(([name, label, version, required, nvidia]): RuntimeComponent => {
    const sick = broken && name === "Streamline"
    return {
      name,
      label,
      version,
      required,
      nvidia,
      state: !required ? "not_installed" : sick ? "needs_repair" : "verified",
      missing: !required ? ["dlss/nvngx_dlssd.dll"] : sick ? ["streamline/sl.pcl.dll"] : [],
      changed: sick ? ["streamline/sl.interposer.dll"] : [],
    }
  })
  state.runtimes.set(repo, list)
  return list
}
function runtimesView(repo: string): RuntimesView {
  const playing = !!state.job && state.job.stage === "Playing" && state.job.repo === repo
  if (params.get("larp") !== "vodka" || !repo.startsWith("romevi://")) return { listed: false, running: playing, components: [] }
  return { listed: true, running: playing, components: runtimesOf(repo) }
}

/** The system actions, as the launcher answers them; SKIP for another area's action. */
export async function actSystem(a: Action): Promise<unknown> {
  switch (a.type) {
    case "open_link":
      window.open(a.url, "_blank", "noopener")
      break
    case "runtimes":
      return runtimesView(a.repo)
    case "repair_runtimes": {
      const list = runtimesOf(a.repo)
      const stage = "Downloading the game's runtimes"
      state.log = [`== ${stage}`]
      mockProgress(a.repo, [{ stage, phase: "receiving", total: 100, ticks: 10, line: (n) => `  ${n * 10}% of 68 MB` }], () => {
        state.runtimes.set(
          a.repo,
          list.map((c) => (a.name ? c.name === a.name : c.required) ? { ...c, state: "verified", missing: [], changed: [] } : c),
        )
        state.job = null
        changed()
      })
      break
    }
    default:
      return SKIP
  }
  return CHANGED
}
