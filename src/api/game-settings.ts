// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// A build's own game settings: larp's settings, launch options, controls, controller keys.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/game_settings.rs) and answers what it answers.

import { act } from "./backend"
import type { BindingsView, RuntimeRecommendation, RuntimeSettingsView, LaunchOptionsView } from "./types/game-settings"

export function setControllerKeys(on: boolean): Promise<null> {
  return act({ area: "game_settings", type: "set_controller_keys", on })
}

export function setPsPads(on: boolean): Promise<null> {
  return act({ area: "game_settings", type: "set_ps_pads", on })
}

export function setControllerKey(control: string, key: number | null): Promise<null> {
  return act({ area: "game_settings", type: "set_controller_key", control, key })
}

export function getRuntimeSettings(repo: string): Promise<RuntimeSettingsView> {
  return act({ area: "game_settings", type: "runtime_settings", repo })
}

export function setRuntimeSetting(repo: string, key: string, value: string): Promise<RuntimeSettingsView> {
  return act({ area: "game_settings", type: "set_runtime_setting", repo, key, value })
}

export function getRuntimeRecommendation(repo: string): Promise<RuntimeRecommendation> {
  return act({ area: "game_settings", type: "runtime_recommendation", repo })
}

export function applyRuntimeRecommendation(repo: string): Promise<RuntimeSettingsView> {
  return act({ area: "game_settings", type: "apply_runtime_recommendation", repo })
}

export function getLaunchOptions(repo: string): Promise<LaunchOptionsView> {
  return act({ area: "game_settings", type: "launch_options", repo })
}

export function setLaunchOption(repo: string, key: string, value: string): Promise<LaunchOptionsView> {
  return act({ area: "game_settings", type: "set_launch_option", repo, key, value })
}

export function getBindings(repo: string): Promise<BindingsView> {
  return act({ area: "game_settings", type: "bindings", repo })
}

export function setBinding(repo: string, key: string, keys: string[]): Promise<BindingsView> {
  return act({ area: "game_settings", type: "set_binding", repo, key, keys })
}

export function setBindingOption(repo: string, key: string, value: string): Promise<BindingsView> {
  return act({ area: "game_settings", type: "set_binding_option", repo, key, value })
}

export function resetBindings(repo: string): Promise<BindingsView> {
  return act({ area: "game_settings", type: "reset_bindings", repo })
}
