// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Saves: choosing, importing, moving and backing them up.

export interface SaveOption {
  title: string
  detail: string
  kind: "continue" | "fresh" | "copy"
  path: string | null
  source: string | null
  /** Where this choice's save is: the active save's folder, where new profiles go, or the copy's. */
  folder?: string | null
}

export interface SavesList {
  has_current: boolean
  this_build: SaveOption[]
  other_builds: SaveOption[]
  favorites: SaveOption[]
}

/** A slot of an Xbox save folder (save_wgs.rs); `modified` in Unix seconds. */
export interface WgsSlot {
  name: string
  display: string
  modified: number | null
  bytes: number
  /** This build's save has a slot of that name, which importing replaces. */
  replaces: boolean
}

export interface WgsScan {
  folder: string
  slots: WgsSlot[]
  skipped: { name: string; reason: "missing" | "damaged" | "unsupported" }[]
}

/** A copy of a build's save, made before an import, a restore or a rename changed it; `at` in Unix seconds. */
export interface SaveBackup {
  id: string
  at: number
  /** modded: the saves Vice Mods VI's larp loader kept in the build's folder, copied before an update or removal. */
  reason: "import" | "restore" | "rename" | "modded"
  bytes: number
}

/** A folder another launcher keeps the game's saves in (save_transfer.rs); `newest` in Unix seconds. */
export interface SaveSource {
  /** Its title folder (`…952987A`), sent back to import from it. */
  path: string
  kind: "larp" | "larp_env" | "ignition" | "fork" | "folder"
  /** The folder's own name, for a larp fork or a picked folder. */
  name: string
  saves: number
  newest: number | null
  bytes: number
  /** How many of its slots replace one of this build's. */
  replaces: number
  /** It has a `storage` folder, copied with the saves. */
  storage: boolean
}

/** A slot of a build's active save; `modified` in Unix seconds. */
export interface SaveSlot {
  /** Its folder below `saves`, sent back to rename it or read its picture. */
  id: string
  /** The name the game shows. */
  display: string
  modified: number | null
  bytes: number
}

export type SaveChoice = { kind: "continue" } | { kind: "fresh" } | { kind: "copy"; path: string }

/** What an import of saves answers: the backup taken first, and how many saves came in. */
export interface SavesImported {
  backup: string | null
  imported: number
}

/** What a change to the saves answers: the backup taken first (null when nothing changed). */
export interface SaveBackedUp {
  backup: string | null
}

/** Another launcher's saves found on this PC (save_transfer.rs). */
export interface TransferSources {
  sources: SaveSource[]
}

/** What the window can ask the launcher to do about saves: choosing, importing, moving and backing them up (the `act` command). */
export type SavesAction =
  | { type: "saves_list"; repo: string }
  | { type: "checkpoint"; name: string; source: string }
  | { type: "import_save_zip"; path: string }
  | { type: "save_wgs_scan"; repo: string; folder: string }
  | { type: "save_wgs_import"; repo: string; folder: string; names: string[]; at?: number }
  | { type: "save_transfer_scan"; repo: string; folder?: string }
  | { type: "save_transfer_import"; repo: string; path: string; at?: number }
  | { type: "save_slots"; repo: string }
  | { type: "save_rename"; repo: string; slot: string; name: string; at?: number }
  | { type: "save_picture"; repo: string; slot: string }
  | { type: "save_backups"; repo: string }
  | { type: "save_restore"; repo: string; id: string; at?: number }
  | { type: "export_save"; source: string; path: string }
  | { type: "delete_save"; path: string }
