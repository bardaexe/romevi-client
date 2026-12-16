// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The mods folder, Vice Mods VI and ReShade in the mock.

import type { Action } from "@/lib/types"
import { CHANGED, params, platform, SAMPLE, SKIP, state } from "./state"
import { mockChoosePreset, mockViceMods } from "./vicemods"

/** The mods actions, as the launcher answers them; SKIP for another area's action. */
export async function actMods(a: Action): Promise<unknown> {
  switch (a.type) {
    case "mod_add": {
      const file = a.path.split(/[\\/]/).pop() ?? ""
      if (!/\.dll$/i.test(file) || file.length <= 4) throw new Error(`${file} is not the name of a mod DLL.`)
      const taken = (name: string) => state.mods.some((m) => m.entry.toLowerCase() === name.toLowerCase())
      if (taken(file) || taken(`${file}.off`)) throw new Error(`A mod named ${file} is already in the mods folder.`)
      state.mods = [...state.mods, { entry: file, bytes: 256_000 }]
      return file
    }
    case "mod_set_on": {
      const mod = state.mods.find((m) => m.entry === a.entry)
      if (!mod) throw new Error(`The mod ${a.entry} is not in the mods folder.`)
      const file = mod.entry.replace(/\.off$/i, "")
      const to = a.on ? file : `${file}.off`
      if (to === mod.entry) break
      if (state.mods.some((m) => m.entry.toLowerCase() === to.toLowerCase())) throw new Error(`${file} is in the mods folder twice (on and off): remove one.`)
      mod.entry = to
      break
    }
    case "mod_remove":
      if (!state.mods.some((m) => m.entry === a.entry)) throw new Error(`The mod ${a.entry} is not in the mods folder.`)
      state.mods = state.mods.filter((m) => m.entry !== a.entry)
      break
    case "vice_mods":
      return mockViceMods(params.get("vicemods"), platform, false, SAMPLE.filter((p) => state.installed.has(p.repo)).map((p) => ({ repo: p.repo, name: p.name })))
    case "vice_mods_install":
      mockViceMods(params.get("vicemods"), platform, true)
      break
    case "vice_mods_preset":
      mockChoosePreset(a.repo, a.preset)
      break
    case "vice_mods_open":
    case "vice_mods_send":
      break
    case "reshade_check":
      break
    case "reshade_install": {
      const r = state.reshade.get(a.repo)
      state.reshade.set(a.repo, r ?? { on: true, look: "none", packages: [] })
      break
    }
    case "reshade_set_on": {
      const r = state.reshade.get(a.repo)
      if (!r) throw new Error("Install ReShade first.")
      r.on = a.on
      break
    }
    case "reshade_remove":
      state.reshade.delete(a.repo)
      break
    case "reshade_package": {
      const r = state.reshade.get(a.repo)
      if (!r) throw new Error("Install ReShade first.")
      r.packages = a.on ? [...new Set([...r.packages, a.name])] : r.packages.filter((n) => n !== a.name)
      if (!a.on && a.name === "SweetFX by CeeJay.dk" && ["sharp", "vivid", "cinematic"].includes(r.look)) r.look = "none"
      break
    }
    case "reshade_look": {
      const r = state.reshade.get(a.repo)
      if (!r) throw new Error("Install ReShade first.")
      if (["sharp", "vivid", "cinematic"].includes(a.look) && !r.packages.includes("SweetFX by CeeJay.dk")) r.packages = [...r.packages, "SweetFX by CeeJay.dk"]
      r.look = a.look
      break
    }
    default:
      return SKIP
  }
  return CHANGED
}
