// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's own settings.
// Each function sends one of the launcher's actions (launcher/actions.rs) and answers what it answers.

import { act } from "./backend"
import type { MacRunnerChoice, ResponsibilityId, SettingsPatch } from "./types/settings"
import type { MessageTree } from "@/i18n/types"

export function setUpdateWarning(show: boolean): Promise<unknown> {
  return act({ type: "set_update_warning", show })
}

export function setSaveProtection(enabled: boolean): Promise<unknown> {
  return act({ type: "set_save_protection", enabled })
}

export function acknowledge(id: ResponsibilityId): Promise<unknown> {
  return act({ type: "acknowledge", id })
}

/** Changes the plain settings `patch` names; the others stay. */
export function setSettings(patch: SettingsPatch): Promise<unknown> {
  return act({ type: "set_settings", patch })
}

export function chooseInstallDir(path: string): Promise<unknown> {
  return act({ type: "choose_install_dir", path })
}

export function resetInstallDir(): Promise<unknown> {
  return act({ type: "use_default_install_dir" })
}

export function chooseCacheDir(path: string): Promise<unknown> {
  return act({ type: "choose_cache_dir", path })
}

export function resetCacheDir(): Promise<unknown> {
  return act({ type: "use_default_cache_dir" })
}

export function chooseSavesDir(path: string): Promise<unknown> {
  return act({ type: "choose_saves_dir", path })
}

export function resetSavesDir(): Promise<unknown> {
  return act({ type: "use_default_saves_dir" })
}

export function confirmMove(answer: "move" | "keep" | "cancel"): Promise<unknown> {
  return act({ type: "confirm_move", answer })
}

export function acceptNotice(): Promise<unknown> {
  return act({ type: "accept_notice" })
}

export function downloadNvidiaFiles(): Promise<unknown> {
  return act({ type: "get_nvidia_files" })
}

export function setFsrDll(path: string | null): Promise<unknown> {
  return act({ type: "set_fsr_dll", path })
}

export function setMacRunner(runner: MacRunnerChoice): Promise<unknown> {
  return act({ type: "set_mac_runner", runner })
}

export function setLanguage(language: string | null): Promise<unknown> {
  return act({ type: "set_language", language })
}

export function importLanguage(path: string): Promise<unknown> {
  return act({ type: "import_language", path })
}

export function removeLanguage(tag: string): Promise<unknown> {
  return act({ type: "remove_language", tag })
}

export function exportLanguageTemplate(path: string, window: unknown): Promise<unknown> {
  return act({ type: "export_language_template", path, window })
}

export function getLanguageWindow(tag: string): Promise<MessageTree> {
  return act({ type: "language_window", tag })
}

export function setSystemLanguages(languages: string[]): Promise<unknown> {
  return act({ type: "set_system_languages", languages })
}

export function setDiscordPresence(value: boolean): Promise<unknown> {
  return act({ type: "set_discord_presence", value })
}

export function setGameplayTelemetry(value: boolean): Promise<unknown> {
  return act({ type: "set_gameplay_telemetry", value })
}
