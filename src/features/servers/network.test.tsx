// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { renderToStaticMarkup } from "react-dom/server"
import { beforeAll, expect, it, vi } from "vitest"
import { setLocale } from "@/i18n"
import type { LocalServer } from "@/lib/types"
import { InviteForm, NetworkList } from "./network"

// The launcher's store reads the browser's storage; these parts need none of it.
vi.mock("@/state/store", () => ({ useStore: Object.assign(() => null, { getState: () => ({ setView: () => undefined }) }) }))
vi.mock("@/state/refresh", () => ({ run: vi.fn() }))

/** The server on this PC, which also answers the home network's question. */
const mine: LocalServer = {
  id: "local-0f3c9a1e5b7d42c8086e1f2a3b4c5d6e",
  address: "192.168.1.9:46060",
  port: 46060,
  name: "My test server",
  mode: "free-roam",
  players: 1,
  capacity: 8,
  page: null,
}
/** Another PC's server on the home network. */
const theirs: LocalServer = { ...mine, id: "local-7a1c9a1e5b7d42c8086e1f2a3b4c5d6e", address: "192.168.1.20:46060", name: "Living room" }

beforeAll(() => setLocale("en"))

it("lists the home network's servers but the one already shown as On this PC", () => {
  const html = renderToStaticMarkup(<NetworkList servers={[mine, theirs]} localId={mine.id} />)
  expect(html).toContain("On this network")
  expect(html).toContain("Living room")
  expect(html).toContain("192.168.1.20:46060")
  expect(html).not.toContain("My test server")
})

it("shows nothing when no server answers", () => {
  expect(renderToStaticMarkup(<NetworkList servers={[]} localId={null} />)).toBe("")
})

it("offers an invite code field", () => {
  const html = renderToStaticMarkup(<InviteForm />)
  expect(html).toContain("Join with a code")
  expect(html).toContain("XXXX-XXXX-XXXX")
})
