// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { expect, it } from "vitest"
import { liveChat } from "./live-chat"
import type { ChatCalls } from "./social"
import type { SocialLine, SocialNews, SocialSummary } from "./types/social"

const ana = { id: "ana", name: "Ana", image: null }
const line = (id: string): SocialLine => ({ id, text: `text ${id}`, user: ana, created_at: "2026-12-23T10:00:00Z" })
const talk = (id: string, last: string): SocialSummary => ({ id, kind: "direct", name: null, owner_id: null, members: [ana], last: line(last), at: "2026-12-23T10:00:00Z", unread: 2 })

/** The launcher's core, whose news come when the test says. */
function core() {
  const asked: string[] = []
  const waiting: ((news: SocialNews | Error) => void)[] = []
  let messages = [line("m1"), line("m2")]
  const calls: ChatCalls = {
    conversations: async () => (asked.push("conversations"), { conversations: [talk("one", "m2")], unread: 2 }),
    thread: async (id, before) => (asked.push(`thread ${id} ${before}`), { messages }),
    news: (after) =>
      new Promise((done, failed) => {
        asked.push(`news ${after}`)
        waiting.push((news) => (news instanceof Error ? failed(news) : done(news)))
      }),
  }
  const settle = () => new Promise((done) => setTimeout(done))
  return {
    asked,
    calls,
    say: (...ids: string[]) => void (messages = ids.map(line)),
    async news(news: Partial<SocialNews> | Error) {
      await settle()
      waiting.shift()!(news instanceof Error ? news : { after: "7", events: [], missed: false, ...news })
      await settle()
    },
  }
}

async function connected() {
  const launcher = core()
  const events: { type: string; channel_id?: string; message?: SocialLine }[] = []
  const live = liveChat("me", launcher.calls, async () => undefined)
  const token = await live.chatToken()
  const client = await live.chatClient()
  client.on((event) => events.push(event))
  await client.connectUser({ id: token.user_id }, async () => token.token)
  return { launcher, client, events, told: () => events.splice(0).map((event) => [event.type, event.channel_id, event.message?.id].filter(Boolean).join(" ")) }
}

it("reads the list once for the start, then anew", async () => {
  const { launcher, client } = await connected()
  const list = await client.queryChannels({})
  expect(list.channels[0]).toMatchObject({ channel: { id: "one", kind: "direct" }, messages: [{ id: "m2", type: "regular" }], read: [{ user: { id: "me" }, unread_messages: 2 }] })
  expect(launcher.asked.filter((call) => call === "conversations")).toHaveLength(1)
  await client.queryChannels({})
  expect(launcher.asked.filter((call) => call === "conversations")).toHaveLength(2)
})

it("tells what happens, and goes on from there", async () => {
  const { launcher, told } = await connected()
  await launcher.news({ after: "3", events: [{ type: "message.new", channel_id: "one", message: line("m3") }, { type: "ticket_updated" }] })
  expect(told()).toEqual(["message.new one m3", "ticket_updated"])
  expect(launcher.asked.at(-1)).toBe("news 3")
  // The core could not answer: it is asked again from the same place.
  await launcher.news(new Error("gone"))
  expect(launcher.asked.at(-1)).toBe("news 3")
})

it("reads what was too long to send, and what was missed, without saying anything twice", async () => {
  const { launcher, client, told } = await connected()
  await client.channel("romevi", "one").query({ messages: { limit: 50 } })
  launcher.say("m1", "m2", "m3")
  await launcher.news({ events: [{ type: "message.new", channel_id: "one" }] })
  expect(told()).toEqual(["message.new one m3"])
  launcher.say("m2", "m3", "m4", "m5")
  await launcher.news({ missed: true })
  expect(told()).toEqual(["message.new one m4", "message.new one m5", "channel.updated"])
  // Another conversation: its last message alone.
  await launcher.news({ events: [{ type: "message.new", channel_id: "two" }] })
  expect(told()).toEqual(["message.new two m5"])
})

it("asks for earlier messages, and for nothing once it is closed", async () => {
  const { launcher, client, told } = await connected()
  await client.channel("romevi", "one").query({ messages: { limit: 50, id_lt: "m1" } })
  expect(launcher.asked.at(-1)).toBe("thread one m1")
  await client.disconnectUser()
  await launcher.news({ events: [{ type: "ticket_updated" }] })
  expect(told()).toEqual([])
  expect(launcher.asked.filter((call) => call.startsWith("news"))).toHaveLength(1)
})
