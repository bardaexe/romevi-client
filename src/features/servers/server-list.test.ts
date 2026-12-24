// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { beforeEach, expect, it, vi } from "vitest"
import type { Remembered, ServerListing } from "@/lib/types"

const portal = vi.hoisted(() => ({ asked: 0, answer: [] as ((ids: string[] | null) => void)[] }))
const start = vi.hoisted(() => ({ last: null as unknown }))
const server = (id: string, players = 0) => ({ id, players }) as ServerListing
vi.mock("@/api/servers", () => ({
  publicServers: () =>
    new Promise((done, failed) => {
      portal.asked++
      portal.answer.push((ids) => (ids ? done({ total: ids.length, servers: ids.map((id) => server(id, 5)) }) : failed("offline")))
    }),
}))
vi.mock("@/state/remembered", () => ({ rememberedStart: async () => start.last as Remembered | null }))

const settle = () => new Promise((done) => setTimeout(done))
async function list() {
  vi.resetModules()
  const { useServerList } = await import("./server-list")
  return { now: () => useServerList.getState(), ids: () => useServerList.getState().servers?.map((one) => one.id).join("") }
}
const remembered = (...ids: string[]) => ({ servers: { at: 1000, value: { total: ids.length, servers: ids.map((id) => server(id)) } } })

beforeEach(() => {
  Object.assign(portal, { asked: 0, answer: [] })
  start.last = null
})

it("shows the last known at once with its age, and the portal's behind it without a jump", async () => {
  start.last = remembered("a", "b", "c")
  const { now, ids } = await list()
  const opened = now().open()
  await settle()
  expect([ids(), now().at, now().busy]).toEqual(["abc", 1000, true])
  // Opened again meanwhile: one request at a time.
  void now().open()
  expect(portal.asked).toBe(1)
  portal.answer.shift()!(["c", "d", "a"])
  await opened
  expect([ids(), now().busy, now().servers![0].players]).toEqual(["acd", false, 5])
  expect(now().at).toBeGreaterThan(1000)
  // The next opening has the portal's order.
  void now().open()
  expect(ids()).toBe("cda")
})

it("keeps the list and its age while the portal does not answer", async () => {
  start.last = remembered("a")
  const { now, ids } = await list()
  const opened = now().open()
  await settle()
  portal.answer.shift()!(null)
  await opened
  expect([ids(), now().at, now().error, now().busy]).toEqual(["a", 1000, "offline", false])
})

it("does not put the remembered list over the portal's", async () => {
  start.last = remembered("a")
  const { now, ids } = await list()
  const read = now().load()
  portal.answer.shift()!(["b"])
  await read
  void now().open()
  await settle()
  expect(ids()).toBe("b")
})
