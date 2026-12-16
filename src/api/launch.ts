// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// How a build starts: graphics, launch switches, presets, add-ons.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/launch.rs) and answers what it answers.

import { act } from "./backend"
import type { AddonView, Graphics, ScriptOptions, SwitchGuide } from "./types/launch"

export function setDefaultGraphics(graphics: Graphics): Promise<null> {
  return act({ area: "launch", type: "set_default_graphics", graphics })
}

export function setProjectGraphics(repo: string, graphics: Graphics | null): Promise<null> {
  return act({ area: "launch", type: "set_project_graphics", repo, graphics })
}

export function setProjectKeepGameSettings(repo: string, value: boolean): Promise<null> {
  return act({ area: "launch", type: "set_project_keep_game_settings", repo, value })
}

export function setProjectArgs(repo: string, value: string | null): Promise<null> {
  return act({ area: "launch", type: "set_project_args", repo, value })
}

export function setProjectSwitches(repo: string, value: string | null): Promise<null> {
  return act({ area: "launch", type: "set_project_switches", repo, value })
}

export function applyAdvice(repo: string, id: string): Promise<null> {
  return act({ area: "launch", type: "apply_advice", repo, id })
}

export function setScriptOption(repo: string, option: keyof ScriptOptions, enabled: boolean): Promise<null> {
  return act({ area: "launch", type: "set_script_option", repo, option, enabled })
}

export function getAddons(repo: string): Promise<AddonView[]> {
  return act({ area: "launch", type: "addons", repo })
}

export function setAddon(repo: string, id: string, on: boolean, confirmed?: boolean): Promise<null> {
  return act({ area: "launch", type: "addon_set", repo, id, on, confirmed })
}

export function savePreset(repo: string, name: string, includeSwitches: boolean): Promise<string> {
  return act({ area: "launch", type: "save_preset", repo, name, include_switches: includeSwitches })
}

export function applyPreset(repo: string, name: string | null): Promise<string> {
  return act({ area: "launch", type: "apply_preset", repo, name })
}

export function deletePreset(repo: string, name: string): Promise<null> {
  return act({ area: "launch", type: "delete_preset", repo, name })
}

export function importPresetFile(repo: string, path: string): Promise<string> {
  return act({ area: "launch", type: "import_preset_file", repo, path })
}

export function importPresetText(repo: string, text: string): Promise<string> {
  return act({ area: "launch", type: "import_preset_text", repo, text })
}

export function exportPreset(name: string, path: string): Promise<null> {
  return act({ area: "launch", type: "export_preset", name, path })
}

export function getPresetText(name: string): Promise<string> {
  return act({ area: "launch", type: "preset_text", name })
}

export function getDetectedPreset(repo: string): Promise<string | null> {
  return act({ area: "launch", type: "detected_preset", repo })
}

export function getSwitchGuide(repo: string): Promise<SwitchGuide | null> {
  return act({ area: "launch", type: "switch_guide", repo })
}
