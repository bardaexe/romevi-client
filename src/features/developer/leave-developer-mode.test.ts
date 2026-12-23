// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { beforeEach, expect, it, vi } from "vitest"
import { leaveDeveloperMode } from "./leave-developer-mode"

const state = vi.hoisted(() => ({ snap: { play: null as object | null, settings: { telemetry_notice_accepted: false } } }))
const setDeveloper = vi.hoisted(() => vi.fn(async () => null))
const askTelemetryNotice = vi.hoisted(() => vi.fn(async () => true))
vi.mock("@/state/store", () => ({ useStore: { getState: () => state } }))
vi.mock("@/state/refresh", () => ({ run: (call: Promise<unknown>) => call }))
vi.mock("@/api/developer", () => ({ setDeveloper }))
vi.mock("@/features/shared/telemetry-notice", () => ({ askTelemetryNotice }))

beforeEach(() => {
  state.snap = { play: null, settings: { telemetry_notice_accepted: false } }
  setDeveloper.mockClear()
  askTelemetryNotice.mockReset().mockResolvedValue(true)
})

it("asks for the notice first while the game is on a server", async () => {
  state.snap.play = { address: "203.0.113.4:46060" }
  await leaveDeveloperMode()
  expect(askTelemetryNotice).toHaveBeenCalledOnce()
  expect(setDeveloper).toHaveBeenCalledWith({ developer_mode: false })
})

it("leaves Developer mode on when the notice is not accepted", async () => {
  state.snap.play = { address: "203.0.113.4:46060" }
  askTelemetryNotice.mockResolvedValue(false)
  await leaveDeveloperMode()
  expect(setDeveloper).not.toHaveBeenCalled()
})

it("does not ask off a server, or once the notice is accepted", async () => {
  await leaveDeveloperMode()
  // In single player with ROME VI in the game.
  state.snap.play = { address: "" }
  await leaveDeveloperMode()
  state.snap = { play: { address: "203.0.113.4:46060" }, settings: { telemetry_notice_accepted: true } }
  await leaveDeveloperMode()
  expect(askTelemetryNotice).not.toHaveBeenCalled()
  expect(setDeveloper).toHaveBeenCalledTimes(3)
})
