// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { isRequestFailure } from "@romevi/social/errors"
import { beforeEach, expect, it, vi } from "vitest"
import { chatCalls, socialApi } from "./social"
import type { SocialCall } from "./types/social"

const RUST = import.meta.glob<string>("../../src-tauri/src/online/social.rs", { query: "?raw", import: "default", eager: true })

const launcher = vi.hoisted(() => ({ asked: [] as SocialCall[], answer: async (): Promise<unknown> => null }))
vi.mock("./backend", () => ({
  isMock: false,
  backend: async () => ({
    social: (call: SocialCall) => {
      launcher.asked.push(call)
      return launcher.answer()
    },
  }),
}))

beforeEach(() => {
  launcher.asked = []
  launcher.answer = async () => null
})

it("asks the launcher for exactly the calls it knows, each by its name", async () => {
  const one = "x"
  const values: Record<string, unknown[]> = { addMembers: [one, [one]], createGroup: [one, [one]] }
  const every = { ...socialApi, ...chatCalls }
  for (const [name, call] of Object.entries(every)) await (call as (...given: unknown[]) => unknown)(...(values[name] ?? [one, one, one, one]))
  const block = Object.values(RUST)[0].split("pub enum Call {")[1].split("\n}")[0]
  const known = [...block.matchAll(/^ {4}([A-Z]\w+)/gm)].map(([, name]) => name[0].toLowerCase() + name.slice(1))
  expect(launcher.asked.map((call) => call.name).sort()).toEqual(known.sort())
  expect(launcher.asked.map((call) => call.name)).toEqual(Object.keys(every))
  // The fields too: what the window writes, the launcher reads.
  for (const { name, ...fields } of launcher.asked) {
    const variant = block.match(new RegExp(`^ {4}${name[0].toUpperCase()}${name.slice(1)}(?: \\{([^}]*)\\})?,`, "m"))
    expect([name, ...Object.keys(fields).sort()]).toEqual([name, ...[...(variant?.[1] ?? "").matchAll(/(\w+):/g)].map(([, field]) => field).sort()])
  }
})

it("a refusal keeps the portal's status, code and words", async () => {
  launcher.answer = () => Promise.reject({ status: 403, code: "not_friends", message: "you are not friends" })
  const refused = await socialApi.sendMessage("talk", "hi").catch((error: unknown) => error)
  expect(isRequestFailure(refused)).toBe(true)
  expect(refused).toMatchObject({ status: 403, code: "not_friends", message: "you are not friends" })
  // The launcher itself failed: no status of the portal's.
  launcher.answer = () => Promise.reject("gone")
  expect(await socialApi.tickets().catch((error: unknown) => error)).toMatchObject({ status: 0, message: "gone" })
})
