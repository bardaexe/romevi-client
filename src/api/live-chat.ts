// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The live connection of the portal's shared messages (`@romevi/social`'s `ChatClient`), over the
// launcher's core: it reads conversations with its own calls and waits at `news` for what happens
// (src-tauri/src/online/live.rs). The package reads the shapes of Stream's client, so the portal's
// answers are put into those. The launcher carries no code of Stream's: its licence does not go
// with the GPL.
//
// What the core remembers shows first (src-tauri/src/online/remembered/): the list and an open
// conversation as last known, and what the portal then says otherwise is told like any other change.

import type { ChatClient, SocialHost } from "@romevi/social"
import { chatCalls, SocialError, type ChatCalls } from "./social"
import type { SocialLine, SocialSummary } from "./types/social"

/** How long to wait before asking the core again after it failed, in milliseconds. */
const AGAIN_MS = 5000
/** The kind of channel the portal makes (the package asks for it by name). */
const CHANNEL_TYPE = "romevi"
/** Messages of a conversation the portal answers at once. */
const PAGE = 50

type Live = Pick<SocialHost["api"], "chatToken"> & { chatClient: () => Promise<ChatClient> }
type Heard = (event: object) => void

/** What a connection starts from and whom it tells. */
export interface LiveOptions {
  /** The conversations as last known: shown at once, read again behind it. */
  last?: SocialSummary[] | null
  /** A conversation on screen is not as it was shown (something was deleted): it is to be drawn anew. */
  renewed?: (id: string) => void
  /** The core has another account than `me`, or none. */
  otherAccount?: () => void
  /** The wait before the core is asked again. */
  wait?: () => Promise<void>
}

const pause = () => new Promise<void>((done) => setTimeout(done, AGAIN_MS))

const message = (line: SocialLine) => ({ ...line, type: "regular" })

/** A conversation as Stream answers it, with what `me` has not read. */
const channel = (me: string) => (talk: SocialSummary) => ({
  channel: { id: talk.id, kind: talk.kind, name: talk.name, owner: talk.owner_id, last_message_at: talk.at },
  members: talk.members.map((user) => ({ user })),
  messages: talk.last ? [message(talk.last)] : [],
  read: [{ user: { id: me }, unread_messages: talk.unread }],
})

/** The list on its way to the package. */
interface First {
  /** Handed out once, to the next who asks. */
  list: SocialSummary[] | null
  /** It is from before: the portal has not been asked yet. */
  remembered: boolean
}

/** The connection of the player `me`: the package's token call, and the client it then makes. */
export function liveChat(me: string, calls: ChatCalls = chatCalls, options: LiveOptions = {}): Live {
  let last = options.last ?? null
  // The list read for the token, which says whether messages are on: the client's first list.
  const first: First = { list: null, remembered: false }
  return {
    chatToken: async () => {
      first.remembered = last !== null
      first.list = last ?? (await calls.conversations()).conversations
      last = null
      return { api_key: "", user_id: me, token: "", expires: 0, channel_type: CHANNEL_TYPE }
    },
    chatClient: async () => client(me, calls, options, first),
  }
}

/** The conversation opened last. */
interface Open {
  id: string
  /** The messages shown when it was opened, by id. */
  shown: Map<string, SocialLine>
  /** Those told since. */
  said: Set<string>
}

const opened = (id: string, messages: SocialLine[]): Open => ({ id, shown: new Map(messages.map((line) => [line.id, line])), said: new Set() })

/** Whether the latest messages `now` are more than what is shown with new ones after it: something was deleted or changed, or there is a gap. */
export function differs({ shown, said }: Omit<Open, "id">, now: SocialLine[]): boolean {
  const there = new Set(now.map((line) => line.id))
  const oldest = now[0]?.created_at ?? ""
  // Older ones than a full page are not in the answer, and still there.
  const gone = [...shown.values()].some((line) => !there.has(line.id) && (now.length < PAGE || line.created_at >= oldest))
  const changed = now.some((line) => shown.has(line.id) && shown.get(line.id)!.text !== line.text)
  const gap = shown.size > 0 && now.length === PAGE && !now.some((line) => shown.has(line.id) || said.has(line.id))
  return gone || changed || gap
}

