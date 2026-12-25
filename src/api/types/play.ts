// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Starting a build and joining a server.

import type { SaveChoice } from "./saves"

/** A profile field a server may ask for, in the order they are shown. */
export type ProfileField = "avatar" | "username" | "nickname" | "email" | "about" | "screenshots"

/** A server's profile prompt: the game shows the same one, and an answer in either settles both. */
export interface ProfilePrompt {
  /** The portal's request id. */
  id: string
  /** The server's name as the portal lists it. */
  server: string
  fields: ProfileField[]
  email_verified: boolean
  /** Seconds left to answer when the snapshot was taken. */
  expires_in: number
}

/** The player's answer (main.rs profile_answer): the fields shared, "Don't ask again", or closed (`dismiss`). */
export interface ProfileAnswer {
  id: string
  share: ProfileField[]
  never_ask: boolean
  dismiss: boolean
}

/**
 * A join waits for the player to say whether to download a server's files
 * (src-tauri/src/online/asset_prompt.rs). The server is named as the launcher knows it (the
 * portal's listing, or its address), never by text the server sent.
 */
export interface AssetsPrompt {
  id: string
  /** The key the answer is kept under (forget_assets takes it). */
  server: string
  name: string
  /** The bytes this PC lacks, in `files` files. */
  download_bytes: number
  files: number
  /** The server's files in all. */
  total_bytes: number
  /** Free bytes on the drive the files go to; null when it cannot be read. */
  free_bytes: number | null
  /** The game asks, while it plays on the server (it shows the same question): no join to cancel. */
  in_game: boolean
}

/** One server's kept answer about its files: `server` is the key forget_assets takes; a yes holds while the server's files in all stay within `approved_bytes`. */
export interface AssetConsent {
  server: string
  name: string
  allow: boolean
  approved_bytes: number
}

/** The player's answer: download (once, or remembered for the server with `remember`), join without them, or cancel the join. */
export type AssetsChoice = "download" | "without" | "cancel"

export interface PlayChoice {
  options: { title: string; detail: string }[]
  recommended: number | null
}

export type PlayNext = { next: "presets"; choice: PlayChoice } | { next: "saves" } | { next: "started" } | { next: "switching" } | { next: "telemetry_notice" } | { next: "vicemods_signin" } | { next: "other_mods"; mods: string[]; server: string } | { next: "restart"; server: string }

/** What the window can ask the launcher to do about starting a build and joining a server (the `act` command). */
export type PlayAction =
  | { type: "cancel_autoplay" }
  | { type: "play"; repo: string }
  | { type: "confirm_preset"; repo: string; index: number | null }
  | { type: "start_with_save"; repo: string; choice: SaveChoice }
  | { type: "warm"; repo: string }
  | { type: "prepare_shaders"; repo: string }
  | { type: "set_project_shaders"; repo: string; before_play: boolean; pipelines: boolean }
  | { type: "open_own_launcher"; repo: string }
  /** One server by its portal id (Join, a romevi://connect link): its page, for the player to confirm. */
  | { type: "server_info"; id: string }
  /** Starts the installed channel build (`repo`, else the safest one installed) into a server. */
  | { type: "leave_server" }
  /** Yes to the restart the last join asked about (`other_mods`, `restart`). */
  | { type: "hold_mods_back" }
  | { type: "join_server"; id: string; repo?: string | null }
  /** Starts the installed channel build into the server running on this PC; refused when none answers. */
  | { type: "join_local"; repo?: string | null }
  /** Starts the installed channel build into a server on the home network; refused when it does not answer. */
  | { type: "join_lan"; address: string; repo?: string | null }
  /** The player's answer to the question before a join downloads a server's files. */
  | { type: "assets_answer"; id: string; answer: AssetsChoice; remember: boolean }
  /** Developer mode: starts the installed channel build as the plain game, without the framework or a server. */
  | { type: "play_single_player"; repo: string }
