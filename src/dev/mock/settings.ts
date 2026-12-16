// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's own settings in the mock.

import type { Action } from "@/lib/types"
import { PACKS } from "./languages"
import { CHANGED, SKIP, state } from "./state"

/** The settings actions, as the launcher answers them; SKIP for another area's action. */
export async function actSettings(a: Action): Promise<unknown> {
  switch (a.type) {
    case "set_discord_presence":
      state.discordPresence = a.value
      break
    case "set_gameplay_telemetry":
      state.gameplayTelemetry = a.value
      break
    case "set_settings":
      if (a.patch.warm_before_play != null) state.warm = a.patch.warm_before_play
      if (a.patch.play_on_open != null) state.playOnOpen = a.patch.play_on_open
      if (a.patch.ingame_bar != null) state.ingameBar = a.patch.ingame_bar
      if (a.patch.quit_hotkey != null) state.quitHotkey = a.patch.quit_hotkey
      if (a.patch.pages_strict_handles != null) state.pagesStrictHandles = a.patch.pages_strict_handles
      if (a.patch.proxy_url != null) state.proxyUrl = a.patch.proxy_url
      break
    case "accept_notice":
      state.notice = true
      break
    case "set_language":
      state.language = a.language
      break
    case "set_system_languages":
      state.systemLanguages = a.languages
      break
    case "language_window": {
      const load = PACKS[a.tag]
      if (!load) throw new Error(`Unknown language: ${a.tag}`)
      return (await load()).default.window
    }
    case "import_language":
    case "remove_language":
    case "export_language_template":
      throw new Error("The browser preview has no files: try this in the launcher.")
    case "set_update_warning":
      state.skipUpdateWarning = !a.show
      break
    case "set_save_protection":
      state.saveProtection = a.enabled
      break
    case "acknowledge":
      if (!state.acknowledged.includes(a.id)) state.acknowledged = [...state.acknowledged, a.id]
      break
    case "set_mac_runner":
      state.macRunner = a.runner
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
