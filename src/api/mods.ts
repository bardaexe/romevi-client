// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Mods: the mods folder, Vice Mods VI and ReShade.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/mods.rs) and answers what it answers.

import { act } from "./backend"
import type { ReshadeLook, ViceModsLink, ViceModsView } from "./types/mods"

export function addMod(path: string): Promise<string> {
  return act({ area: "mods", type: "mod_add", path })
}

export function setModOn(entry: string, on: boolean): Promise<null> {
  return act({ area: "mods", type: "mod_set_on", entry, on })
}

export function removeMod(entry: string): Promise<null> {
  return act({ area: "mods", type: "mod_remove", entry })
}

export function getViceMods(refresh?: boolean): Promise<ViceModsView> {
  return act({ area: "mods", type: "vice_mods", refresh })
}

export function installViceMods(): Promise<null> {
  return act({ area: "mods", type: "vice_mods_install" })
}

export function openViceMods(): Promise<null> {
  return act({ area: "mods", type: "vice_mods_open" })
}

export function sendViceModsLink(link: ViceModsLink): Promise<null> {
  return act({ area: "mods", type: "vice_mods_send", link })
}

export function setViceModsPreset(repo: string, preset: string | null): Promise<null> {
  return act({ area: "mods", type: "vice_mods_preset", repo, preset })
}

export function openViceModsFolder(repo: string): Promise<null> {
  return act({ area: "mods", type: "vice_mods_folder", repo })
}

export function checkReshade(again?: boolean): Promise<null> {
  return act({ area: "mods", type: "reshade_check", again })
}

export function installReshade(repo: string): Promise<null> {
  return act({ area: "mods", type: "reshade_install", repo })
}

export function setReshadeOn(repo: string, on: boolean): Promise<null> {
  return act({ area: "mods", type: "reshade_set_on", repo, on })
}

export function removeReshade(repo: string): Promise<null> {
  return act({ area: "mods", type: "reshade_remove", repo })
}

export function setReshadePackage(repo: string, name: string, on: boolean): Promise<null> {
  return act({ area: "mods", type: "reshade_package", repo, name, on })
}

export function setReshadeLook(repo: string, look: ReshadeLook): Promise<null> {
  return act({ area: "mods", type: "reshade_look", repo, look })
}
