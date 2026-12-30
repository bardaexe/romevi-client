// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Starting a build and joining a server.
// Each function sends one of the launcher's actions (src-tauri/src/api/actions/play.rs) and answers what it answers.

import { act } from "./backend"
import type { ServerJoinable } from "./types/online"
import type { JoinReply } from "./types/permissions"
import type { PlayNext } from "./types/play"
import type { SaveChoice } from "./types/saves"

export function cancelAutoplay(): Promise<null> {
  return act({ area: "play", type: "cancel_autoplay" })
}

export function playProject(repo: string): Promise<PlayNext> {
  return act({ area: "play", type: "play", repo })
}

export function confirmPreset(repo: string, index: number | null): Promise<PlayNext> {
  return act({ area: "play", type: "confirm_preset", repo, index })
}

export function startWithSave(repo: string, choice: SaveChoice): Promise<null> {
  return act({ area: "play", type: "start_with_save", repo, choice })
}

export function warmProject(repo: string): Promise<null> {
  return act({ area: "play", type: "warm", repo })
}

export function prepareShaders(repo: string): Promise<null> {
  return act({ area: "play", type: "prepare_shaders", repo })
}

export function setProjectShaders(repo: string, beforePlay: boolean, pipelines: boolean): Promise<null> {
  return act({ area: "play", type: "set_project_shaders", repo, before_play: beforePlay, pipelines })
}

export function openOwnLauncher(repo: string): Promise<null> {
  return act({ area: "play", type: "open_own_launcher", repo })
}

/** One server by its portal id (Join, a romevi://connect link): its page, for the player to confirm. */
export function getServerInfo(id: string): Promise<ServerJoinable> {
  return act({ area: "play", type: "server_info", id })
}

/** Starts the installed channel build (`repo`, else the safest one installed) into a server. */
export function joinServer(id: string, repo?: string | null): Promise<PlayNext> {
  return act({ area: "play", type: "join_server", id, repo })
}

/** Takes the game that plays on a server back to single player; `play` says how far it got. */
/** The player agreed that the game another launcher started restarts, without their other mods if there are any. */
export function holdModsBack(restart: boolean): Promise<null> {
  return act({ area: "play", type: "hold_mods_back", restart })
}

export function leaveServer(): Promise<{ next: "leaving" }> {
  return act({ area: "play", type: "leave_server" })
}

/** Starts the installed channel build into the server running on this PC; refused when none answers. */
export function joinLocal(repo?: string | null): Promise<PlayNext> {
  return act({ area: "play", type: "join_local", repo })
}


/** Starts the installed channel build into a server on the home network (romevi/lan.rs); refused when it does not answer. */
export function joinLan(address: string, repo?: string | null): Promise<PlayNext> {
  return act({ area: "play", type: "join_lan", address, repo })
}

/** The player's answer to the question before a join: the files, and what the server may do. */
export function joinAnswer(reply: JoinReply): Promise<null> {
  return act({ area: "play", type: "join_answer", ...reply })
}

/** Starts the installed channel build into the server `lookAtAddress` just found at `address`; `agreed`: the
 * fingerprint the player said yes to, where they had to be asked. */
export function joinAddress(address: string, agreed: string | null, repo?: string | null): Promise<PlayNext> {
  return act({ area: "play", type: "join_address", address, agreed, repo })
}

/** Takes an address, and what is known of its server, off Direct connect's list. */
export function forgetAddress(address: string): Promise<null> {
  return act({ area: "play", type: "forget_address", address })
}

/** Developer mode: starts the installed channel build as the plain game, without the framework or a server. */
export function playSinglePlayer(repo: string): Promise<PlayNext> {
  return act({ area: "play", type: "play_single_player", repo })
}
