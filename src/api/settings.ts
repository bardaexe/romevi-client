// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's own settings.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/settings.rs) and answers what it answers.

import { act, backend } from "./backend"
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

/** Whether a server may do `kind` (`what`: which site) from now on; a game playing there hears it within seconds. */
export function changePermission(server: string, kind: string, what: string | undefined, allow: boolean): Promise<null> {
  return act({ area: "settings", type: "change_permission", server, kind, ...(what ? { what } : {}), allow })
}

/** What was allowed for this visit only is allowed no more. */
export function takePermissionBack(server: string, kind: string, what: string | undefined): Promise<null> {
  return act({ area: "settings", type: "take_permission_back", server, kind, ...(what ? { what } : {}) })
}

/** Every answer kept here about a server goes: its next join asks again. */
export function forgetServer(server: string): Promise<null> {
  return act({ area: "settings", type: "forget_server", server })
}

/** Ends a recording of the player that runs now; the game hears it within half a second. */
export function endCapture(server: string, id: number): Promise<null> {
  return act({ area: "settings", type: "end_capture", server, id })
}

/** Forgets the player's access to Vice Mods, where the launcher downloads servers' mods for them. */
export function signOutViceMods(): Promise<null> {
  return act({ area: "settings", type: "sign_out_vice_mods" })
}

/** Checks the player's token at Vice Mods and keeps it on this PC; an error says why it does not. */
export async function saveViceModsToken(token: string): Promise<null> {
  return (await backend()).saveViceModsToken(token)
}
