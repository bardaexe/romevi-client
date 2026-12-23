// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { expect, it, vi } from "vitest"

vi.mock("@/state/store", () => ({ useStore: () => null }))
const { wentUp } = await import("./give-way")

it("gives way once, when the cover goes up", () => {
  expect(wentUp(false, true)).toBe(true)
  // Opened under a cover that was already there, or not known yet.
  expect(wentUp(null, true)).toBe(false)
  expect(wentUp(true, true)).toBe(false)
  expect(wentUp(true, false)).toBe(false)
})
