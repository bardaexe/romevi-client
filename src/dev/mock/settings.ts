// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's own settings in the mock.

import type { Action } from "@/lib/types"
import { PACKS } from "./languages"
import { CHANGED, SKIP, state } from "./state"

/** The settings actions, as the launcher answers them; SKIP for another area's action. */
export async function actSettings(action: Action): Promise<unknown> {
  switch (action.type) {
    case "set_discord_presence":
      state.discordPresence = action.value
      break
    case "set_discord_server":
      state.discordServer = action.value
      break
    case "accept_telemetry_notice":
      state.telemetryNotice = true
      break
    case "change_permission":
      state.serverPermissions = state.serverPermissions.map((entry) => entry.server !== action.server
        ? entry
        : action.kind === "files"
          ? { ...entry, files_bytes: null }
          : action.kind === "mods"
          ? { ...entry, mods: null }
          : { ...entry, answers: entry.answers.map((answer) => (answer.kind === action.kind && answer.what === action.what ? { ...answer, allowed: action.allow, visit: false } : answer)) })
      break
    case "sign_out_vice_mods":
      state.viceModsSignedIn = false
      break
    case "take_permission_back":
      state.serverPermissions = state.serverPermissions.map((entry) => entry.server !== action.server
        ? entry
        : { ...entry, answers: entry.answers.filter((answer) => !(answer.visit && answer.kind === action.kind && answer.what === action.what)) })
      break
    case "forget_server":
      state.serverPermissions = state.serverPermissions.filter((entry) => entry.server !== action.server)
      break
    case "end_capture":
      state.capturesRunning = state.capturesRunning.filter((one) => one.server !== action.server || one.id !== action.id)
      break
    case "set_settings":
      if (action.patch.warm_before_play != null) state.warm = action.patch.warm_before_play
      if (action.patch.play_on_open != null) state.playOnOpen = action.patch.play_on_open
      if (action.patch.ingame_bar != null) state.ingameBar = action.patch.ingame_bar
      if (action.patch.quit_hotkey != null) state.quitHotkey = action.patch.quit_hotkey
      if (action.patch.pages_strict_handles != null) state.pagesStrictHandles = action.patch.pages_strict_handles
      if (action.patch.proxy_url != null) state.proxyUrl = action.patch.proxy_url
      if (action.patch.server_assets != null) state.serverAssets = { ...state.serverAssets, choice: action.patch.server_assets }
      if (action.patch.asset_cache_gb != null) state.serverAssets = { ...state.serverAssets, cache_gb: action.patch.asset_cache_gb }
      if (action.patch.voice != null) state.voice = action.patch.voice
      if (action.patch.overlay != null) state.overlay = action.patch.overlay
      break
    case "accept_notice":
      state.notice = true
      break
    case "set_language":
      state.language = action.language
      break
    case "set_system_languages":
      state.systemLanguages = action.languages
      break
    case "language_window": {
      const load = PACKS[action.tag]
      if (!load) throw new Error(`Unknown language: ${action.tag}`)
      return (await load()).default.window
    }
    case "import_language":
    case "remove_language":
    case "export_language_template":
      throw new Error("The browser preview has no files: try this in the launcher.")
    case "set_update_warning":
      state.skipUpdateWarning = !action.show
      break
    case "set_save_protection":
      state.saveProtection = action.enabled
      break
    case "acknowledge":
      if (!state.acknowledged.includes(action.id)) state.acknowledged = [...state.acknowledged, action.id]
      break
    case "set_mac_runner":
      state.macRunner = action.runner
      break
    case "get_nvidia_files":
      break
    case "set_fsr_dll":
      break
    default:
      return SKIP
  }
  return CHANGED
}
