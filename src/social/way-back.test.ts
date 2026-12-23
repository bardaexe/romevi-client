// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { expect, it, vi } from "vitest"

vi.hoisted(() => vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined, removeItem: () => undefined }))
const { stepBack } = await import("./way-back")
const { useOpenProfile } = await import("@/features/social/open-profile")
const { useOpenTicket } = await import("@/features/social/open-ticket")
const { useOpenServer } = await import("@/features/servers/open-server")

it("goes back one step at a time, and then there is none", () => {
  const show = vi.fn()
  useOpenServer.getState().show("s1")
  useOpenProfile.getState().show("ana")
  // The profile is over everything.
  expect(stepBack({ conversation: "talk", show })).toBe(true)
  expect(useOpenProfile.getState().user).toBeNull()
  expect(show).not.toHaveBeenCalled()
  expect(stepBack({ conversation: "talk", show })).toBe(true)
  expect(show).toHaveBeenCalledWith(null)
  expect(stepBack({ conversation: null, show })).toBe(true)
  expect(useOpenServer.getState().id).toBeNull()
  expect(stepBack({ conversation: null, show })).toBe(false)
  useOpenTicket.getState().show("t1")
  expect(stepBack({ conversation: null, show })).toBe(true)
  expect(useOpenTicket.getState().id).toBeNull()
})
