// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { renderToStaticMarkup } from "react-dom/server"
import { beforeAll, expect, it, vi } from "vitest"
import { setLocale } from "@/i18n"
import { GameTab } from "./game-tab"

const attached = { runtime: "A runtime 1.0", known: true, version: "0.2.0", program: "game.exe", found: null, update: null, invited: false }
const single = { server_id: "", address: "", name: "", local: false, switching_to: null, leaving: false, covered: false, can_switch: true, switch_error: null, attached }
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
  state.snap.play = { ...single, server_id: "local-0f3c9a1e5b7d42c8086e1f2a3b4c5d6e", address: "127.0.0.1:46060", name: "My test server", local: true }
  const online = renderToStaticMarkup(<GameTab />)
  for (const text of ["My test server", "Leave the server", "Quit game"]) expect(online).toContain(text)
  state.snap.play = single
  const alone = renderToStaticMarkup(<GameTab />)
  expect(alone).toContain("Quit game")
  expect(alone).not.toContain("Leave the server")
})
