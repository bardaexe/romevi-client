// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Saves: choosing, importing, moving and backing them up.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/saves.rs) and answers what it answers.

import { act } from "./backend"
import type { SaveBackedUp, SaveBackup, SaveSlot, SavesImported, SavesList, TransferSources, WgsScan } from "./types/saves"

export function getSavesList(repo: string): Promise<SavesList> {
  return act({ area: "saves", type: "saves_list", repo })
}

export function saveCheckpoint(name: string, source: string): Promise<null> {
  return act({ area: "saves", type: "checkpoint", name, source })
}

export function importSaveZip(path: string): Promise<string> {
  return act({ area: "saves", type: "import_save_zip", path })
}

export function scanWgsSaves(repo: string, folder: string): Promise<WgsScan> {
  return act({ area: "saves", type: "save_wgs_scan", repo, folder })
}

export function importWgsSaves(repo: string, folder: string, names: string[], at?: number): Promise<SavesImported> {
  return act({ area: "saves", type: "save_wgs_import", repo, folder, names, at })
}

export function scanTransferSaves(repo: string, folder?: string): Promise<TransferSources> {
  return act({ area: "saves", type: "save_transfer_scan", repo, folder })
}

export function importTransferSaves(repo: string, path: string, at?: number): Promise<SavesImported> {
  return act({ area: "saves", type: "save_transfer_import", repo, path, at })
}

export function getSaveSlots(repo: string): Promise<SaveSlot[]> {
  return act({ area: "saves", type: "save_slots", repo })
}

export function renameSaveSlot(repo: string, slot: string, name: string, at?: number): Promise<SaveBackedUp> {
  return act({ area: "saves", type: "save_rename", repo, slot, name, at })
}

export function getSavePicture(repo: string, slot: string): Promise<string | null> {
  return act({ area: "saves", type: "save_picture", repo, slot })
}

export function getSaveBackups(repo: string): Promise<SaveBackup[]> {
  return act({ area: "saves", type: "save_backups", repo })
}

export function restoreSaveBackup(repo: string, id: string, at?: number): Promise<SaveBackedUp> {
  return act({ area: "saves", type: "save_restore", repo, id, at })
}

export function exportSave(source: string, path: string): Promise<string> {
  return act({ area: "saves", type: "export_save", source, path })
}

export function deleteSave(path: string): Promise<null> {
  return act({ area: "saves", type: "delete_save", path })
}
