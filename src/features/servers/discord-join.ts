// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Join pressed in Discord, on a friend's profile or an invite (src-tauri/src/online/links.rs
// `join`). The player pressed it, so the launcher joins without asking, through the same action
// and checks as its own Join button. While the game plays on another server it asks first, every
// time. Only the server's public id came from Discord: everything else is looked up here.

import { toast } from "sonner"
import { getServerInfo } from "@/api/play"
import { t } from "@/i18n"
import type { PlayState, ServerJoinable } from "@/lib/types"
import { lostServer, onServer } from "@/lib/play"
import { useStore } from "@/state/store"
import { joinServer } from "./connect-link"

/** The switch to ask the player about: the server to join, its name and the one played on. */
export type SwitchQuestion = { id: string; name: string; from: string }

/** What a Join in Discord does now: join, ask before a switch, or nothing because the server is
 * offline, full, or the one played on already. */
export function discordJoinStep(server: ServerJoinable, play: PlayState | null): "join" | "ask" | "offline" | "full" | "here" {
  if (play?.server_id === server.id) return "here"
  if (!server.address || !server.port) return "offline"
  if (server.max_players > 0 && server.players >= server.max_players) return "full"
  return play ? "ask" : "join"
}

/** Whether a Join from Discord is being handled: another one meanwhile is dropped. */
let joining = false

/** Joins the server a Join in Discord named, or gives the question to ask before leaving the one
 * played on. What stops it is said in a toast. */
export async function joinFromDiscord(id: string): Promise<SwitchQuestion | null> {
  if (joining) return null
  joining = true
  try {
    toast(t("servers.link.loading"))
    // The launcher's own state now, not the window's last: a game may have started since.
    const [server] = await Promise.all([getServerInfo(id), useStore.getState().refresh()])
    const play = onServer(useStore.getState().snap?.play)
    const name = server.name
    switch (discordJoinStep(server, play)) {
      case "ask":
        return { id, name, from: play?.name ?? "" }
      case "join":
        await joinServer(id, t("servers.joining"))
        break
      case "here":
        toast(t(lostServer(play) ? "servers.lostHere" : "servers.alreadyHere", { name }))
        break
      case "full":
        toast.error(t("servers.fullNow", { name }))
        break
      case "offline":
        toast.error(t("servers.link.offline"))
    }
  } catch (error) {
    toast.error(String(error))
  } finally {
    joining = false
  }
  return null
}
