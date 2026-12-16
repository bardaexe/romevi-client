// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The browser mock's Xbox save folder import, saves from another launcher, this build's slots and
// save backups (save_wgs.rs, save_transfer.rs, saves.rs).

import type { Action, SaveBackup, SaveSlot, SaveSource, WgsScan } from "@/lib/types"
import { CHANGED, SKIP } from "./state"

/** Milliseconds in a second. */
const MS_PER_SECOND = 1000
/** The longest slot name the launcher takes, in characters. */
const LONGEST_SLOT_NAME = 200

const now = () => Math.floor(Date.now() / MS_PER_SECOND)

const backups: SaveBackup[] = [{ id: "1764590400-import", at: 1764590400, reason: "import", bytes: 2_310_144 }]

/** `?wgs=empty` shows a folder with nothing to import. */
export function mockWgsScan(folder: string): WgsScan {
  if (new URLSearchParams(location.search).get("wgs") === "empty") return { folder, slots: [], skipped: [] }
  return {
    folder,
    slots: [
      { name: "Slot01", display: "Leonida Keys", modified: now() - 3_600 * 5, bytes: 1_843_200, replaces: true },
      { name: "Slot02", display: "Vice City", modified: now() - 86_400 * 3, bytes: 1_712_128, replaces: false },
      { name: "Autosave", display: "Autosave", modified: now() - 86_400 * 9, bytes: 1_650_688, replaces: false },
    ],
    skipped: [{ name: "Slot03", reason: "missing" }],
  }
}

export function mockWgsImport(names: string[], at?: number) {
  const time = at ?? now()
  const backup = { id: `${time}-import`, at: time, reason: "import" as const, bytes: 2_310_144 }
  backups.unshift(backup)
  return { backup: backup.id, imported: names.length }
}

export function mockSaveBackups(): SaveBackup[] {
  return backups
}

export function mockSaveRestore(id: string, at?: number) {
  if (!backups.some((b) => b.id === id)) throw new Error("Could not restore the save backup: This save backup is missing.")
  const time = at ?? now()
  const kept = { id: `${time}-restore`, at: time, reason: "restore" as const, bytes: 2_310_144 }
  backups.unshift(kept)
  return { backup: kept.id }
}

/** `?transfer=empty` shows no other launcher's saves. */
export function mockTransferScan(folder?: string): { sources: SaveSource[] } {
  if (folder) {
    return { sources: [{ path: `${folder}\\data\\7952987A`, kind: "ignition", name: "Ignition", saves: 4, newest: now() - 3_600 * 2, bytes: 6_815_744, replaces: 1, storage: true }] }
  }
  if (new URLSearchParams(location.search).get("transfer") === "empty") return { sources: [] }
  return {
    sources: [
      { path: "C:\\Users\\player\\AppData\\Local\\larp\\data\\7952987A", kind: "larp", name: "", saves: 3, newest: now() - 86_400, bytes: 5_206_016, replaces: 1, storage: true },
    ],
  }
}

export function mockTransferImport(path: string, at?: number) {
  const found = [...mockTransferScan().sources, ...mockTransferScan("C:\\Games\\Ignition").sources].find((s) => s.path === path)
  if (!found) throw new Error("No saves were found in that folder.")
  const time = at ?? now()
  const backup = { id: `${time}-import`, at: time, reason: "import" as const, bytes: 2_310_144 }
  backups.unshift(backup)
  return { backup: backup.id, imported: found.saves }
}

const slots: SaveSlot[] = [
  { id: "0009000000000001\\00000000-0000-0000-0000-00007952987a\\Slot01~3f1c2a9e0b7d4c55", display: "Leonida Keys", modified: now() - 3_600 * 5, bytes: 1_843_200 },
  { id: "0009000000000001\\00000000-0000-0000-0000-00007952987a\\Autosave~9a8b7c6d5e4f3a21", display: "Autosave", modified: now() - 86_400, bytes: 1_650_688 },
]

/** `?slots=empty` shows a save with no slots yet. */
export function mockSaveSlots(): SaveSlot[] {
  return new URLSearchParams(location.search).get("slots") === "empty" ? [] : slots
}

export function mockSaveRename(id: string, name: string, at?: number) {
  const slot = slots.find((s) => s.id === id)
  if (!slot) throw new Error("Could not rename the slot: This slot is no longer in the save, or some of its files are missing.")
  const display = name.trim()
  if (!display || display.length > LONGEST_SLOT_NAME) throw new Error("Could not rename the slot: Use 1–200 characters for the name.")
  if (display === slot.display) return { backup: null }
  slot.display = display
  const time = at ?? now()
  const backup = { id: `${time}-rename`, at: time, reason: "rename" as const, bytes: 2_310_144 }
  backups.unshift(backup)
  return { backup: backup.id }
}

/** The first slot keeps a picture (a flat sample, as a data address like the launcher sends). */
export function mockSavePicture(id: string): string | null {
  if (id !== slots[0].id) return null
  const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180"><rect width="320" height="180" fill="#2a2433"/><rect y="120" width="320" height="60" fill="#3b3346"/></svg>'
  return `data:image/svg+xml;base64,${btoa(svg)}`
}

/** The saves actions, as the launcher answers them; SKIP for another area's action. */
export async function actSaves(action: Action): Promise<unknown> {
  switch (action.type) {
    case "saves_list":
      return {
        has_current: true,
        this_build: [
          { title: "Continue", detail: "Use this build's active save.", kind: "continue", path: null, source: "x", folder: "D:\\Downloads\\vodka\\data\\7952987A\\saves" },
          { title: "Start fresh", detail: "Begin a new game in a separate save profile.", kind: "fresh", path: null, source: null, folder: "D:\\Downloads\\vodka\\data\\profiles" },
          { title: "Previous save 1", detail: "Starts from a copy of an earlier save.", kind: "copy", path: "p1", source: "p1", folder: "D:\\Downloads\\vodka\\data\\profiles\\1765400000\\7952987A\\saves" },
        ],
        other_builds: [],
        favorites: [{ title: "Intro complete", detail: "Starts from a copy of this checkpoint.", kind: "copy", path: "c1", source: null }],
      }
    case "save_wgs_scan":
      return mockWgsScan(action.folder)
    case "save_wgs_import":
      return mockWgsImport(action.names, action.at)
    case "save_transfer_scan":
      return mockTransferScan(action.folder)
    case "save_transfer_import":
      return mockTransferImport(action.path, action.at)
    case "save_slots":
      return mockSaveSlots()
    case "save_rename":
      return mockSaveRename(action.slot, action.name, action.at)
    case "save_picture":
      return mockSavePicture(action.slot)
    case "save_backups":
      return mockSaveBackups()
    case "save_restore":
      return mockSaveRestore(action.id, action.at)
    default:
      return SKIP
  }
  return CHANGED
}
