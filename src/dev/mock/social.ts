// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Friends, messages and support in the mock: a portal in memory, with made-up people
// (src-tauri/src/online/social.rs is the real way to the portal). Writing to Ana, she answers.
// ?friends=none: no friends, groups or tickets · down: the portal does not answer.
// ?chat=off: a portal with messages turned off.
// ?wait=<ms>: how long the portal takes for each answer. ?remembered=<minutes>: the launcher remembers
// everything from that long ago, but for Ana's last message.

import type { ConversationView, Friend, Friends, Person, Profile, TicketDetail } from "@romevi/social"
import type { Kept, SocialCall, SocialLine, SocialNews, SocialRefusal, SocialSummary } from "@/api/types/social"

const MINUTE_MS = 60_000
const MINUTES_PER_HOUR = 60
const MINUTES_PER_DAY = 1440
/** How long Ana takes to answer, in milliseconds. */
const ANSWER_MS = 1500
/** Messages in the long conversation: more than one page (the package loads 50 at a time). */
const LONG_TALK = 70
/** How long an answer of the mock portal takes without `?wait`, in milliseconds. */
const DELAY_MS = 60
/** How long the mock holds a question for news, in milliseconds. */
const HELD_MS = 20_000
/** Messages the portal answers at a time. */
const PAGE = 50
const NOT_FOUND = 404
const UNAVAILABLE = 503

const query = new URLSearchParams(typeof location === "undefined" ? "" : location.search)
const delay = Number(query.get("wait") ?? DELAY_MS)
const ago = (minutes: number) => new Date(Date.now() - minutes * MINUTE_MS).toISOString()
const person = (id: string, nickname: string): Person => ({ id, username: nickname.toLowerCase(), nickname, avatar_url: null })
const refuse = (status: number, code: string, message: string): SocialRefusal => ({ status, code, message })
const gone = () => refuse(NOT_FOUND, "not_found", "not found")

const me = person("me", "Player")
const ana = person("ana", "Ana")
const marco = person("marco", "Marco")
const jules = person("jules", "Jules")
const kai = person("kai", "Kai")
const rin = person("rin", "Rin")
const troll = person("troll", "Troll")
const people = [me, ana, marco, jules, kai, rin, troll]
const byName = (wanted: string) => people.find((someone) => someone.id === wanted || someone.username === wanted.toLowerCase())

interface Said {
  id: string
  text: string
  from: Person
  at: string
}

const friend = (someone: Person, more: Partial<Friend> = {}): Friend => ({ ...someone, online: false, playing: false, server: null, ...more })

const nobody = query.get("friends") === "none"
const lists: Friends = nobody
  ? { friends: [], incoming: [], outgoing: [], blocked: [] }
  : {
      friends: [
        friend(ana, { online: true, playing: true, server: { id: "1", name: "Vice Roleplay", icon_url: null } }),
        friend(marco, { online: true, playing: true }),
        friend(jules, { online: true }),
      ],
      incoming: [kai],
      outgoing: [rin],
      blocked: [troll],
    }

const talks = new Map<string, ConversationView>(
  nobody
    ? []
    : [
        ["with-ana", { id: "with-ana", kind: "direct", name: null, owner_id: null, members: [me, ana], can_send: true, reason: null }],
        ["racers", { id: "racers", kind: "group", name: "Dock racers", owner_id: me.id, members: [me, ana, marco], can_send: true, reason: null }],
        ["with-kai", { id: "with-kai", kind: "direct", name: null, owner_id: null, members: [me, kai], can_send: false, reason: "not_friends" }],
      ],
)
const said = new Map<string, Said[]>([
  [
    "with-ana",
    [
      { id: "a1", text: "Are you on tonight?", from: ana, at: ago(MINUTES_PER_DAY + 40) },
      { id: "a2", text: "Yes, after nine.", from: me, at: ago(MINUTES_PER_DAY + 35) },
      { id: "a3", text: "Vice Roleplay has room, see you there.", from: ana, at: ago(4) },
      { id: "a4", text: "Bring the blue one. The other one is still at the docks and I am not going back there for it.", from: ana, at: ago(3) },
    ],
  ],
  ["racers", Array.from({ length: LONG_TALK }, (_, i) => ({ id: `r${i}`, text: i === LONG_TALK - 1 ? "Race at the docks in ten minutes." : `Lap ${i + 1}`, from: [marco, me, ana][i % 3], at: ago((LONG_TALK - i) * MINUTES_PER_HOUR) }))],
  ["with-kai", []],
])
const unread = new Map([
  ["with-ana", 2],
  ["racers", 1],
])
const tickets: TicketDetail[] = nobody
  ? []
  : [
      {
        id: "t12", number: 12, subject: "Install failed: Release", category: "bug", status: "answered", username: me.username, created_at: ago(2000), updated_at: ago(60),
        messages: [
          { id: "t1", staff: false, author: me.username, body: "The install stopped at 40 % with a disk error.", created_at: ago(2000) },
          { id: "t2", staff: true, author: null, body: "Thanks for the report. Free some space on the drive and press Fix and verify.", created_at: ago(60) },
        ],
      },
      { id: "t9", number: 9, subject: "Change my username", category: "account", status: "closed", username: me.username, created_at: ago(9000), updated_at: ago(8000), messages: [{ id: "t3", staff: false, author: me.username, body: "Can I have another one?", created_at: ago(9000) }] },
    ]

