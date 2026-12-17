// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The player's messages on the portal (src-tauri/src/online/messages.rs and tickets.rs).

import type { FriendPerson } from "./online"

/** Someone as a conversation shows them. */
export interface Speaker {
  id: string
  name: string
  /** An absolute address; null: no picture of their own. */
  image: string | null
}

/** One message in a conversation. */
export interface ChatLine {
  id: string
  text: string
  user: Speaker
  /** RFC 3339. */
  created_at: string
}

/** One conversation in the list (messages.rs `Conversation`). */
export interface ChatConversation {
  id: string
  kind: "direct" | "group"
  name: string | null
  owner_id: string | null
  members: Speaker[]
  last: ChatLine | null
  /** When it last moved (RFC 3339). */
  at: string
  unread: number
}

/** A support ticket (tickets.rs `Ticket`). `answered`: support answered and waits for the player. */
export interface SupportTicket {
  id: string
  number: number
  subject: string
  category: string
  status: "open" | "answered" | "closed"
  created_at: string
  updated_at: string
}

/** The Messages panel's lists (messages.rs `Inbox`). `chat` false: the portal has no messages. */
export interface Inbox {
  conversations: ChatConversation[]
  chat: boolean
  tickets: SupportTicket[]
}

/** One open conversation (messages.rs `Thread`). */
export interface ChatThread {
  id: string
  kind: "direct" | "group"
  name: string | null
  owner_id: string | null
  members: FriendPerson[]
  can_send: boolean
  /** Why the player can't write: `not_friends` or `cannot_message`. */
  reason: string | null
  /** The latest messages, oldest first. */
  messages: ChatLine[]
  unread: number
}

/** One message on a ticket: the player's, or support's (`staff`). */
export interface TicketMessage {
  id: string
  staff: boolean
  author: string | null
  body: string
  created_at: string
}

/** A ticket with its messages and its page on the portal (tickets.rs `TicketDetail`). */
export interface TicketDetail extends SupportTicket {
  messages: TicketMessage[]
  url: string
}
