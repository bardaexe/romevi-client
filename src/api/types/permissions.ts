// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// What servers may do, asked before a join (src-tauri/src/online/permissions.rs, join_prompt.rs).

/** One thing a server asks to be allowed, with its resources' reasons in the server's own words. */
export interface Wish {
  kind: "microphone" | "screen" | "screenshots" | "profile" | "late_files" | "site"
  /** Which one: the profile field, or the site. */
  what?: string
  reasons: { resource: string; reason: string }[]
  /** How many more resources want it. */
  more: number
}

/** For the server, until the game leaves it, or not. */
export type PermissionChoice = "allow" | "visit" | "refuse"

/** Join without the files, download them this time, or without asking from now on. */
export type FilesChoice = "without" | "once" | "always"

/** One mod of a server's, as the launcher read it from the server: texts to show, never markup. */
export interface ServerMod {
  id: string
  name: string
  version: string
  creator: string
  license: string
  source: string
  /** Its page there; empty without one. */
  page: string
  /** Runs on the player's PC, unlike files the game loads. */
  program: boolean
  size: number
  /** Why it is asked about; null: the player allowed it before. */
  news: "new" | "changed" | null
  /** The portal's form to report it. */
  report: string
}

/** The join that waits for the player's answer. The server is named as the launcher knows it, never by text it sent. */
export interface JoinPrompt {
  id: string
  name: string
  /** The files to download, when that needs a yes. */
  files: {
    /** The bytes this PC lacks, in `files` files. */
    download_bytes: number
    files: number
    /** The server's files in all. */
    total_bytes: number
    /** Free bytes on the drive the files go to; null when it cannot be read. */
    free_bytes: number | null
  } | null
  wishes: Wish[]
  /** The player confirmed their email address; without that no server can get it. */
  email_verified: boolean
  /** The game runs and restarts to join, as things are now: this changes while the prompt is open. */
  restart: boolean
  /** The server's mods, when they need a yes: joining allows all of them. */
  mods: { list: ServerMod[]; download_bytes: number; free_bytes: number | null } | null
  /** The programs a game ended right after loading; joining tries them again. */
  try_again: string | null
  /** A mod comes only with the player's token for Vice Mods: there is none, or it ended. Joining goes on once it is saved. */
  vice_mods: "missing" | "ended" | null
  /** The most a server may send while the player plays, on one visit. */
  late_files_limit: number
}

export interface WishAnswer {
  kind: Wish["kind"]
  what?: string
  choice: PermissionChoice
}

/** The player's answer; `cancel`: no join, and nothing is kept. */
export interface JoinReply {
  id: string
  cancel: boolean
  files: FilesChoice | null
  wishes: WishAnswer[]
  /** What the window said of a restart when the player answered: a yes is to that alone. */
  restart: boolean
}

/** One server's answers: `server` is the key the actions take. */
export interface ServerPermissions {
  server: string
  name: string
  /** `visit`: allowed until the game leaves the server. */
  answers: { kind: Wish["kind"]; what?: string; allowed: boolean; visit: boolean }[]
  /** The size a join may download without asking. */
  files_bytes: number | null
  /** The server's mods the player allows, all of them together. */
  mods: { count: number; programs: number } | null
  /** When it last took a screenshot, in Unix seconds. */
  last_screenshot: number | null
  /** The bytes of files that came while playing on this visit. */
  late_files_bytes: number | null
}

/** A recording of the player that runs now; `server` and `id` are what end_capture takes. */
export interface RunningCapture {
  server: string
  id: number
  name: string
  kind: string
  /** When it started, in Unix seconds. */
  since: number
}

export type ProfileField = "email" | "about"

/** Which servers get the player's email address and about text, as the portal keeps it. */
export interface ProfileShares {
  email_verified: boolean
  servers: { server_id: string; name: string; fields: Partial<Record<string, "shared" | "refused" | "never">> }[]
}
