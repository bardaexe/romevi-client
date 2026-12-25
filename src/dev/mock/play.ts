// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Play, joining a server and getting a build ready in the mock.

import type { Action } from "@/lib/types"
import { mockLocal, mockServerPage } from "./online"
import { CHANGED, changed, mockProgress, params, platform, SKIP, state } from "./state"
import { mockViceModsBuild } from "./vicemods"

/** A join: first the notice on what ROME VI records there, until it is accepted (not in Developer mode). */
function joined() {
  return { next: state.telemetryNotice || state.developer.on || state.agentAccess ? "started" : "telemetry_notice" }
}

/** The play actions, as the launcher answers them; SKIP for another area's action. */
export async function actPlay(action: Action): Promise<unknown> {
  switch (action.type) {
    case "play":
      // A build with a Vice Mods VI preset while signed out: the sign-in step.
      if (params.get("vicemods") === "signedout" && mockViceModsBuild(action.repo, "", "signedout", platform)?.preset) return { next: "vicemods_signin" }
      return { next: "saves" }
    case "open_own_launcher":
      state.log = ["== Downloading the project's own launcher", "Getting VesperLauncher.exe from release v0.9.1.", "== Opening the project's own launcher"]
      break
    case "warm":
      state.log = ["== Warming up shaders and pipelines (this can take hours)"]
      mockProgress(action.repo, [
        // No total while the shaders are translated: the bar moves without a share.
        { stage: "Warming up shaders and pipelines (this can take hours)", phase: "translating", total: null, ticks: 20, line: (n) => `${n * 1000} shaders in the cache, ${n} s` },
        { stage: "Warming up shaders and pipelines (this can take hours)", phase: "pipelines", total: 1996, ticks: 30, line: (n) => `${n * 66} of 1996, ${n * 2} s` },
      ], () => {
        state.job = null
        changed()
      })
      break
    case "set_project_shaders":      state.prepareShaders.set(action.repo, { before_play: action.before_play, pipelines: action.pipelines })
      break
    case "prepare_shaders": {
      if (!action.repo.startsWith("romevi://")) throw new Error("This build cannot prepare its shaders ahead: update it to a newer version.")
      const stage = state.prepareShaders.get(action.repo)?.pipelines
        ? "Preparing the game's shaders and pipelines (the first time can take long)"
        : "Preparing the game's shaders (the first time takes minutes)"
      state.log = [`== ${stage}`]
      mockProgress(action.repo, [
        { stage, phase: "translating", total: 3400, ticks: 24, line: (n) => `PROGRESS ${n * 142}/3400` },
      ], () => {
        state.job = null
        changed()
      })
      break
    }
    case "cancel_autoplay":
      state.autoplay = null
      break
    case "server_info":
      return mockServerPage(action.id)
    case "join_server":
      return joined()
    case "join_local":
      if (!mockLocal()) throw "No ROME VI server is running on this PC right now. Start it, then press Join again."
      return joined()
    case "join_lan":
      return joined()
    case "assets_answer": {
      const prompt = state.assetsPrompt
      if (prompt?.id !== action.id) break
      if (action.remember && action.answer !== "cancel") {
        const kept = { server: prompt.server, name: prompt.name, allow: action.answer === "download", approved_bytes: action.answer === "download" ? prompt.total_bytes : 0 }
        state.serverAssets.kept = [...state.serverAssets.kept.filter((entry) => entry.server !== prompt.server), kept]
      }
      state.assetsPrompt = null
      break
    }
    case "play_single_player":
      if (!(state.developer.on || state.agentAccess)) throw new Error("Turn on Developer mode first.")
      return { next: "started" }
    default:
      return SKIP
  }
  return CHANGED
}
