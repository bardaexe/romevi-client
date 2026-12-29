// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { renderToStaticMarkup } from "react-dom/server"
import { beforeAll, expect, it, vi } from "vitest"
import { setLocale } from "@/i18n"
import { GameTab } from "./game-tab"

const attached = { runtime: "A runtime 1.0", known: true, version: "0.2.0", program: "game.exe", found: null, update: null, invited: false, join: null }
const single = { server_id: "", address: "", name: "", local: false, connection: null, switching_to: null, leaving: false, covered: false, can_switch: true, switch_error: null, attached }
const state = vi.hoisted(() => ({ snap: { play: null as unknown, job: { stage: "" } } }))
vi.mock("@/state/store", () => ({ useStore: Object.assign((pick: (s: unknown) => unknown) => pick(state), { getState: () => state }) }))
vi.mock("@/state/snapshot", () => ({ useJob: () => null, useProject: () => null }))
vi.mock("@/state/refresh", () => ({ run: vi.fn() }))
vi.mock("@/features/project/activity-tab", () => ({ ActivityTab: () => null }))
vi.mock("@/features/project/changes-tab", () => ({ ChangesTab: () => null }))
vi.mock("@/features/project/activity-feed", () => ({ ActivityFeedSection: () => null, ActivityGroup: () => null }))
vi.mock("@/features/bench/session-details", () => ({ FpsSummary: () => null }))

beforeAll(() => setLocale("en"))

it("leaves a server that has no page of its own, and offers nothing to leave in single player", () => {
  state.snap.play = { ...single, server_id: "local-0f3c9a1e5b7d42c8086e1f2a3b4c5d6e", address: "127.0.0.1:46060", name: "My test server", local: true, connection: { state: "connected", seconds_left: null } }
  const online = renderToStaticMarkup(<GameTab />)
  for (const text of ["My test server", "Leave the server", "Quit game"]) expect(online).toContain(text)
  state.snap.play = single
  const alone = renderToStaticMarkup(<GameTab />)
  expect(alone).toContain("Quit game")
  expect(alone).not.toContain("Leave the server")
})

it("says that the server is lost and for how long the game tries, not that it plays there", () => {
  const on = { ...single, server_id: "1", address: "203.0.113.7:46060", name: "Vice" }
  const shown = (now: string, seconds_left: number | null) => {
    state.snap.play = { ...on, connection: { state: now, seconds_left } }
    return renderToStaticMarkup(<GameTab />)
  }
  expect(shown("lost", 42)).toContain("for 42 s more")
  expect(shown("lost", null)).toContain("The connection to the server is lost")
  expect(shown("connecting", null)).toContain("Connecting to the server")
  expect(shown("connected", null)).not.toContain("onnecti")
})
