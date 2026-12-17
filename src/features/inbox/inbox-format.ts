// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { intlLocale } from "@/i18n"
import type { ChatConversation, Inbox, Speaker } from "@/lib/types"

/** What the Messages button counts: unread messages, and tickets support answered. */
export function unreadCount(inbox: Inbox | null): number {
  if (!inbox) return 0
  const messages = inbox.conversations.reduce((total, conversation) => total + conversation.unread, 0)
  return messages + inbox.tickets.filter((ticket) => ticket.status === "answered").length
}

/** The people in a conversation other than the player (`me`: their portal id, "" when unknown). */
export function others(members: Speaker[], me: string): Speaker[] {
  const rest = members.filter((member) => member.id !== me)
  return rest.length ? rest : members
}

/**
 * A conversation's title as the player sees it: the group's name, or the other person. `group`
 * and `conversation` are the words for a group without a name and a direct one without people.
 */
export function conversationTitle(conversation: Pick<ChatConversation, "kind" | "name" | "members">, me: string, words: { group: string; conversation: string }): string {
  if (conversation.kind === "group") return conversation.name || words.group
  return others(conversation.members, me)[0]?.name ?? words.conversation
}

/** Something new since the last look: a message in a conversation, or support's answer. */
export type Arrival = { kind: "message"; id: string; name: string } | { kind: "ticket"; id: string; subject: string }

/**
 * What arrived between two looks at the inbox: conversations with more unread messages whose last
 * message is not the player's, and tickets support answered since. Nothing on the first look.
 */
export function arrivals(before: Inbox | null, after: Inbox, me: string): Arrival[] {
  if (!before) return []
  const found: Arrival[] = []
  for (const conversation of after.conversations) {
    const earlier = before.conversations.find((entry) => entry.id === conversation.id)
    const last = conversation.last
    if (!last || last.user.id === me || conversation.unread <= (earlier?.unread ?? 0)) continue
    found.push({ kind: "message", id: conversation.id, name: last.user.name })
  }
  for (const ticket of after.tickets) {
    const earlier = before.tickets.find((entry) => entry.id === ticket.id)
    if (ticket.status !== "answered" || (earlier?.status === "answered" && earlier.updated_at === ticket.updated_at)) continue
    found.push({ kind: "ticket", id: ticket.id, subject: ticket.subject })
  }
  return found
}

/** A message's time: today's as the time of day, older ones with their date. */
export function formatWhen(iso: string, now: Date = new Date()): string {
  const when = new Date(iso)
  if (Number.isNaN(when.getTime())) return ""
  const today = when.toDateString() === now.toDateString()
  return when.toLocaleString(intlLocale(), today ? { timeStyle: "short" } : { dateStyle: "short", timeStyle: "short" })
}
