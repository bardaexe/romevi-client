// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// A build's own game settings: larp's settings, launch options, controls, controller keys.

/** larp's own game settings for a project (src-tauri/src/runtime/options_file.rs, View). */
export interface RuntimeSettingsView {
  /** larp writes its settings file at the game's first start. */
  exists: boolean
  /** The project's game runs: nothing can be changed then, unless `live`. */
  running: boolean
  /** The options are the ones the file documents (ROME VI's runtime, VODKA), not larp's list. */
  documented: boolean
  /** The build's runtime applies a change while it runs (its package's bin\features.json, package_features.rs). */
  live: boolean
  /** The running game said what it runs with (settings.status.json beside the file). */
  status: boolean
  options: RuntimeOption[]
}

/** When a change reaches the running game: at once, at once by a short renderer reset, or at the next start. */
export type RuntimeWhen = "now" | "reset" | "start"

/** One of larp's game settings: its key in the file, its section, the values offered (without "default") and the file's value. */
export interface RuntimeOption {
  key: string
  /** "controller": the options of a controller, which newer builds have. */
  section: "picture" | "untested" | "controller"
  choices: string[]
  value: string
  /** The option's name and what it does, as the file's own comment gives them (English); null where the file does not document its options. */
  name: string | null
  about: string | null
  /** When a change reaches the running game (the game's status, else the file's comment); null where neither says. */
  when: RuntimeWhen | null
  /** Why it waits for the next start, in the runtime's words (English). */
  reason: string | null
  /** The value the running game uses; null when it does not run or did not say. */
  running: string | null
  /** The runtime's own line on its state (which DLSS, a hook missing), English. */
  status: string | null
  /** The title's own value, which Default leaves. */
  title: string | null
}

/** A channel build's launch options (src-tauri/src/launch_options.rs; actions.rs LaunchOptionsView): its package's options.ini, read at each start. */
export interface LaunchOptionsView {
  /** The build's game runs: a change applies at its next start. */
  running: boolean
  /** Its package prepares its shaders ahead (bin\\prepare-shaders.ps1). */
  prepare_shaders: boolean
  /** DLSS Ray Reconstruction, an optional runtime: installed or not; null where the package does not list it. */
  ray_reconstruction: boolean | null
  /** Only the ones the package lists (bin\features.json); none for an older package. */
  options: LaunchOption[]
}

/** One launch option: one of `choices`, or a number in `min`..`max` (with up to `decimals` places), or both; "default" leaves the package's own. */
export interface LaunchOption {
  key: string
  group: "display" | "advanced" | "controller"
  /** The words offered, in the package's case, without "default". */
  choices: string[]
  min: number | null
  max: number | null
  decimals: number
  /** The number's unit ("MB"), as the package names it. */
  unit: string | null
  /** The listed value "default" behaves as, where the package says. */
  default_is: string | null
  value: string
  /** The value the running game started with; null when it does not run. */
  started: string | null
}

/** A channel build's mouse and keyboard controls (src-tauri/src/mnk_bindings.rs View): its package's bindings.ini. */
export interface BindingsView {
  /** The file exists (the game writes it at its first start; until then the defaults show). */
  exists: boolean
  running: boolean
  /** The build's runtime applies a change while it runs. */
  live: boolean
  options: BindingOption[]
  controls: BindingControl[]
}

/** A mouse or keyboard option: a word of `choices`, one of `steps`, or "on" / "off" when both are empty. */
export interface BindingOption {
  key: string
  choices: string[]
  steps: number[]
  value: string
}

/** One control and its keys, by the names the game writes (`Mouse1`, `Shift`, `F`). */
export interface BindingControl {
  key: string
  keys: string[]
  default: string[]
  /** Takes one key only. */
  single: boolean
}

/** "Configure for my PC" (src-tauri/src/pc_settings.rs, Recommendation; actions.rs RecommendationView). */
export interface RuntimeRecommendation {
  /** The settings file exists yet (the game writes it at its first start). */
  exists: boolean
  /** The settings to change, each with its reason; empty when the file already matches. */
  changes: { key: string; now: string; value: string; why: string }[]
  /** The console the game should see (true: Series S), and why; null when the card's memory is not known. */
  series_s: boolean | null
  series_s_why: string | null
  series_s_now: boolean
  console_change: boolean
  /** What the launcher does not change but the player should know. */
  advice: string[]
}

export type RuntimeControls = "auto" | "keyboard" | "xbox" | "playstation"

/** One control VIctory reads from the keyboard (src-tauri/src/controller_keys.rs). */
export interface ControllerControl {
  id: string
  label: string
  /** The Windows virtual-key code VIctory reads for it. */
  default_key: number
  /** The key the player chose, or the default. */
  key: number
}

export interface ControllerKeys {
  on: boolean
  controls: ControllerControl[]
}

/** What the window can ask the launcher to do about a build's own game settings: larp's settings, launch options, controls, controller keys (the `act` command). */
export type GameSettingsAction =
  | { type: "set_controller_keys"; on: boolean }
  | { type: "set_ps_pads"; on: boolean }
  | { type: "set_controller_key"; control: string; key: number | null }
  | { type: "runtime_settings"; repo: string }
  | { type: "set_runtime_setting"; repo: string; key: string; value: string }
  | { type: "runtime_recommendation"; repo: string }
  | { type: "apply_runtime_recommendation"; repo: string }
  | { type: "launch_options"; repo: string }
  | { type: "set_launch_option"; repo: string; key: string; value: string }
  | { type: "bindings"; repo: string }
  | { type: "set_binding"; repo: string; key: string; keys: string[] }
  | { type: "set_binding_option"; repo: string; key: string; value: string }
  | { type: "reset_bindings"; repo: string }
