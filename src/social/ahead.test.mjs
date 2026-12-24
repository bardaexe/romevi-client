// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Plain JavaScript: it reads the script from the disk, which the window's types do not know.
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, it, vi } from "vitest"

const script = readFileSync(join(import.meta.dirname, "../../public/social-ahead.js"), "utf8")

it("hands each answer asked for ahead to the first call of it, and to that alone", async () => {
  const fetched = vi.fn(async (path) => new Response(JSON.stringify(path)))
  vi.stubGlobal("location", { hostname: "social.romevi", pathname: "/" })
  vi.stubGlobal("window", globalThis)
  vi.stubGlobal("fetch", fetched)
  new Function(script)()
  const asked = fetched.mock.calls.length
  const { invokeFromOverlay } = await import("@/api/social-link")

  // As src/api asks them.
  const first = [
    ["remembered", undefined],
    ["account_status", undefined],
    ["snapshot", undefined],
    ["public_servers", { query: "", offset: 0 }],
    ["local_server", undefined],
    ["social", { call: { name: "friends" } }],
  ]
  for (const [name, args] of first) expect(await invokeFromOverlay(name, args)).toBe(`/api/${name}`)
  expect(asked).toBe(first.length)
  expect(fetched).toHaveBeenCalledTimes(asked)
  await invokeFromOverlay("snapshot")
  expect(fetched).toHaveBeenCalledTimes(asked + 1)
})
