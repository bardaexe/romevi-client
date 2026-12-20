// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { describe, expect, it } from "vitest"
import type { ChatConversation, Inbox, SupportTicket } from "@/lib/types"
import { ago, arrivals, conversationTitle, dateTime, dayLabel, joinsPrevious, messageClock, unreadCount } from "./inbox-format"

const me = { id: "me", name: "Player", image: null }
const ana = { id: "ana", name: "Ana", image: null }
const words = { group: "Group", conversation: "Conversation" }

function conversation(unread: number, from = ana): ChatConversation {
  return { id: "c1", kind: "direct", name: null, owner_id: null, members: [me, ana], last: { id: "m", text: "hi", user: from, created_at: "2026-12-17T09:00:00Z" }, at: "2026-12-17T09:00:00Z", unread }
}

function ticket(status: SupportTicket["status"], updated_at = "2026-12-17T09:00:00Z"): SupportTicket {
  return { id: "t1", number: 1, subject: "Install failed", category: "bug", status, created_at: "2026-12-16T09:00:00Z", updated_at }
}

/** Intl writes a narrow no-break space before AM/PM: compared as a plain space. */
const plain = (text: string) => text.replace(/\s/g, " ")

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

  it("writes a message's time as the portal: today's time, this week's weekday, else the date", () => {
    const now = new Date(2026, 11, 17, 12, 0)
    expect(plain(messageClock(new Date(2026, 11, 17, 9, 30).toISOString(), now))).toBe("9:30 AM")
    expect(messageClock(new Date(2026, 11, 15, 9, 30).toISOString(), now)).toBe("Tue")
    expect(messageClock(new Date(2026, 11, 1, 9, 30).toISOString(), now)).toBe("Dec 1")
    expect(messageClock("not a time", now)).toBe("")
  })

  it("names the day a message falls on", () => {
    const now = new Date(2026, 11, 17, 12, 0)
    const days = { today: "Today", yesterday: "Yesterday" }
    expect(dayLabel(new Date(2026, 11, 17, 8, 0).toISOString(), days, now)).toBe("Today")
    expect(dayLabel(new Date(2026, 11, 16, 23, 0).toISOString(), days, now)).toBe("Yesterday")
    expect(dayLabel(new Date(2026, 11, 1, 9, 0).toISOString(), days, now)).toBe("Tuesday, December 1")
    expect(dayLabel(new Date(2025, 11, 1, 9, 0).toISOString(), days, now)).toBe("Monday, December 1, 2025")
  })

  it("joins a person's messages within five minutes of each other on one day", () => {
    const line = (id: string, from: typeof ana, minute: number) => ({ id, text: "hi", user: from, created_at: new Date(2026, 11, 17, 9, minute).toISOString() })
    expect(joinsPrevious(undefined, line("a", ana, 0))).toBe(false)
    expect(joinsPrevious(line("a", ana, 0), line("b", ana, 4))).toBe(true)
    expect(joinsPrevious(line("a", ana, 0), line("b", ana, 5)), "five minutes apart").toBe(false)
    expect(joinsPrevious(line("a", ana, 0), line("b", me, 1)), "another person").toBe(false)
  })

  it("writes ticket times as the portal", () => {
    const now = new Date(2026, 11, 17, 12, 0)
    expect(plain(dateTime(new Date(2026, 11, 17, 9, 30).toISOString()))).toBe("Dec 17, 2026, 9:30 AM")
    expect(ago(new Date(2026, 11, 17, 10, 0).toISOString(), now.getTime())).toBe("2 hours ago")
    expect(ago(new Date(2026, 11, 16, 12, 0).toISOString(), now.getTime())).toBe("yesterday")
    expect(ago(new Date(2026, 11, 17, 11, 59, 55).toISOString(), now.getTime())).toBe("now")
    expect(ago("not a time", now.getTime())).toBe("")
  })
})