let made = 0
const newId = () => `made-${++made}`
const speaker = (someone: Person) => ({ id: someone.id, name: someone.nickname, image: someone.avatar_url })
const line = (message: Said): SocialLine => ({ id: message.id, text: message.text, user: speaker(message.from), created_at: message.at })

/** Everything that happened, and who waits to hear of the next. */
const happened: SocialNews["events"] = []
const waiting = new Set<() => void>()

function happen(event: SocialNews["events"][number]) {
  happened.push(event)
  for (const wake of waiting) wake()
}

/** What happened since the place `after`: at once, or when something does. */
async function news(after: string | null): Promise<SocialNews> {
  if (after !== null && Number(after) >= happened.length)
    await new Promise<void>((done) => {
      const wake = () => {
        waiting.delete(wake)
        done()
      }
      waiting.add(wake)
      setTimeout(wake, HELD_MS)
    })
  return { after: String(happened.length), events: after === null ? [] : happened.slice(Number(after)), missed: false }
}

const summary = (talk: ConversationView): SocialSummary => {
  const last = said.get(talk.id)?.at(-1)
  return { id: talk.id, kind: talk.kind, name: talk.name, owner_id: talk.owner_id, members: talk.members.map(speaker), last: last ? line(last) : null, at: last?.at ?? ago(MINUTES_PER_DAY), unread: unread.get(talk.id) ?? 0 }
}

function thread(id: string, before: string | null): { messages: SocialLine[] } {
  const all = said.get(id) ?? []
  const until = before ? all.findIndex((message) => message.id === before) : all.length
  return { messages: all.slice(Math.max(0, until - PAGE), until).map(line) }
}

/** What the launcher remembers of it: from before Ana's last message. */
const rememberedAt = query.has("remembered") ? Date.now() - Number(query.get("remembered")) * MINUTE_MS : null
const kept = <Value>(value: Value): Kept<Value> | null => (rememberedAt === null ? null : { at: rememberedAt, value: structuredClone(value) })
const threadsThen = new Map([...said].map(([id, messages]) => [id, messages.slice(-PAGE, id === "with-ana" ? -1 : undefined).map(line)]))
export const socialThen = {
  friends: kept(lists),
  conversations: kept({ conversations: [...talks.values()].map(summary), unread: 3 }),
  tickets: kept(tickets),
  profile: null,
}

/** Someone says something: it is kept, and heard at once by who listens. */
export function say(talk: string, from: Person, text: string): { id: string } {
  const message = { id: newId(), text, from, at: ago(0) }
  said.set(talk, [...(said.get(talk) ?? []), message])
  if (from !== me) unread.set(talk, (unread.get(talk) ?? 0) + 1)
  happen({ type: "message.new", channel_id: talk, message: line(message) })
  return { id: message.id }
}

function found<Item>(item: Item | undefined): Item {
  if (!item) throw gone()
  return item
}

function changeTalk(id: string, change: Partial<ConversationView>): ConversationView {
  const next = { ...found(talks.get(id)), ...change }
  talks.set(id, next)
  return next
}

/** Takes someone off every list. */
function drop(user: string) {
  lists.friends = lists.friends.filter((someone) => someone.id !== user)
  lists.incoming = lists.incoming.filter((someone) => someone.id !== user)
  lists.outgoing = lists.outgoing.filter((someone) => someone.id !== user)
  lists.blocked = lists.blocked.filter((someone) => someone.id !== user)
}

function profile(user: string): Profile {
  const someone = found(byName(user))
  const listed = (list: Person[]) => list.some((candidate) => candidate.id === someone.id)
  const relation = listed(lists.friends) ? "friends" : listed(lists.incoming) ? "incoming" : listed(lists.outgoing) ? "outgoing" : "none"
  return {
    ...someone,
    joined: ago(100 * MINUTES_PER_DAY),
    staff: false,
    about: "Racing most nights.",
    servers: [],
    assets: null,
    relation: { me: someone === me, friend: relation, blocked: listed(lists.blocked), can_request: relation === "none" || relation === "incoming", can_message: relation === "friends" },
  }
}

