// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Play, joining a server and getting a build ready in the mock.

import type { Action } from "@/lib/types"
import { mockForgetAddress, mockJoinedAddress, mockLocal, mockServerPage } from "./online"
import { CHANGED, changed, mockProgress, params, platform, SKIP, state } from "./state"
import { mockViceModsBuild } from "./vicemods"

/** Milliseconds between two of the game's readings. */
const READING_MS = 5000
/** How long the mock's checks of a new server take, and then its cover, in milliseconds. */
const CHECK_MS = 2000
const COVERED_MS = 3000
/** How long the story of ?attached=loading loads, in milliseconds. */
const STORY_LOADS_MS = 8000

if (params.get("attached") === "loading") {
  setTimeout(() => {
    if (!state.play?.attached) return
    state.play = { ...state.play, attached: { ...state.play.attached, join: { restart: false, why: null } } }
    changed()
  }, STORY_LOADS_MS)
}

/** The game that plays prints its frame rate, and its session counts it. */
if (state.session) {
  const readings: number[] = []
  setInterval(() => {
    const rate = 55 + ((readings.length * 7) % 11)
    readings.push(rate)
    const sorted = [...readings].sort((a, b) => a - b)
    const avg = readings.reduce((sum, value) => sum + value, 0) / readings.length
    const fast = Math.round((readings.filter((value) => value >= 60).length / readings.length) * 100)
    state.session = { at: state.session!.at, fps: { n: readings.length, t0: 0, t1: readings.length * 5, avg, med: sorted[sorted.length >> 1], p5: sorted[0], p1: sorted[0], bands: [fast, 100 - fast, 0, 0, 0, 0], iv: 5 } }
    state.log = [...state.log, `INFO larp_gpu::host: ${rate}.0 fps, ${(1000 / rate).toFixed(1)} ms/frame`]
    changed()
  }, READING_MS)
}

/** The game that plays on a server goes to another: checked, covered, there. `full` is refused. */
function switchTo(server_id: string, name: string) {
  const from = state.play!
  state.play = { ...from, switching_to: name, can_switch: false }
  setTimeout(() => {
    state.play = params.get("server") === "full" ? { ...from, switch_error: { id: Date.now(), text: "The server is full." } } : { ...state.play!, covered: true }
    changed()
    if (!state.play.covered) return
    setTimeout(() => {
      state.play = { ...from, server_id, name }
      changed()
    }, COVERED_MS)
  }, CHECK_MS)
  return { next: "switching" }
}

/** The game goes back to single player: camera up, the server's things undone, the last save. `server=stuck`: it cannot. */
function leave() {
  const from = state.play!
  const playing = state.job!
  const step = (stage: string, play: typeof state.play, after: () => void) => {
    state.job = { ...playing, stage }
    state.play = play
    changed()
    setTimeout(after, CHECK_MS)
  }
  const stay = () => {
    state.job = playing
    state.play = { ...from, switch_error: { id: Date.now(), text: "The camera did not rise." } }
    changed()
  }
  const home = () => {
    state.job = playing
    state.play = { ...from, server_id: "", address: "", name: "", local: false, connection: null }
    changed()
  }
  const going = { ...from, leaving: true, can_switch: false }
  step(`Leaving ${from.name}`, going, params.get("server") === "stuck" ? stay : () => step("Cleaning up", { ...going, covered: true }, () => step("Loading your game", { ...going, covered: true }, home)))
  return { next: "leaving" }
}

/** A join: first the notice on what ROME VI records there, until it is accepted (not in Developer mode). */
function joined() {
  const found = state.play?.attached?.found
  const viper = (found?.viper.length ?? 0) > 0
  const mods = [...(found?.loaders ?? []).filter((name) => !found?.viper.includes(name)), ...(viper ? ["VIper"] : [])]
  if (state.play?.attached && !state.play.server_id && !state.modsAgreed) return mods.length > 0 ? { next: "other_mods", mods, viper, server: "Vice Nights" } : state.play.attached.join?.restart ? { next: "restart", server: "Vice Nights", why: state.play.attached.join.why } : { next: "join", server: "Vice Nights" }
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
    case "leave_server":
      return leave()
    case "hold_mods_back":
      state.modsAgreed = true
      return null
    case "join_server":
      if (["other_mods", "restart", "join"].includes(joined().next)) return joined()
      state.modsAgreed = false
      if (state.play) return switchTo(action.id, (await mockServerPage(action.id)).name)
      return joined()
    case "join_local":
      if (!mockLocal()) throw "No ROME VI server is running on this PC right now. Start it, then press Join again."
      return joined()
    case "join_lan":
      return joined()
    case "join_answer":
      if (state.joinPrompt?.id === action.id) state.joinPrompt = null
      break
    case "join_address": {
      const next = joined()
      if (next.next === "started") mockJoinedAddress(action.address)
      return next
    }
    case "forget_address":
      mockForgetAddress(action.address)
      return null
    case "play_single_player":
      if (!(state.developer.on || state.agentAccess)) throw new Error("Turn on Developer mode first.")
      return { next: "started" }
    default:
      return SKIP
  }
  return CHANGED
}
