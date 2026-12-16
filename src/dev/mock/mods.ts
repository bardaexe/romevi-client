// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The mods folder, Vice Mods VI and ReShade in the mock.

import type { Action } from "@/lib/types"
import { CHANGED, params, platform, SAMPLE, SKIP, state } from "./state"
import { mockChoosePreset, mockViceMods } from "./vicemods"

/** The file name ending of a mod. */
const DLL_SUFFIX = ".dll"

/** The mods actions, as the launcher answers them; SKIP for another area's action. */
export async function actMods(action: Action): Promise<unknown> {
  switch (action.type) {
    case "mod_add": {
      const file = action.path.split(/[\\/]/).pop() ?? ""
      if (!/\.dll$/i.test(file) || file.length <= DLL_SUFFIX.length) throw new Error(`${file} is not the name of a mod DLL.`)
      const taken = (name: string) => state.mods.some((m) => m.entry.toLowerCase() === name.toLowerCase())
      if (taken(file) || taken(`${file}.off`)) throw new Error(`A mod named ${file} is already in the mods folder.`)
      state.mods = [...state.mods, { entry: file, bytes: 256_000 }]
      return file
    }
    case "mod_set_on": {
      const mod = state.mods.find((m) => m.entry === action.entry)
      if (!mod) throw new Error(`The mod ${action.entry} is not in the mods folder.`)
      const file = mod.entry.replace(/\.off$/i, "")
      const to = action.on ? file : `${file}.off`
      if (to === mod.entry) break
      if (state.mods.some((m) => m.entry.toLowerCase() === to.toLowerCase())) throw new Error(`${file} is in the mods folder twice (on and off): remove one.`)
      mod.entry = to
      break
    }
    case "mod_remove":
      if (!state.mods.some((m) => m.entry === action.entry)) throw new Error(`The mod ${action.entry} is not in the mods folder.`)
      state.mods = state.mods.filter((m) => m.entry !== action.entry)
      break
    case "vice_mods":
      return mockViceMods(params.get("vicemods"), platform, false, SAMPLE.filter((p) => state.installed.has(p.repo)).map((p) => ({ repo: p.repo, name: p.name })))
    case "vice_mods_install":
      mockViceMods(params.get("vicemods"), platform, true)
      break
    case "vice_mods_preset":
      mockChoosePreset(action.repo, action.preset)
      break
    case "vice_mods_open":
    case "vice_mods_send":
      break
    case "reshade_check":
      break
    case "reshade_install": {
      const reshade = state.reshade.get(action.repo)
      state.reshade.set(action.repo, reshade ?? { on: true, look: "none", packages: [] })
      break
    }
    case "reshade_set_on": {
      const reshade = state.reshade.get(action.repo)
      if (!reshade) throw new Error("Install ReShade first.")
      reshade.on = action.on
      break
    }
    case "reshade_remove":
      state.reshade.delete(action.repo)
      break
    case "reshade_package": {
      const reshade = state.reshade.get(action.repo)
      if (!reshade) throw new Error("Install ReShade first.")
      reshade.packages = action.on ? [...new Set([...reshade.packages, action.name])] : reshade.packages.filter((n) => n !== action.name)
      if (!action.on && action.name === "SweetFX by CeeJay.dk" && ["sharp", "vivid", "cinematic"].includes(reshade.look)) reshade.look = "none"
      break
    }
    case "reshade_look": {
      const reshade = state.reshade.get(action.repo)
      if (!reshade) throw new Error("Install ReShade first.")
      if (["sharp", "vivid", "cinematic"].includes(action.look) && !reshade.packages.includes("SweetFX by CeeJay.dk")) reshade.packages = [...reshade.packages, "SweetFX by CeeJay.dk"]
      reshade.look = action.look
      break
    }
    default:
      return SKIP
  }
  return CHANGED
}
