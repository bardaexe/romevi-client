// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { afterEach, expect, it, vi } from "vitest"

const page = vi.hoisted(() => {
  // The overlay's own page: the launcher answers at its address, and nothing else does.
  vi.stubGlobal("location", { hostname: "social.romevi", pathname: "/", search: "" })
  return { asked: [] as { url: string; args: unknown }[], answers: [] as (() => Response)[] }
})
vi.stubGlobal("fetch", async (url: string, init?: { method?: string; headers?: Record<string, string> }) => {
  const header = init?.headers?.["x-social-arguments"]
  page.asked.push({ url, args: header === undefined ? undefined : JSON.parse(decodeURIComponent(header)) })
  return (page.answers.shift() ?? (() => new Response("null")))()
})
const { backend, inTauri, isMock } = await import("./backend")
const { onOverlayChange } = await import("./social-link")
const { copyText } = await import("./clipboard")
const { socialApi } = await import("./social")

afterEach(() => {
  page.asked = []
  page.answers = []
})

it("calls the window's commands by their names, with the arguments in a header", async () => {
  expect([inTauri, isMock]).toEqual([false, false])
  page.answers = [() => new Response('{"total":0,"servers":[]}')]
  const launcher = await backend()
  // Any character may be in an argument; a header takes ASCII only.
  expect(await launcher.publicServers("vice שלום", 0)).toEqual({ total: 0, servers: [] })
  await copyText("copied")
  expect(page.asked).toEqual([
    { url: "/api/public_servers", args: { query: "vice שלום", offset: 0 } },
    { url: "/api/clipboard", args: { text: "copied" } },
  ])
})

it("throws what the window's command would have thrown", async () => {
  page.answers = [() => new Response('"The server is full."', { status: 422 })]
  await expect((await backend()).lanServers()).rejects.toBe("The server is full.")
  page.answers = [() => new Response('{"status":403,"code":"blocked","message":"no"}', { status: 422 })]
  await expect(socialApi.startDirect("ana")).rejects.toMatchObject({ status: 403, code: "blocked", message: "no" })
})

it("hears of a change once, and asks from there on", async () => {
  const heard = vi.fn()
  const count = (n: number) => () => new Response(JSON.stringify({ n }))
  page.answers = [count(3), count(3), count(4)]
  const stop = await new Promise<() => void>((done) => {
    const end = onOverlayChange(() => {
      heard()
      if (heard.mock.calls.length === 2) done(() => end())
    })
  })
  stop()
  expect(page.asked.slice(0, 3).map(({ url }) => url)).toEqual(["/events?after=0", "/events?after=3", "/events?after=3"])
  expect(heard).toHaveBeenCalledTimes(2)
})
