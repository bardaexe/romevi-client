// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Mods: the mods folder, Vice Mods VI and ReShade.
// Each function sends one of the launcher's actions (launcher/actions.rs) and answers what it answers.

import { act } from "./backend"
import type { ReshadeLook, ViceModsLink, ViceModsView } from "./types/mods"

export function addMod(path: string): Promise<string> {
  return act({ type: "mod_add", path })
}

export function setModOn(entry: string, on: boolean): Promise<unknown> {
  return act({ type: "mod_set_on", entry, on })
}

export function removeMod(entry: string): Promise<unknown> {
  return act({ type: "mod_remove", entry })
}

export function getViceMods(refresh?: boolean): Promise<ViceModsView> {
  return act({ type: "vice_mods", refresh })
}

export function installViceMods(): Promise<unknown> {
  return act({ type: "vice_mods_install" })
}

export function openViceMods(): Promise<unknown> {
  return act({ type: "vice_mods_open" })
}

export function sendViceModsLink(link: ViceModsLink): Promise<unknown> {
  return act({ type: "vice_mods_send", link })
}

export function setViceModsPreset(repo: string, preset: string | null): Promise<unknown> {
  return act({ type: "vice_mods_preset", repo, preset })
}

export function openViceModsFolder(repo: string): Promise<unknown> {
  return act({ type: "vice_mods_folder", repo })
}

export function checkReshade(again?: boolean): Promise<unknown> {
  return act({ type: "reshade_check", again })
}

export function installReshade(repo: string): Promise<unknown> {
  return act({ type: "reshade_install", repo })
}

export function setReshadeOn(repo: string, on: boolean): Promise<unknown> {
  return act({ type: "reshade_set_on", repo, on })
}

export function removeReshade(repo: string): Promise<unknown> {
  return act({ type: "reshade_remove", repo })
}

export function setReshadePackage(repo: string, name: string, on: boolean): Promise<unknown> {
  return act({ type: "reshade_package", repo, name, on })
}

export function setReshadeLook(repo: string, look: ReshadeLook): Promise<unknown> {
  return act({ type: "reshade_look", repo, look })
}
