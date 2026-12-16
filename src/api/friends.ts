// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The player's friends on the portal (main.rs friends_*). Errors are sentences.

import { backend } from "./backend"
import type { Friends } from "./types/online"

/** The player's friends on the portal (main.rs friends_list); null when signed out. Errors are sentences. */
export async function friendsList(): Promise<Friends | null> {
  return (await backend()).friendsList()
}

/** Asks a player to be friends by username: "requested", or "friends" when they had asked first. */
export async function friendsRequest(username: string): Promise<"requested" | "friends"> {
  return (await backend()).friendsRequest(username)
}

export async function friendsAccept(id: string): Promise<void> {
  return (await backend()).friendsAccept(id)
}

/** Removes a friend, declines their request or cancels the player's own. */
export async function friendsRemove(id: string): Promise<void> {
  return (await backend()).friendsRemove(id)
}
