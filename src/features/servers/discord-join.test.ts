// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { beforeEach, expect, it, vi } from "vitest"
import type { PlayState, ServerJoinable } from "@/lib/types"
import { discordJoinStep, joinFromDiscord } from "./discord-join"

const calls = vi.hoisted(() => ({
  info: vi.fn<(id: string) => Promise<unknown>>(),
  join: vi.fn<(id: string) => Promise<boolean>>(),
  play: null as unknown,
}))
vi.mock("sonner", () => ({ toast: Object.assign(vi.fn(), { error: vi.fn() }) }))
vi.mock("@/api/play", () => ({ getServerInfo: calls.info }))
vi.mock("./connect-link", () => ({ joinServer: calls.join }))
vi.mock("@/state/store", () => ({ useStore: { getState: () => ({ snap: { play: calls.play }, refresh: async () => undefined }) } }))

const ID = "0193b3f2-7c1a-7d2e-9f00-1234567890ab"
const server = { id: ID, name: "Vice", players: 3, max_players: 32, address: "203.0.113.4", port: 46060 } as ServerJoinable
const play: PlayState = {
  server_id: "0193b3f2-7c1a-7d2e-9f00-0000000000bb",
  address: "203.0.113.9:46060",
  name: "Other",
  local: false,
  connection: { state: "connected", seconds_left: null },
  switching_to: null,
  leaving: false,
  covered: false,
  can_switch: true,
  switch_error: null,
  attached: null,
}

beforeEach(() => {
  calls.info.mockReset().mockResolvedValue(server)
  calls.join.mockReset().mockResolvedValue(true)
  calls.play = null
})

it("joins at once, but asks while the game plays on another server", () => {
  expect(discordJoinStep(server, null)).toBe("join")
  expect(discordJoinStep(server, play)).toBe("ask")
  expect(discordJoinStep(server, { ...play, server_id: ID })).toBe("here")
  expect(discordJoinStep({ ...server, players: 32 }, null)).toBe("full")
  expect(discordJoinStep({ ...server, address: null, port: null }, play)).toBe("offline")
})

it("goes through the Join button's own action, and never while playing elsewhere", async () => {
  expect(await joinFromDiscord(ID)).toBeNull()
  expect(calls.join).toHaveBeenCalledTimes(1)
  calls.play = play
  expect(await joinFromDiscord(ID)).toEqual({ id: ID, name: "Vice", from: "Other" })
  expect(calls.join).toHaveBeenCalledTimes(1)
})

it("handles one join at a time, and the next after a failed one", async () => {
  await Promise.all([joinFromDiscord(ID), joinFromDiscord(ID)])
  expect(calls.join).toHaveBeenCalledTimes(1)
  calls.info.mockRejectedValueOnce("This server is not on the server list: it may be private or gone.")
  expect(await joinFromDiscord(ID)).toBeNull()
  await joinFromDiscord(ID)
  expect(calls.join).toHaveBeenCalledTimes(2)
})
