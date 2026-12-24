// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { beforeEach, expect, it, vi } from "vitest"
import type { Account } from "@/lib/types"

const launcher = vi.hoisted(() => ({
  remembered: vi.fn<() => Promise<unknown>>(),
  accountStatus: vi.fn<() => Promise<unknown>>(),
}))
vi.mock("@/api/backend", () => ({ backend: async () => ({ ...launcher, accountSignOut: async () => undefined }), act: async () => null }))
vi.mock("./store", () => ({ useStore: { getState: () => ({ refresh: async () => undefined }) } }))

const account = (id: string): Account => ({ id, username: id, nickname: id, roles: [], trusted: true })
const start = (id: string | null) => ({ account: id && account(id), friends: { at: 1, value: {} } })
const settle = () => new Promise((done) => setTimeout(done))

async function page() {
  vi.resetModules()
  const remembered = await import("./remembered")
  const { useAccount } = await import("./account")
  useAccount.subscribe((now) => remembered.keepOnlyOf(now.account?.id))
  return { ...remembered, useAccount, id: () => useAccount.getState().account?.id }
}

beforeEach(() => vi.resetAllMocks())

it("the saved account shows before the portal says whose it is", async () => {
  launcher.remembered.mockResolvedValue(start("ana"))
  let answer = (_: Account | null) => undefined as void
  launcher.accountStatus.mockReturnValue(new Promise((done) => (answer = done)))
  const { useAccount, id, rememberedOf } = await page()
  const loaded = useAccount.getState().load()
  // Asked twice (a page that mounts twice), the launcher hears it once.
  void useAccount.getState().load()
  await settle()
  expect([id(), launcher.accountStatus.mock.calls.length]).toEqual(["ana", 1])
  expect([rememberedOf("ana") !== null, rememberedOf("marco")]).toEqual([true, null])
  // The sign-in ended meanwhile.
  answer(null)
  await loaded
  expect([id(), rememberedOf("ana")]).toEqual([undefined, null])
})

it("offline, the saved account stays", async () => {
  launcher.remembered.mockResolvedValue(start("ana"))
  launcher.accountStatus.mockRejectedValue("offline")
  const { useAccount, id } = await page()
  await useAccount.getState().load()
  expect([id(), useAccount.getState().loaded]).toEqual(["ana", true])
})

it("nothing remembered of one account comes back after a sign-out or for another", async () => {
  launcher.remembered.mockResolvedValue(start("ana"))
  launcher.accountStatus.mockResolvedValueOnce(account("ana")).mockResolvedValueOnce(account("marco")).mockResolvedValue(account("ana"))
  const { useAccount, id, rememberedOf } = await page()
  await useAccount.getState().load()
  expect(rememberedOf("ana")).not.toBeNull()
  await useAccount.getState().load()
  expect([id(), rememberedOf("ana"), rememberedOf("marco")]).toEqual(["marco", null, null])
  await useAccount.getState().load()
  expect([id(), rememberedOf("ana")]).toEqual(["ana", null])
})
