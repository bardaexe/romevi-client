// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { expect, it, vi } from "vitest"
import { overlayCompact } from "@/api/social-link"

const sent = vi.hoisted(() => ({ patches: [] as unknown[] }))
const overlay = { key: 36, key_name: "Home", pad: true, compact: false }
vi.hoisted(() => {
  vi.stubGlobal("window", new EventTarget())
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined, removeItem: () => undefined })
})
vi.mock("@/api/settings", () => ({ setSettings: async (patch: unknown) => void sent.patches.push(patch) }))
vi.mock("@/state/refresh", () => ({ run: (call: Promise<unknown>) => call }))
vi.mock("@/state/store", () => ({ useStore: { getState: () => ({ snap: { settings: { overlay } } }) } }))

it("changes shape at once, and the launcher keeps it without touching the key", async () => {
  const { switchShape } = await import("./compact")
  expect(overlayCompact()).toBe(false)
  switchShape()
  expect(overlayCompact()).toBe(true)
  expect(sent.patches).toEqual([{ overlay: { ...overlay, compact: true } }])
  switchShape()
  expect(overlayCompact()).toBe(false)
})
