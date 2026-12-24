// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// How a build starts: graphics, launch switches, presets, add-ons.

import type { RuntimeControls } from "./game-settings"

export type OutputResolution = "Default" | "P720" | "P936" | "P1080" | "P1440" | "P2160" | "Screen"

/** How hard the game is asked to give memory back (src-tauri/src/settings/graphics.rs MemorySaver). */
export type MemorySaver = "Normal" | "Light" | "VeryLight"

export interface Graphics {
  series_s: boolean
  render_scale: number
  fix_8gb: boolean
  bright_shadows: boolean
  fullscreen: boolean
  output: OutputResolution
  memory: MemorySaver
  /** A launch profile's options (src-tauri/src/runtime/profile.rs): larp's. Other builds ignore them. */
  runtime: RuntimeOptions
}

/** How a build with a launch profile (larp) is started. */
export interface RuntimeOptions {
  /** DLSS's model preset (LARP_DLSS_PRESET); null leaves larp's own (M). */
  dlss_model: DlssModel | null
  /** FSR works out the picture's brightness itself; false sets LARP_FSR_AUTO_EXPOSURE=0. */
  fsr_auto_exposure: boolean
  /** Each frame waits a moment for a pipeline still compiling (LARP_PIPELINE_WAIT_MS=8). */
  smooth_shaders: boolean
  /** Frames a second; null for the profile's default (60). */
  frame_rate: number | null
  stream_budget: boolean
  skip_intro: boolean
  /** What the player plays with: the input mode and button prompts larp's own launchers pair. */
  controls: RuntimeControls
}

/** DLSS's model presets offered (src-tauri/src/runtime/profile.rs, DlssModel). */
export type DlssModel = "J" | "K" | "L" | "M"

export interface ScriptOptions {
  ray_tracing: boolean
  probe_rays: boolean
  hooks: boolean
}

export interface LaunchPreset {
  name: string
  args: string
  switches: string | null
  script_options: ScriptOptions | null
  projects?: string[]
  repo_script?: string | null
}

/** A switch as the build's own list describes it (switch_guide.rs; KLBF Lab's launch-options.json). */
export interface GuideSwitch {
  name: string
  values: string
  default: string
  category: string
  summary: string
  expect: string
  /** "safe", "experimental" or "debug only" in KLBF Lab's list. */
  risk: string
}

export interface SwitchGuide {
  switches: GuideSwitch[]
  /** Switches suggested for this PC (8 GB cards), with the value to add. */
  suggested: { name: string; value: string }[]
}

/** An add-on for a project, as the `addons` action lists it (src-tauri/src/api/actions/launch.rs, AddonView). */
export interface AddonView {
  id: string
  name: string
  summary: string
  /** What turning it on changes, shown before the player confirms. */
  warning: string
  source: string
  source_url: string | null
  /** The porting guide, for a project the patches don't fit. */
  guide_url: string | null
  /** The commit the patches were cut against. */
  base: string | null
  /** `NAME=value` lines. */
  switches: string[]
  on: boolean
  /** Whether the project's history has `base`; null when that can't be told (not installed). */
  fits: boolean | null
}

/** What the window can ask the launcher to do about how a build starts: graphics, launch switches, presets, add-ons (the `act` command). */
export type LaunchAction =
  | { type: "set_default_graphics"; graphics: Graphics }
  | { type: "set_project_graphics"; repo: string; graphics: Graphics | null }
  | { type: "set_project_keep_game_settings"; repo: string; value: boolean }
  | { type: "set_project_args"; repo: string; value: string | null }
  | { type: "set_project_switches"; repo: string; value: string | null }
  | { type: "apply_advice"; repo: string; id: string }
  | { type: "set_script_option"; repo: string; option: keyof ScriptOptions; enabled: boolean }
  | { type: "addons"; repo: string }
  | { type: "addon_set"; repo: string; id: string; on: boolean; confirmed?: boolean }
  | { type: "save_preset"; repo: string; name: string; include_switches: boolean }
  | { type: "apply_preset"; repo: string; name: string | null }
  | { type: "delete_preset"; repo: string; name: string }
  | { type: "import_preset_file"; repo: string; path: string }
  | { type: "import_preset_text"; repo: string; text: string }
  | { type: "export_preset"; name: string; path: string }
  | { type: "preset_text"; name: string }
  | { type: "detected_preset"; repo: string }
  | { type: "switch_guide"; repo: string }
