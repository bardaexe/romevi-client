// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { describe, expect, it } from "vitest"
import type { ChatConversation, Inbox, SupportTicket } from "@/lib/types"
import { arrivals, conversationTitle, formatWhen, unreadCount } from "./inbox-format"

const me = { id: "me", name: "Player", image: null }
const ana = { id: "ana", name: "Ana", image: null }
const words = { group: "Group", conversation: "Conversation" }

function conversation(unread: number, from = ana): ChatConversation {
  return { id: "c1", kind: "direct", name: null, owner_id: null, members: [me, ana], last: { id: "m", text: "hi", user: from, created_at: "2026-12-17T09:00:00Z" }, at: "2026-12-17T09:00:00Z", unread }
}

function ticket(status: SupportTicket["status"], updated_at = "2026-12-17T09:00:00Z"): SupportTicket {
  return { id: "t1", number: 1, subject: "Install failed", category: "bug", status, created_at: "2026-12-16T09:00:00Z", updated_at }
}

const inbox = (conversations: ChatConversation[], tickets: SupportTicket[]): Inbox => ({ conversations, chat: true, tickets })

describe("the inbox", () => {
  it("counts unread messages and answered tickets", () => {
    expect(unreadCount(null)).toBe(0)
    expect(unreadCount(inbox([conversation(2)], [ticket("answered"), ticket("open")]))).toBe(3)
  })

  it("titles a direct conversation by the other person and a group by its name", () => {
    expect(conversationTitle(conversation(0), "me", words)).toBe("Ana")
    expect(conversationTitle({ kind: "group", name: "Crew", members: [] }, "me", words)).toBe("Crew")
    expect(conversationTitle({ kind: "group", name: null, members: [] }, "me", words)).toBe("Group")
    expect(conversationTitle({ kind: "direct", name: null, members: [] }, "me", words)).toBe("Conversation")
  })

  it("tells what arrived since the last look, never on the first", () => {
    expect(arrivals(null, inbox([conversation(1)], [ticket("answered")]), "me")).toEqual([])
    const before = inbox([conversation(1)], [ticket("open")])
    expect(arrivals(before, inbox([conversation(2)], [ticket("answered")]), "me")).toEqual([
      { kind: "message", id: "c1", name: "Ana" },
      { kind: "ticket", id: "t1", subject: "Install failed" },
    ])
    expect(arrivals(before, inbox([conversation(1)], [ticket("open")]), "me"), "nothing new").toEqual([])
    expect(arrivals(inbox([conversation(0)], []), inbox([conversation(1, me)], []), "me"), "the player's own").toEqual([])
    const answered = inbox([], [ticket("answered")])
    expect(arrivals(answered, answered, "me"), "the same answer").toEqual([])
    expect(arrivals(answered, inbox([], [ticket("answered", "2026-12-17T10:00:00Z")]), "me")).toHaveLength(1)
  })

  it("writes today's times without the date", () => {
    const now = new Date(2026, 11, 17, 12, 0)
    const today = formatWhen(new Date(2026, 11, 17, 9, 30).toISOString(), now)
    const earlier = formatWhen(new Date(2026, 11, 1, 9, 30).toISOString(), now)
    expect(earlier.length).toBeGreaterThan(today.length)
    expect(formatWhen("not a time", now)).toBe("")
  })
})