function client(me: string, calls: ChatCalls, { renewed, otherAccount, wait = pause }: LiveOptions, first: First): ChatClient {
  const listeners = new Set<Heard>()
  let stopped = false
  let open: Open | null = null
  /** The messages a conversation is drawn anew with. */
  let anew: { id: string; messages: SocialLine[] } | null = null

  const tell = (event: object) => listeners.forEach((listener) => listener(event))

  function say(talk: string, line: SocialLine) {
    // A list read before this is no longer the newest.
    first.list = null
    if (open?.id === talk) {
      if (open.shown.has(line.id) || open.said.has(line.id)) return
      open.said.add(line.id)
    }
    tell({ type: "message.new", channel_id: talk, message: message(line) })
  }

  /** The latest messages of the open conversation `talk`: what is new is told, else it is drawn anew. */
  function catchUp(talk: string, messages: SocialLine[]) {
    if (stopped || open?.id !== talk) return
    if (renewed && differs(open, messages)) {
      anew = { id: talk, messages }
      renewed(talk)
    } else {
      for (const line of messages) say(talk, line)
    }
  }

  /** Reads a conversation for what was said and not told: all of it in the open one, else the last. */
  async function read(talk: string) {
    const { messages } = await calls.thread(talk, null)
    if (open?.id === talk) return catchUp(talk, messages)
    for (const line of messages.slice(-1)) say(talk, line)
  }

  /** The list shown is from before: reads the portal's, and tells when it is another. */
  async function readList(shown: SocialSummary[]) {
    while (!stopped) {
      let list: SocialSummary[]
      try {
        list = (await calls.conversations()).conversations
      } catch (refused) {
        if (!(refused instanceof SocialError) || refused.status === 0) {
          await wait()
          continue
        }
        // Messages are turned off by now, or the sign-in ended.
        list = []
      }
      if (stopped || JSON.stringify(list) === JSON.stringify(shown)) return
      // The package may not have asked for its first list yet: then it gets this one.
      const waiting = first.list === shown
      first.list = list
      if (!waiting) tell({ type: "channel.updated" })
      return
    }
  }

  async function listen() {
    let after: string | null = null
    while (!stopped) {
      try {
        const news = await calls.news(after)
        if (stopped) return
        // Nothing of another account's is told here; one that signed out is refused at the next call.
        if (news.who && news.who !== me) return otherAccount?.()
        after = news.after
        if (news.missed) {
          if (open) await read(open.id)
          // The package reads its list again.
          first.list = null
          tell({ type: "channel.updated" })
        }
        for (const event of news.events) {
          if (event.type !== "message.new" || !event.channel_id) tell(event)
          else if (event.message) say(event.channel_id, event.message)
          else await read(event.channel_id)
        }
      } catch {
        await wait()
      }
    }
  }

  /** The latest messages: as last known at once, with the portal's told behind it. */
  async function latest(id: string): Promise<SocialLine[]> {
    if (anew?.id === id) {
      const { messages } = anew
      anew = null
      open = opened(id, messages)
      return messages
    }
    const asked = calls.thread(id, null)
    // Its failure is heard below, however long the first look takes.
    asked.catch(() => undefined)
    const last = await calls.lastThread(id).catch(() => null)
    const messages = last?.value.messages ?? (await asked).messages
    open = opened(id, messages)
    if (last)
      void asked.then(
        // After the package has drawn the first ones.
        (now) => setTimeout(() => catchUp(id, now.messages)),
        () => undefined,
      )
    return messages
  }

  return {
    connectUser: async () => {
      if (first.remembered && first.list) void readList(first.list)
      void listen()
    },
    disconnectUser: async () => {
      stopped = true
      listeners.clear()
    },
    queryChannels: async () => {
      const list = first.list ?? (await calls.conversations()).conversations
      first.list = null
      return { channels: list.map(channel(me)) }
    },
    channel: (_type, id) => ({
      query: async ({ messages: { id_lt: before = null } }) => ({ messages: (before ? (await calls.thread(id, before)).messages : await latest(id)).map(message) }),
    }),
    on: (listener) => {
      listeners.add(listener)
      return { unsubscribe: () => void listeners.delete(listener) }
    },
  }
}
