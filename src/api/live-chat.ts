// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The live connection of the portal's shared messages (`@romevi/social`'s `ChatClient`), over the
// launcher's core: it reads conversations with its own calls and waits at `news` for what happens
// (src-tauri/src/online/live.rs). The package reads the shapes of Stream's client, so the portal's
// answers are put into those. The launcher carries no code of Stream's: its licence does not go
// with the GPL.

import type { ChatClient, SocialHost } from "@romevi/social"
import { chatCalls, type ChatCalls } from "./social"
import type { SocialLine, SocialSummary } from "./types/social"

/** How long to wait before asking the core for news again after it failed, in milliseconds. */
const NEWS_AGAIN_MS = 5000
/** The kind of channel the portal makes (the package asks for it by name). */
const CHANNEL_TYPE = "romevi"

type Live = Pick<SocialHost["api"], "chatToken"> & { chatClient: () => Promise<ChatClient> }
type Heard = (event: object) => void

const pause = () => new Promise<void>((done) => setTimeout(done, NEWS_AGAIN_MS))

const message = (line: SocialLine) => ({ ...line, type: "regular" })

/** A conversation as Stream answers it, with what `me` has not read. */
const channel = (me: string) => (talk: SocialSummary) => ({
  channel: { id: talk.id, kind: talk.kind, name: talk.name, owner: talk.owner_id, last_message_at: talk.at },
  members: talk.members.map((user) => ({ user })),
  messages: talk.last ? [message(talk.last)] : [],
  read: [{ user: { id: me }, unread_messages: talk.unread }],
})

/** The connection of the player `me`: the package's token call, and the client it then makes. */
export function liveChat(me: string, calls: ChatCalls = chatCalls, wait = pause): Live {
  /** The list read for the token, which says whether messages are on: the client's first list. */
  let first: SocialSummary[] | null = null
  return {
    chatToken: async () => {
      first = (await calls.conversations()).conversations
      return { api_key: "", user_id: me, token: "", expires: 0, channel_type: CHANNEL_TYPE }
    },
    chatClient: async () =>
      client(me, calls, wait, () => {
        const list = first
        first = null
        return list
      }),
  }
}

function client(me: string, calls: ChatCalls, wait: () => Promise<void>, takeFirst: () => SocialSummary[] | null): ChatClient {
  const listeners = new Set<Heard>()
  let stopped = false
  /** The conversation opened last, and the messages of it that were told. */
  let open: { id: string; told: Set<string> } | null = null

  const tell = (event: object) => listeners.forEach((listener) => listener(event))

  function say(talk: string, line: SocialLine) {
    if (open?.id === talk) {
      if (open.told.has(line.id)) return
      open.told.add(line.id)
    }
    tell({ type: "message.new", channel_id: talk, message: message(line) })
  }

  /** Reads a conversation for what was said and not told: all of it in the open one, else the last. */
  async function read(talk: string) {
    const { messages } = await calls.thread(talk, null)
    for (const line of open?.id === talk ? messages : messages.slice(-1)) say(talk, line)
  }

  async function listen() {
    let after: string | null = null
    while (!stopped) {
      try {
        const news = await calls.news(after)
        if (stopped) return
        after = news.after
        if (news.missed) {
          if (open) await read(open.id)
          // The package reads its list again.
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

  return {
    connectUser: async () => void listen(),
    disconnectUser: async () => {
      stopped = true
      listeners.clear()
    },
    queryChannels: async () => ({ channels: (takeFirst() ?? (await calls.conversations()).conversations).map(channel(me)) }),
    channel: (_type, id) => ({
      query: async ({ messages: { id_lt: before = null } }) => {
        const { messages } = await calls.thread(id, before)
        if (!before) open = { id, told: new Set(messages.map((line) => line.id)) }
        return { messages: messages.map(message) }
      },
    }),
    on: (listener) => {
      listeners.add(listener)
      return { unsubscribe: () => void listeners.delete(listener) }
    },
  }
}
