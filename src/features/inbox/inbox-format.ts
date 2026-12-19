// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { intlLocale } from "@/i18n"
import type { ChatConversation, ChatLine, Inbox, Speaker } from "@/lib/types"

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

// Times as the portal writes them (romevi-portal web/src/features/chat/components/messages.tsx
// and lib/format.ts), in the window's language.

const DAY_MS = 86_400_000
/** A message from the last days shows its weekday; an older one, its date. */
const WEEKDAY_DAYS = 6
/** Messages from one person this close together share one header (the name and the picture). */
const JOIN_WITHIN_MS = 5 * 60_000

const readTime = (iso: string): Date | null => {
  const when = new Date(iso)
  return Number.isNaN(when.getTime()) ? null : when
}

/** The time of day, as "9:30 AM" (the hover time of a joined message). */
export function timeOfDay(iso: string): string {
  return readTime(iso)?.toLocaleTimeString(intlLocale(), { hour: "numeric", minute: "2-digit" }) ?? ""
}

/** A message's time beside its sender: today's time of day, the weekday this week, else "17 Dec". */
export function messageClock(iso: string, now: Date = new Date()): string {
  const when = readTime(iso)
  if (!when) return ""
  if (when.toDateString() === now.toDateString()) return timeOfDay(iso)
  if (now.getTime() - when.getTime() < WEEKDAY_DAYS * DAY_MS) return when.toLocaleDateString(intlLocale(), { weekday: "short" })
  return when.toLocaleDateString(intlLocale(), { day: "numeric", month: "short" })
}

/** The line between days: "Today", "Yesterday", or the full date (with the year when not this one). */
export function dayLabel(iso: string, words: { today: string; yesterday: string }, now: Date = new Date()): string {
  const when = readTime(iso)
  if (!when) return ""
  if (when.toDateString() === now.toDateString()) return words.today
  if (when.toDateString() === new Date(now.getTime() - DAY_MS).toDateString()) return words.yesterday
  return when.toLocaleDateString(intlLocale(), { weekday: "long", day: "numeric", month: "long", year: when.getFullYear() === now.getFullYear() ? undefined : "numeric" })
}

/** Whether two messages fall on one day: a new day starts with its own line. */
export function sameDay(earlier: Pick<ChatLine, "created_at">, later: Pick<ChatLine, "created_at">): boolean {
  return new Date(earlier.created_at).toDateString() === new Date(later.created_at).toDateString()
}

/** Whether a message joins the one before it: the same person, the same day, within minutes. */
export function joinsPrevious(previous: ChatLine | undefined, message: ChatLine): boolean {
  if (!previous || previous.user.id !== message.user.id || !sameDay(previous, message)) return false
  return new Date(message.created_at).getTime() - new Date(previous.created_at).getTime() < JOIN_WITHIN_MS
}

/** A ticket message's time: "Dec 17, 2026, 9:30 AM". */
export function dateTime(iso: string): string {
  return readTime(iso)?.toLocaleString(intlLocale(), { dateStyle: "medium", timeStyle: "short" }) ?? ""
}

/** Relative steps, largest first, in seconds. */
const AGO_STEPS: [Intl.RelativeTimeFormatUnit, number][] = [
  ["year", 31_536_000],
  ["month", 2_592_000],
  ["week", 604_800],
  ["day", 86_400],
  ["hour", 3_600],
  ["minute", 60],
]
/** Milliseconds in a second. */
const MS_PER_SECOND = 1000
/** Closer than this, a time reads "now". */
const JUST_NOW_SECONDS = 10

/** "2 hours ago", "yesterday": when a ticket last moved. Empty for a time that can't be read. */
export function ago(iso: string, now: number = Date.now()): string {
  const when = readTime(iso)
  if (!when) return ""
  const seconds = Math.round((when.getTime() - now) / MS_PER_SECOND)
  const relative = new Intl.RelativeTimeFormat(intlLocale(), { numeric: "auto" })
  for (const [unit, size] of AGO_STEPS) {
    if (Math.abs(seconds) >= size) return relative.format(Math.round(seconds / size), unit)
  }
  return relative.format(Math.abs(seconds) < JUST_NOW_SECONDS ? 0 : seconds, "second")
}