function startDirect(user: string): { id: string } {
  const known = [...talks.values()].find((talk) => talk.kind === "direct" && talk.members.some((member) => member.id === user))
  if (known) return { id: known.id }
  const id = newId()
  talks.set(id, { id, kind: "direct", name: null, owner_id: null, members: [me, found(byName(user))], can_send: true, reason: null })
  return { id }
}

function befriend(username: string): { status: "requested" | "friends" } {
  const someone = byName(username.replace(/^@/, ""))
  if (!someone) throw refuse(400, "unknown_player", "no player has that username")
  const asked = lists.incoming.includes(someone)
  drop(someone.id)
  if (asked) lists.friends.push(friend(someone))
  else lists.outgoing.push(someone)
  return { status: asked ? "friends" : "requested" }
}

function friendCall(call: SocialCall): unknown {
  switch (call.name) {
    case "friends":
      return lists
    case "requestFriend":
      return befriend(call.username)
    case "acceptFriend":
      drop(call.user)
      return lists.friends.push(friend(found(byName(call.user))))
    case "removeFriend":
    case "unblockPerson":
      return drop(call.user)
    case "blockPerson":
      drop(call.user)
      return lists.blocked.push(found(byName(call.user)))
    case "profile":
      return profile(call.user)
    default:
      return undefined
  }
}

function talkCall(call: SocialCall): unknown {
  switch (call.name) {
    case "conversations":
      if (query.get("chat") === "off") throw refuse(UNAVAILABLE, "unavailable", "messages are turned off")
      return { conversations: [...talks.values()].map(summary), unread: [...unread.values()].reduce((sum, count) => sum + count, 0) }
    case "lastThread":
      return kept({ messages: threadsThen.get(call.id) ?? [] })
    case "thread":
      return thread(call.id, call.before)
    case "news":
      return news(call.after)
    case "conversation":
      return found(talks.get(call.id))
    case "sendMessage":
      if (call.conversation === "with-ana") setTimeout(() => say("with-ana", ana, "Got it."), ANSWER_MS)
      return say(call.conversation, me, call.text.trim())
    case "markRead":
      return unread.delete(call.conversation)
    case "startDirect":
      return startDirect(call.user)
    case "createGroup": {
      const id = newId()
      talks.set(id, { id, kind: "group", name: call.group, owner_id: me.id, members: [me, ...call.members.map((member) => found(byName(member)))], can_send: true, reason: null })
      return { id }
    }
    case "renameGroup":
      return changeTalk(call.id, { name: call.group })
    case "addMembers":
      return changeTalk(call.id, { members: [...found(talks.get(call.id)).members, ...call.members.map((member) => found(byName(member)))] })
    case "removeMember":
      if (call.user === me.id) return talks.delete(call.id)
      return changeTalk(call.id, { members: found(talks.get(call.id)).members.filter((member) => member.id !== call.user) })
    case "deleteGroup":
      return talks.delete(call.id)
    default:
      return undefined
  }
}

function supportCall(call: SocialCall): unknown {
  const ticket = (id: string) => found(tickets.find((candidate) => candidate.id === id))
  const mine = (body: string) => ({ id: newId(), staff: false, author: me.username, body, created_at: ago(0) })
  switch (call.name) {
    case "tickets":
      return tickets
    case "ticket":
      return ticket(call.id)
    case "openTicket": {
      const opened: TicketDetail = { id: newId(), number: 13 + made, subject: call.subject, category: call.category, status: "open", username: me.username, created_at: ago(0), updated_at: ago(0), messages: [mine(call.body)] }
      tickets.unshift(opened)
      return opened
    }
    case "replyToTicket":
      return Object.assign(ticket(call.id), { status: "open", updated_at: ago(0), messages: [...ticket(call.id).messages, mine(call.body)] })
    case "closeTicket":
      return Object.assign(ticket(call.id), { status: "closed" })
    default:
      return undefined
  }
}

/** One call of the shared UI, answered as the portal does. */
export async function social(call: SocialCall): Promise<unknown> {
  // The launcher answers these two itself.
  if (call.name !== "news" && call.name !== "lastThread") await new Promise((done) => setTimeout(done, delay))
  if (query.get("friends") === "down") throw refuse(0, "offline", "Could not reach the ROME VI portal.")
  // Each area knows its own calls; copies, as answers over a network are.
  return structuredClone((await (friendCall(call) ?? talkCall(call) ?? supportCall(call))) ?? null)
}
