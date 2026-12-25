// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's own settings.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/settings.rs) and answers what it answers.

import { act } from "./backend"
import type { MacRunnerChoice, ResponsibilityId, SettingsPatch } from "./types/settings"
import type { MessageTree } from "@/i18n/types"

export function setUpdateWarning(show: boolean): Promise<null> {
  return act({ area: "settings", type: "set_update_warning", show })
}

export function setSaveProtection(enabled: boolean): Promise<null> {
  return act({ area: "settings", type: "set_save_protection", enabled })
}

export function acknowledge(id: ResponsibilityId): Promise<null> {
  return act({ area: "settings", type: "acknowledge", id })
}

/** Changes the plain settings `patch` names; the others stay. */
export function setSettings(patch: SettingsPatch): Promise<null> {
  return act({ area: "settings", type: "set_settings", patch })
}

export function chooseInstallDir(path: string): Promise<null> {
  return act({ area: "settings", type: "choose_install_dir", path })
}

export function resetInstallDir(): Promise<null> {
  return act({ area: "settings", type: "use_default_install_dir" })
}

export function chooseCacheDir(path: string): Promise<null> {
  return act({ area: "settings", type: "choose_cache_dir", path })
}

export function resetCacheDir(): Promise<null> {
  return act({ area: "settings", type: "use_default_cache_dir" })
}

export function chooseSavesDir(path: string): Promise<null> {
  return act({ area: "settings", type: "choose_saves_dir", path })
}

export function resetSavesDir(): Promise<null> {
  return act({ area: "settings", type: "use_default_saves_dir" })
}

export function confirmMove(answer: "move" | "keep" | "cancel"): Promise<null> {
  return act({ area: "settings", type: "confirm_move", answer })
}

export function acceptNotice(): Promise<null> {
  return act({ area: "settings", type: "accept_notice" })
}

export function downloadNvidiaFiles(): Promise<null> {
  return act({ area: "settings", type: "get_nvidia_files" })
}

export function setFsrDll(path: string | null): Promise<null> {
  return act({ area: "settings", type: "set_fsr_dll", path })
}

export function setMacRunner(runner: MacRunnerChoice): Promise<null> {
  return act({ area: "settings", type: "set_mac_runner", runner })
}

export function setLanguage(language: string | null): Promise<null> {
  return act({ area: "settings", type: "set_language", language })
}

export function importLanguage(path: string): Promise<string> {
  return act({ area: "settings", type: "import_language", path })
}

export function removeLanguage(tag: string): Promise<null> {
  return act({ area: "settings", type: "remove_language", tag })
}

export function exportLanguageTemplate(path: string, window: unknown): Promise<string> {
  return act({ area: "settings", type: "export_language_template", path, window })
}

export function getLanguageWindow(tag: string): Promise<MessageTree> {
  return act({ area: "settings", type: "language_window", tag })
}

export function setSystemLanguages(languages: string[]): Promise<null> {
  return act({ area: "settings", type: "set_system_languages", languages })
}

export function setDiscordPresence(value: boolean): Promise<null> {
  return act({ area: "settings", type: "set_discord_presence", value })
}

/** Discord also shows the server played on, and friends may join it. */
export function setDiscordServer(value: boolean): Promise<null> {
  return act({ area: "settings", type: "set_discord_server", value })
}

/** The player accepted what ROME VI records on servers (src/features/shared/telemetry-notice.tsx). */
export function acceptTelemetryNotice(): Promise<null> {
  return act({ area: "settings", type: "accept_telemetry_notice" })
}

/** Forgets the player's kept answer about a server's files: the next join asks again. */
export function forgetAssets(server: string): Promise<null> {
  return act({ area: "settings", type: "forget_assets", server })
}

/** Forgets the player's answer about a site for a server's pages (every answer for that server with none). */
export function forgetSite(server: string, site: string | null): Promise<null> {
  return act({ area: "settings", type: "forget_site", server, site })
}

/** Forgets the player's answer about screenshots or the microphone for a server (every answer for that server with none). */
export function forgetCapture(server: string, kind: string | null): Promise<null> {
  return act({ area: "settings", type: "forget_capture", server, kind })
}

/** Ends a recording of the player that runs now; the game hears it within half a second. */
export function endCapture(server: string, id: number): Promise<null> {
  return act({ area: "settings", type: "end_capture", server, id })
}
