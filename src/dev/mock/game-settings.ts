// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// A build's game settings in the mock: larp's settings, launch options, controls (runtime/options_file.rs, mnk_bindings.rs).

import type { Action, BindingsView, RuntimeRecommendation, RuntimeSettingsView, LaunchOptionsView } from "@/lib/types"
import { BINDING_OPTIONS, CONTROLS, NEWER_BINDING_OPTIONS, NEWER_CONTROLS } from "./data/bindings"
import { CONTROLLER_CONTROLS } from "./data/controller-controls"
import { LARP_SETTINGS, VODKA_SETTINGS } from "./data/larp-settings"
import { LAUNCH_OPTIONS } from "./data/launch-options"
import { NEWER_SETTINGS } from "./data/newer-settings"
import { CHANGED, params, SKIP, state } from "./state"

/** ?larp=vodka: a channel build with the newest runtime; ?larp=vodka-old: one from before the controller's options. */
const isChannelBuild = (mode: string | null) => mode === "vodka" || mode === "vodka-old"
const SECTION_NAMES = { p: "picture", u: "untested", c: "controller" } as const

/**
 * larp's game settings for a project, as runtime/options_file.rs's view; ?larp=missing or ?larp=running
 * previews those states, ?larp=vodka the runtime's own documented file from a package with live
 * settings, ?larp=vodka-old an older one (with ?playing=1 the game runs and says what it runs with).
 */
function larpSettingsView(repo: string): RuntimeSettingsView {
  const mode = params.get("larp")
  const values = state.larpSettings.get(repo)
  if (isChannelBuild(mode)) {
    const playing = !!state.job && state.job.stage === "Playing" && state.job.repo === repo
    const file: Record<string, string> = { frame_generation: "2x", frame_rate: "60", hdr: "on" }
    // What the running game applied: the start-only HDR still runs off.
    const running: Record<string, string> = { hdr: "off" }
    const titles: Record<string, string> = { taa: "1", scaling_mode: "2/3", motion_blur: "on", sync_interval: "1" }
    return {
      exists: true,
      running: playing,
      documented: true,
      live: true,
      status: playing,
      options: [...VODKA_SETTINGS, ...(mode === "vodka" ? NEWER_SETTINGS : [])].map(([key, section, choices, name, about, when, reason]) => {
        const value = values?.get(key) ?? file[key] ?? "default"
        return {
          key,
          section: SECTION_NAMES[section],
          choices,
          value,
          name,
          about,
          when,
          reason: reason ?? null,
          running: playing ? (when === "start" ? (running[key] ?? file[key] ?? "default") : value) : null,
          status: playing && key === "upscaler" ? "DLSS 310.9.16" : null, // i18n-ignore: the runtime's own line
          title: playing ? (titles[key] ?? null) : null,
        }
      }),
    }
  }
  // A file larp made, with a few values changed, and a hand-edited resolution.
  const file: Record<string, string> = { upscaler: "dlss", upscaler_mode: "quality", reflex: "boost", resolution: "1440p" }
  return {
    exists: mode !== "missing",
    running: mode === "running",
    documented: false,
    live: false,
    status: false,
    options: LARP_SETTINGS.map(([key, section, choices]) => {
      const value = values?.get(key) ?? (mode === "missing" ? "default" : (file[key] ?? "default"))
      const known = value === "default" || choices.includes(value)
      return { key, section: section === "p" ? "picture" : "untested", choices: known ? choices : [...choices, value], value, name: null, about: null, when: null, reason: null, running: null, status: null, title: null }
    }),
  }
}

/** A channel build's launch options (actions.rs launch_options): ?larp=vodka is a package that lists them; with ?playing=1 the game started with the file before the changes. */
function launchOptionsView(repo: string): LaunchOptionsView {
  const playing = !!state.job && state.job.stage === "Playing" && state.job.repo === repo
  if (!isChannelBuild(params.get("larp"))) return { running: playing, prepare_shaders: false, ray_reconstruction: null, options: [] }
  const values = state.launchOptions.get(repo)
  const file: Record<string, string> = { resolution: "2560x1440", stream_budget: "2000" }
  return {
    running: playing,
    prepare_shaders: true,
    // Every runtime comes with the build; ?runtimes=missing previews a build without Ray Reconstruction.
    ray_reconstruction: params.get("runtimes") !== "missing",
    options: LAUNCH_OPTIONS.map(([key, group, choices, defaultIs, number]) => ({
      key,
      group,
      choices,
      min: number?.min ?? null,
      max: number?.max ?? null,
      decimals: number?.decimals ?? 0,
      unit: number?.unit ?? null,
      default_is: defaultIs,
      value: values?.get(key) ?? file[key] ?? "default",
      started: playing ? (file[key] ?? "default") : null,
    })),
  }
}

