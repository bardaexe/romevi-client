// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { beforeAll, expect, it, vi } from "vitest"
import { setLocale } from "@/i18n"
import type { AddressFound } from "@/lib/types"
import { TrustDialog } from "./direct-connect-dialog"

// The launcher's store reads the browser's storage; the question needs none of it.
vi.mock("@/state/store", () => ({ useStore: Object.assign(() => null, { getState: () => ({ setView: () => undefined }) }) }))
vi.mock("@/state/refresh", () => ({ run: vi.fn() }))
// Portals are not emitted by server rendering: keep the dialog's own parts.
vi.mock("@/components/ui/dialog", () => ({
  Dialog: ({ title, description, children, footer }: Record<string, ReactNode>) => (
    <div>
      <h2>{title}</h2>
      <p>{description}</p>
      {children}
      <footer>{footer}</footer>
    </div>
  ),
}))

type Server = Extract<AddressFound, { kind: "server" }>
const server: Server = { kind: "server", address: "203.0.113.7:46060", name: "Friday night", mode: "free-roam", players: 2, capacity: 8, question: null }
const shown = (question: Server["question"]) => renderToStaticMarkup(<TrustDialog server={{ ...server, question }} close={() => undefined} agree={() => undefined} />)

beforeAll(() => setLocale("en"))

it("says that nobody can check a server it sees for the first time, with its fingerprint", () => {
  const html = shown({ why: "unknown", fingerprint: "3fa9 c1d2 e5b6 a798" })
  expect(html).toContain("can&#x27;t check who runs this server")
  expect(html).toContain("Friday night")
  expect(html).toContain("203.0.113.7:46060")
  expect(html).toContain("3fa9 c1d2 e5b6 a798")
  expect(html).toContain("Join anyway")
})

it("shows both fingerprints of a server whose key changed", () => {
  const html = shown({ why: "changed", fingerprint: "3fa9 c1d2 e5b6 a798", before: "8877 6655 4433 2211" })
  expect(html).toContain("identity changed")
  expect(html).toContain("3fa9 c1d2 e5b6 a798")
  expect(html).toContain("8877 6655 4433 2211")
})

it("says when only the portal's word is gone from it", () => {
  const html = shown({ why: "changed", fingerprint: "3fa9 c1d2 e5b6 a798", before: "3fa9 c1d2 e5b6 a798" })
  expect(html).toContain("no longer names")
  expect(html.split("3fa9 c1d2 e5b6 a798")).toHaveLength(2)
})
