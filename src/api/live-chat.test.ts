// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { expect, it } from "vitest"
import { differs, liveChat, type LiveOptions } from "./live-chat"
import type { ChatCalls } from "./social"
import type { Kept, SocialLine, SocialNews, SocialSummary } from "./types/social"

const ana = { id: "ana", name: "Ana", image: null }
const line = (id: string): SocialLine => ({ id, text: `text ${id}`, user: ana, created_at: "2026-12-23T10:00:00Z" })
const talk = (id: string, last: string): SocialSummary => ({ id, kind: "direct", name: null, owner_id: null, members: [ana], last: line(last), at: "2026-12-23T10:00:00Z", unread: 2 })

/** The launcher's core, whose news come when the test says. */
function core() {
  const asked: string[] = []
  const waiting: ((news: SocialNews | Error) => void)[] = []
  let messages = [line("m1"), line("m2")]
  let remembered: Kept<{ messages: SocialLine[] }> | null = null
  let talks = [talk("one", "m2")]
  const calls: ChatCalls = {
    conversations: async () => (asked.push("conversations"), { conversations: talks, unread: 2 }),
    lastThread: async () => remembered,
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
    remember: (...ids: string[]) => void (remembered = { at: 1, value: { messages: ids.map(line) } }),
    list: (...next: SocialSummary[]) => void (talks = next),
    settle,
    say: (...ids: string[]) => void (messages = ids.map(line)),
    async news(news: Partial<SocialNews> | Error) {
      await settle()
      waiting.shift()!(news instanceof Error ? news : { after: "7", events: [], missed: false, ...news })
      await settle()
    },
  }
}

async function connected(options: LiveOptions = {}, slow = false) {
  const launcher = core()
  const { conversations } = launcher.calls
  if (slow) launcher.calls.conversations = async () => (await launcher.settle(), conversations())
  const events: { type: string; channel_id?: string; message?: SocialLine }[] = []
  const live = liveChat("me", launcher.calls, { wait: async () => undefined, ...options })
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

const events = { limit: 50 }

it("starts from the list as last known, and tells when the portal's is another", async () => {
  const then = [talk("one", "m1")]
  const { launcher, client, told } = await connected({ last: then }, true)
  // Nobody was waited for.
  expect(await client.queryChannels({})).toMatchObject({ channels: [{ messages: [{ id: "m1" }] }] })
  await launcher.settle()
  await launcher.settle()
  expect(told()).toEqual(["channel.updated"])
  // The package asks again, and gets what was read already.
  expect(await client.queryChannels({})).toMatchObject({ channels: [{ messages: [{ id: "m2" }] }] })
  expect(launcher.asked.filter((call) => call === "conversations")).toHaveLength(1)
})

it("says nothing when the list is as last known", async () => {
  const { launcher, told } = await connected({ last: [talk("one", "m2")] })
  await launcher.settle()
  expect(told()).toEqual([])
})

it("shows a conversation as last known at once, and tells what came after", async () => {
  const { launcher, client, told } = await connected()
  launcher.remember("m1")
  const first = await client.channel("romevi", "one").query({ messages: events })
  expect(first.messages).toMatchObject([{ id: "m1", type: "regular" }])
  await launcher.settle()
  expect(told()).toEqual(["message.new one m2"])
  expect(launcher.asked.filter((call) => call.startsWith("thread"))).toHaveLength(1)
})

it("draws a conversation anew when a message of it was deleted", async () => {
  const drawn: string[] = []
  const { launcher, client, told } = await connected({ renewed: (id) => drawn.push(id) })
  launcher.remember("m1", "deleted", "m2")
  await client.channel("romevi", "one").query({ messages: events })
  await launcher.settle()
  expect([drawn, told()]).toEqual([["one"], []])
  // What it is drawn with is here already.
  const anew = await client.channel("romevi", "one").query({ messages: events })
  expect(anew.messages.map((shown: SocialLine) => shown.id)).toEqual(["m1", "m2"])
  expect(launcher.asked.filter((call) => call.startsWith("thread"))).toHaveLength(1)
})

it("keeps what is shown while the portal does not answer", async () => {
  const { launcher, client, told } = await connected()
  launcher.remember("m1")
  launcher.calls.thread = () => Promise.reject(new Error("offline"))
  expect((await client.channel("romevi", "one").query({ messages: events })).messages).toHaveLength(1)
  await launcher.settle()
  expect(told()).toEqual([])
})

it("tells nothing of another account's", async () => {
  let other = 0
  const { launcher, told } = await connected({ otherAccount: () => void other++ })
  await launcher.news({ who: "ana", missed: true, events: [{ type: "message.new", channel_id: "one", message: line("m9") }] })
  expect([other, told()]).toEqual([1, []])
})

it("knows what more than new messages is", () => {
  const at = (number: number): SocialLine => ({ ...line(`m${number}`), created_at: String(1000 + number) })
  const lines = (from: number, to: number) => Array.from({ length: to - from }, (_, i) => at(from + i))
  const open = (shown: SocialLine[], ...said: string[]) => ({ shown: new Map(shown.map((one) => [one.id, one])), said: new Set(said) })
  expect(differs(open(lines(0, 3)), lines(0, 5))).toBe(false)
  // A full page: older ones have left it, and are there still.
  expect(differs(open(lines(0, 50)), lines(10, 60))).toBe(false)
  expect(differs(open(lines(0, 50)), lines(60, 110))).toBe(true)
  expect(differs(open(lines(0, 3)), [at(0), at(2)])).toBe(true)
  expect(differs(open(lines(0, 3)), [])).toBe(true)
  expect(differs(open(lines(0, 1)), [{ ...at(0), text: "changed" }])).toBe(true)
  expect(differs(open([], "m7"), [])).toBe(false)
})