/** A channel build's controls (actions.rs bindings): ?larp=vodka has the runtime's file with a key changed; live with ?playing=1. */
function bindingsView(repo: string): BindingsView {
  const playing = !!state.job && state.job.stage === "Playing" && state.job.repo === repo
  const set = state.bindings.get(repo) ?? new Map<string, string[] | string>([["Headlights", ["J"]]])
  state.bindings.set(repo, set)
  const newer = params.get("larp") === "vodka"
  return {
    exists: isChannelBuild(params.get("larp")),
    running: playing,
    live: isChannelBuild(params.get("larp")),
    options: [...BINDING_OPTIONS, ...(newer ? NEWER_BINDING_OPTIONS : [])].map(([key, kind, value]) => ({
      key,
      choices: kind && typeof kind[0] === "string" ? (kind as string[]) : [],
      steps: kind && typeof kind[0] === "number" ? (kind as number[]) : [],
      value: (set.get(key) as string | undefined) ?? value,
    })),
    controls: [...CONTROLS, ...(newer ? NEWER_CONTROLS : [])].map(([key, keys, single]) => ({ key, keys: (set.get(key) as string[] | undefined) ?? keys, default: keys, single: !!single })),
  }
}

/** "Configure for my PC" for an 8 GB card, against the mock's settings (pc_settings.rs). */
function larpRecommendation(repo: string): RuntimeRecommendation {
  const view = larpSettingsView(repo)
  const now = (key: string) => view.options.find((o) => o.key === key)?.value ?? "default"
  const wanted: [string, string, string][] = [
    ["texture_detail", "1 level down", "One level down takes about three quarters off the nearest textures' memory, so an 8 GB card does not fill over a long session."],
    ["upscaler_mode", "balanced", "The processor limits the frame rate, so the mode barely changes it: balanced is the sharpest that keeps an 8 GB card's memory free."],
    ["frame_generation", "2x", "The game runs at about 25 to 30 frames a second on any card; frame generation shows 50 to 60. Turn it off if you notice input delay."],
  ]
  return {
    exists: view.exists,
    changes: wanted.filter(([key, value]) => now(key) !== value).map(([key, value, why]) => ({ key, now: now(key), value, why })),
    series_s: true,
    series_s_why: "On a card with 12 GB or less, the Series S profile (1080p output, smaller memory pools) keeps card memory free; Series X fills it and the frame rate collapses.",
    series_s_now: true,
    console_change: false,
    advice: ["The game is limited by the processor: with 8 threads or fewer expect 15 to 25 frames a second whatever the graphics settings."],
  }
}

/** The game-settings actions, as the launcher answers them; SKIP for another area's action. */
export async function actGameSettings(action: Action): Promise<unknown> {
  switch (action.type) {
    case "runtime_settings":
      return larpSettingsView(action.repo)
    case "runtime_recommendation":
      return larpRecommendation(action.repo)
    case "apply_runtime_recommendation": {
      const values = state.larpSettings.get(action.repo) ?? new Map<string, string>()
      for (const c of larpRecommendation(action.repo).changes) values.set(c.key, c.value)
      state.larpSettings.set(action.repo, values)
      return larpSettingsView(action.repo)
    }
    case "launch_options":
      return launchOptionsView(action.repo)
    case "bindings":
      return bindingsView(action.repo)
    case "set_binding":
    case "set_binding_option":
    case "reset_bindings": {
      if (!action.repo.startsWith("romevi://")) throw new Error("Install this build first: its controls are in its folder.")
      if (action.type === "reset_bindings") state.bindings.set(action.repo, new Map())
      else state.bindings.get(action.repo)?.set(action.key, action.type === "set_binding" ? action.keys : action.value)
      return bindingsView(action.repo)
    }
    case "set_launch_option": {
      if (!isChannelBuild(params.get("larp"))) throw new Error("This build does not take that option.")
      const values = state.launchOptions.get(action.repo) ?? new Map<string, string>()
      values.set(action.key, action.value)
      state.launchOptions.set(action.repo, values)
      return launchOptionsView(action.repo)
    }
    case "set_runtime_setting": {
      // ?larp=missing: no settings.ini yet; ?larp=running: the game runs.
      if (params.get("larp") === "running") throw new Error("Close the game first: its own menu saves the settings it started with, which would undo this change.")
      if (params.get("larp") === "missing") throw new Error("The game's settings appear after its first start. Play once, then change them here.")
      const values = state.larpSettings.get(action.repo) ?? new Map<string, string>()
      values.set(action.key, action.value)
      state.larpSettings.set(action.repo, values)
      return larpSettingsView(action.repo)
    }
    case "set_controller_keys":
      state.controllerKeysOn = action.on
      break
    case "set_ps_pads":
      state.psPadsOn = action.on
      break
    case "set_controller_key": {
      const control = CONTROLLER_CONTROLS.find((c) => c.id === action.control)
      if (!control) throw new Error(`There is no controller control ${action.control}.`)
      if (action.key === null) {
        delete state.controllerBindings[action.control]
        break
      }
      if (action.key === 0 || action.key === 0xff) throw new Error("That key cannot be used for a controller control.")
      const other = CONTROLLER_CONTROLS.find((c) => c.id !== action.control && (state.controllerBindings[c.id] ?? c.default_key) === action.key)
      if (other) throw new Error(`${other.label} already uses that key.`)
      state.controllerBindings[action.control] = action.key
      break
    }
    default:
      return SKIP
  }
  return CHANGED
}
