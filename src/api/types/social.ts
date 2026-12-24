// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The calls of the portal's shared friends, messages and support (`@romevi/social`), as the window
// sends them to the launcher (src-tauri/src/online/social.rs `Call`). The answers are the portal's
// own JSON, typed by the package's `SocialApi`.

import type { Friends, Profile, Ticket } from "@romevi/social"
import type { Account, ServerPage } from "./online"

export type SocialCall =
  | { name: "friends" | "conversations" | "tickets" }
  | { name: "requestFriend"; username: string }
  | { name: "acceptFriend" | "removeFriend" | "blockPerson" | "unblockPerson" | "profile" | "startDirect"; user: string }
  | { name: "report"; kind: string; target: string; reason: string; details: string }
  | { name: "conversation" | "deleteGroup" | "ticket" | "closeTicket"; id: string }
  | { name: "lastThread"; id: string }
  | { name: "thread"; id: string; before: string | null }
  | { name: "news"; after: string | null }
  | { name: "sendMessage"; conversation: string; text: string }
  | { name: "markRead"; conversation: string }
  | { name: "createGroup"; group: string; members: string[] }
  | { name: "renameGroup"; id: string; group: string }
  | { name: "addMembers"; id: string; members: string[] }
  | { name: "removeMember"; id: string; user: string }
  | { name: "openTicket"; subject: string; category: string; body: string }
  | { name: "replyToTicket"; id: string; body: string }

/** One message, as the portal answers the launcher. */
export interface SocialLine {
  id: string
  text: string
  user: { id: string; name: string; image: string | null }
  created_at: string
}

/** A conversation in the list. */
export interface SocialSummary {
  id: string
  kind: "direct" | "group"
  name: string | null
  owner_id: string | null
  members: SocialLine["user"][]
  last: SocialLine | null
  /** When it last moved. */
  at: string
  unread: number
}

/** What happened since a place (src-tauri/src/online/live.rs `News`), in the names of Stream's events. */
export interface SocialNews {
  /** The place to go on from. */
  after: string
  /** `message` is left out of a `message.new` that was too long to send. */
  events: { type: string; channel_id?: string; message?: SocialLine }[]
  /** Something may have happened that is not here. */
  missed: boolean
  /** The account they are of. */
  who?: string
}

/** An answer from before (src-tauri/src/online/remembered/), and when it was so in milliseconds since 1970. */
export interface Kept<Value> {
  at: number
  value: Value
}

/** What the launcher remembers, before the portal is asked. */
export interface Remembered {
  account: Account | null
  friends: Kept<Friends> | null
  conversations: Kept<{ conversations: SocialSummary[]; unread: number }> | null
  tickets: Kept<Ticket[]> | null
  /** The player's own. */
  profile: Kept<Profile> | null
  servers: Kept<ServerPage> | null
}

/** Why a call did not work (social.rs `Failure`): the portal's status, code and message; status 0 when it did not answer. */
export interface SocialRefusal {
  status: number
  code: string
  message: string
}
