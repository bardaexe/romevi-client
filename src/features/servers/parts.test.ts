// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, it, vi } from "vitest"
import type { PlayState } from "@/lib/types"
import { playingHere } from "./parts"

// The launcher's store reads the browser's storage; this needs none of it.
vi.mock("@/state/store", () => ({ useStore: Object.assign(() => null, { getState: () => ({ setView: () => undefined }) }) }))
vi.mock("@/state/refresh", () => ({ run: vi.fn() }))

const play: PlayState = {
  server_id: "0193b3f2-7c1a-7d2e-9f00-1234567890ab",
  address: "192.168.1.20:46060",
  name: "A",
  local: false,
  connection: { state: "connected", seconds_left: null },
  switching_to: null,
  leaving: false,
  covered: false,
  can_switch: true,
  switch_error: null,
  attached: null,
}

it("knows the server the game plays on, and every other one is a switch", () => {
  expect(playingHere(null, play.server_id)).toBe(false)
  expect(playingHere(play, play.server_id)).toBe(true)
  expect(playingHere(play, "0193b3f2-7c1a-7d2e-9f00-0000000000bb")).toBe(false)
  // A server on the home network by its address, the one on this PC by `local`.
  expect(playingHere(play, null, "192.168.1.20:46060")).toBe(true)
  expect(playingHere(play, null, "192.168.1.21:46060")).toBe(false)
  expect(playingHere(play, null)).toBe(false)
  expect(playingHere({ ...play, local: true }, null)).toBe(true)
  // Back in single player it is on none.
  expect(playingHere({ ...play, server_id: "", address: "", name: "" }, "")).toBe(false)
})
