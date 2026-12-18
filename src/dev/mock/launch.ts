// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// How a build starts in the mock: graphics, switches, add-ons and the switch guide.

import type { Action, AddonView, SwitchGuide } from "@/lib/types"
import { CHANGED, MAIN_SAMPLE, SAMPLE, SKIP, state } from "./state"

/** A short version of KLBF Lab's docs/klbf/launch-options.json, as switch_guide.rs gives it. */
function mockSwitchGuide(): SwitchGuide {
  const sampleSwitch = (name: string, category: string, risk: string, values: string, def: string, summary: string, expect = "") => ({ name, category, risk, values, default: def, summary, expect })
  return {
    switches: [
      sampleSwitch("KLBF_8GB_SAFE", "Memory", "experimental", "0|1", "0", "Stops texture uploads earlier so an 8 GB graphics card does not run out of memory.", "Texture uploads stop at 65% of the card's memory budget instead of 90%."),
      sampleSwitch("KLBF_FPS_CAP", "Performance", "safe", "fps (1..1000)", "unset", "Caps the frame rate at that many frames per second.", "Smoother frame pacing and less heat."),
      sampleSwitch("KLBF_DSTORAGE_CACHE_MB", "Performance", "experimental", "MB (0 = off)", "1536", "Keeps decoded game data in memory and reuses it."),
      sampleSwitch("VICTORY_TEXTURE_MIP_DROP", "Memory", "experimental", "0..3", "0", "Leaves the top 1-3 detail levels out of big texture copies."),
      sampleSwitch("VICTORY_D3D12_DRED", "Debug", "debug only", "0|light|full", "0", "Records what the card was doing when it stopped answering."),
    ],
    suggested: (state.specVram ?? 8) <= 8.5 ? [{ name: "KLBF_8GB_SAFE", value: "1" }, { name: "VICTORY_TEXTURE_MIP_DROP", value: "1" }] : [],
  }
}

/** The launch actions, as the launcher answers them; SKIP for another area's action. */
export async function actLaunch(action: Action): Promise<unknown> {
  switch (action.type) {
    case "switch_guide":
      return mockSwitchGuide()
    case "set_default_graphics":
      state.graphics = action.graphics
      break
    case "set_project_keep_game_settings":
      if (action.value) state.keepGame.add(action.repo)
      else state.keepGame.delete(action.repo)
      break
    case "addons": {
      // The second sample "fits" (its history has the base), the others don't, as most forks.
      const installed = state.installed.has(action.repo)
      const view: AddonView[] = [
        {
          id: "memory-stack",
          name: "Memory stack",
          summary: "Cuts VRAM and private memory with no change to what is drawn. On the author's RTX 5080 16 GB: VRAM about 12.6 GB down to 8.55 GB, private commit about 26 GB down to about 20.5 GB.",
          warning: "Turning this on commits the memory stack's patches to a romevi/memory-stack branch of this project, then switches the project to that branch. The first run after turning it on makes the shaders again (minutes of missing draws). Turning it off goes back to the project's own branch.",
          source: "https://github.com/skornuta/victory-memory-stack",
          source_url: "https://github.com/skornuta/victory-memory-stack/tree/85c86c17f7dd129350a815be92432293e9c6b409",
          guide_url: "https://github.com/skornuta/victory-memory-stack/blob/85c86c17f7dd129350a815be92432293e9c6b409/AGENTS.md",
          base: "e94251a",
          switches: ["VICTORY_GPU_DETILE=1", "VICTORY_SLOT_EVICT=1", "VICTORY_BINDLESS_FEEDBACK=1"],
          on: state.addons.get(action.repo)?.has("memory-stack") ?? false,
          fits: installed ? action.repo === SAMPLE[MAIN_SAMPLE]?.repo : null,
        },
      ]
      return view
    }
    case "addon_set": {
      if (action.on && !action.confirmed) throw new Error("Confirm to turn it on.")
      const on = state.addons.get(action.repo) ?? new Set<string>()
      if (action.on) on.add(action.id)
      else on.delete(action.id)
      state.addons.set(action.repo, on)
      break
    }
    case "set_project_graphics":
      if (action.graphics) state.overrides.set(action.repo, action.graphics)
      else state.overrides.delete(action.repo)
      break
    default:
      return SKIP
  }
  return CHANGED
}
