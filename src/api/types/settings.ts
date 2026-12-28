// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's own settings.

import type { OverlaySettings, VoiceSettings } from "./snapshot"

/** Which compatibility runner starts Windows builds on a Mac. */
export type RunnerKind = "none" | "crossover" | "wine" | "proton"

/** The player's runner settings, as the launcher saves them (runner.rs). */
export interface MacRunnerChoice {
  kind: RunnerKind
  /** CrossOver: the bottle's name. */
  bottle: string
  /** Wine: its program and prefix folder. */
  wine: string
  prefix: string
  /** Let the game's DLSS run through the runner's MetalFX. */
  metalfx: boolean
  /** NVIDIA's Streamline files for that DLSS path, from the player's own download. */
  streamline_dir: string
  /** Linux: the Proton folder chosen; empty for the newest found. */
  proton: string
}

export interface MacRunner extends MacRunnerChoice {
  /** Why the chosen runner cannot start anything, or null. */
  problem: string | null
  crossover: boolean
  bottles: string[]
  found_wine: string | null
  streamline_ok: boolean
  /** Linux: the Proton installs found, best first (the first is used unless one is chosen). */
  protons: { path: string; name: string }[]
}

/** The plain settings `set_settings` changes; what it leaves out stays as it is. */
export type SettingsPatch = Partial<{ voice: VoiceSettings; overlay: OverlaySettings; warm_before_play: boolean; play_on_open: boolean; ingame_bar: boolean; quit_hotkey: string; pages_strict_handles: boolean; server_assets: "ask" | "always" | "never"; asset_cache_gb: number; warm_pipelines: boolean; launch_args: string; extra_env: string; proxy_url: string }>

export type ResponsibilityId = "import-repo" | "agent-access" | "agent-patch" | "dev-mode" | "agent-auto-approve"

/** What the window can ask the launcher to do about the launcher's own settings (the `act` command). */
export type SettingsAction =
  | { type: "set_update_warning"; show: boolean }
  | { type: "set_save_protection"; enabled: boolean }
  | { type: "acknowledge"; id: ResponsibilityId }
  | {
      type: "set_settings"
      patch: SettingsPatch
    }
  | { type: "choose_install_dir"; path: string }
  | { type: "use_default_install_dir" }
  | { type: "choose_cache_dir"; path: string }
  | { type: "use_default_cache_dir" }
  | { type: "choose_saves_dir"; path: string }
  | { type: "use_default_saves_dir" }
  | { type: "confirm_move"; answer: "move" | "keep" | "cancel" }
  | { type: "accept_notice" }
  | { type: "get_nvidia_files" }
  | { type: "set_fsr_dll"; path: string | null }
  | { type: "set_mac_runner"; runner: MacRunnerChoice }
  | { type: "set_language"; language: string | null }
  | { type: "import_language"; path: string }
  | { type: "remove_language"; tag: string }
  | { type: "export_language_template"; path: string; window: unknown }
  | { type: "language_window"; tag: string }
  | { type: "set_system_languages"; languages: string[] }
  | { type: "set_discord_presence"; value: boolean }
  | { type: "set_discord_server"; value: boolean }
  | { type: "accept_telemetry_notice" }
  | { type: "change_permission"; server: string; kind: string; what?: string; allow: boolean }
  | { type: "sign_out_vice_mods" }
  | { type: "take_permission_back"; server: string; kind: string; what?: string }
  | { type: "forget_server"; server: string }
  | { type: "end_capture"; server: string; id: number }
