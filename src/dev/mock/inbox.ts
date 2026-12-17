// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The player's messages in the mock (src-tauri/src/online/messages.rs, tickets.rs).
// ?inbox=none: no conversations or tickets · nochat: a portal without messages · down: an error.

import type { ChatConversation, ChatLine, ChatThread, Inbox, SupportTicket, TicketDetail } from "@/lib/types"
import { online } from "./online"

/** Minutes, in milliseconds: the mock's times are this far back. */
const MINUTE_MS = 60_000

const ago = (minutes: number) => new Date(Date.now() - minutes * MINUTE_MS).toISOString()

const me = { id: "me", name: "Player", image: null }
const ana = { id: "ana", name: "Ana", image: null }
const ben = { id: "ben", name: "Ben", image: null }

const threads: Record<string, ChatLine[]> = {
  "0193b3f2-7c1a-7d2e-9f00-0000000000a1": [
    { id: "a1", text: "Are you on tonight?", user: ana, created_at: ago(40) },
    { id: "a2", text: "Yes, after nine.", user: me, created_at: ago(35) },
    { id: "a3", text: "Vice Roleplay has room, see you there.", user: ana, created_at: ago(3) },
  ],
  "0193b3f2-7c1a-7d2e-9f00-0000000000b1": [{ id: "b1", text: "Race at the docks in ten minutes.", user: ben, created_at: ago(90) }],
}

const unread: Record<string, number> = { "0193b3f2-7c1a-7d2e-9f00-0000000000a1": 1 }

const tickets: SupportTicket[] = [
  { id: "0193b3f2-7c1a-7d2e-9f00-0000000000c1", number: 12, subject: "Install failed: Release", category: "bug", status: "answered", created_at: ago(2000), updated_at: ago(60) },
  { id: "0193b3f2-7c1a-7d2e-9f00-0000000000c2", number: 9, subject: "Change my username", category: "account", status: "closed", created_at: ago(9000), updated_at: ago(8000) },
]

function conversation(id: string): ChatConversation {
  const lines = threads[id] ?? []
  const group = id.endsWith("b1")
  return {
    id,
    kind: group ? "group" : "direct",
    name: group ? "Dock racers" : null,
    owner_id: group ? ben.id : null,
    members: group ? [me, ana, ben] : [me, ana],
    last: lines.at(-1) ?? null,
    at: lines.at(-1)?.created_at ?? ago(0),
    unread: unread[id] ?? 0,
  }
}

function mode() {
  return new URLSearchParams(location.search).get("inbox")
}

/** The Messages commands in the mock (main.rs messages_*). */
export const inbox = {
  messagesInbox: async (): Promise<Inbox | null> => {
    if (!(await online.accountStatus())) return null
    if (mode() === "down") throw "Could not reach the ROME VI portal."
    if (mode() === "none") return { conversations: [], chat: true, tickets: [] }
    if (mode() === "nochat") return { conversations: [], chat: false, tickets }
    const list = Object.keys(threads).map(conversation)
    return { conversations: list.sort((a, b) => b.at.localeCompare(a.at)), chat: true, tickets }
  },
  messagesThread: async (id: string): Promise<ChatThread> => {
    const summary = conversation(id)
    const people = summary.members.filter((m) => m.id !== me.id)
    return {
      id,
      kind: summary.kind,
      name: summary.name,
      owner_id: summary.owner_id,
      members: people.map((p) => ({ id: p.id, username: p.id, nickname: p.name, avatar_url: null })),
      can_send: true,
      reason: null,
      messages: threads[id] ?? [],
      unread: unread[id] ?? 0,
    }
  },
  messagesSend: async (id: string, text: string): Promise<void> => {
    const trimmed = text.trim()
    if (!trimmed) throw "Write something first."
    threads[id] = [...(threads[id] ?? []), { id: `sent-${Date.now()}`, text: trimmed, user: me, created_at: new Date().toISOString() }]
  },
  messagesRead: async (id: string): Promise<void> => {
    unread[id] = 0
  },
  messagesTicket: async (id: string): Promise<TicketDetail> => {
    const ticket = tickets.find((t) => t.id === id)
    if (!ticket) throw "That conversation or ticket is gone."
    return {
      ...ticket,
      url: `https://portal.romevi.net/support/${id}`,
      messages: [
        { id: "t1", staff: false, author: "player", body: "The install stopped at 40 % with a disk error.", created_at: ticket.created_at },
        { id: "t2", staff: true, author: null, body: "Thanks for the report. Free some space on the drive and press Fix and verify.", created_at: ticket.updated_at },
      ],
    }
  },
}
