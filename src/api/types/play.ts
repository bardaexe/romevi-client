// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Starting a build and joining a server.

import type { JoinReply } from "./permissions"
import type { SaveChoice } from "./saves"

export interface PlayChoice {
  options: { title: string; detail: string }[]
  recommended: number | null
}

export type PlayNext = { next: "presets"; choice: PlayChoice } | { next: "saves" } | { next: "started" } | { next: "switching" } | { next: "telemetry_notice" } | { next: "vicemods_signin" } | { next: "other_mods"; mods: string[]; viper: boolean; server: string } | { next: "restart"; server: string; why: string | null } | { next: "join"; server: string }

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
  /** Yes to what the last join asked (`other_mods`, `restart`, `join`); `restart`: the window said that the game restarts. */
  | { type: "hold_mods_back"; restart: boolean }
  | { type: "join_server"; id: string; repo?: string | null }
  /** Starts the installed channel build into the server running on this PC; refused when none answers. */
  | { type: "join_local"; repo?: string | null }
  /** Starts the installed channel build into a server on the home network; refused when it does not answer. */
  | { type: "join_lan"; address: string; repo?: string | null }
  /** The player's answer to the question before a join. */
  | ({ type: "join_answer" } & JoinReply)
  /** Starts it into the server just looked at there; `agreed`: the fingerprint the player said yes to. */
  | { type: "join_address"; address: string; agreed: string | null; repo?: string | null }
  /** Takes an address off Direct connect's list. */
  | { type: "forget_address"; address: string }
  /** Developer mode: starts the installed channel build as the plain game, without the framework or a server. */
  | { type: "play_single_player"; repo: string }
