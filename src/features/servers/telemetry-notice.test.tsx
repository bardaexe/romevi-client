// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { beforeEach, expect, it, vi } from "vitest"
import { t } from "@/i18n"
import { joinAddress, joinLan, joinLocal, joinServer } from "./connect-link"
import { accept, askTelemetryNotice, NoticeDialog, TelemetryNotice, useTelemetryNotice } from "@/features/shared/telemetry-notice"

const state = vi.hoisted(() => ({
  snap: { brand: { portal: "https://portal.example" }, settings: { developer: { on: false } } },
  setView: vi.fn(),
}))
const api = vi.hoisted(() => ({ accepted: false, joins: [] as string[] }))
vi.mock("@/state/store", () => ({
  useStore: Object.assign((select: (s: typeof state) => unknown) => select(state), { getState: () => state }),
}))
vi.mock("@/state/refresh", () => ({ run: (call: Promise<unknown>) => call }))
vi.mock("sonner", () => ({ toast: Object.assign(vi.fn(), { error: vi.fn() }) }))
vi.mock("@/api/settings", () => ({
  acceptTelemetryNotice: async () => {
    api.accepted = true
    return null
  },
}))
vi.mock("@/api/links", () => ({ onLink: vi.fn(), takeLink: vi.fn(), openLink: vi.fn() }))
vi.mock("@/api/play", () => {
  // As the launcher: no join starts before the notice is accepted.
  const join = (where: string) => async () => {
    api.joins.push(where)
    return { next: api.accepted ? "started" : "telemetry_notice" }
  }
  return { joinServer: join("listed"), joinLocal: join("local"), joinLan: join("lan"), joinAddress: join("address"), getServerInfo: vi.fn() }
})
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

beforeEach(() => {
  api.accepted = false
  api.joins = []
  state.setView.mockClear()
  state.snap.settings.developer.on = false
  useTelemetryNotice.setState({ answer: null, reading: false })
})

/** Waits until the notice asks. */
const asked = () => vi.waitFor(() => expect(useTelemetryNotice.getState().answer).not.toBeNull())
/** The player presses Not now. */
const decline = () => useTelemetryNotice.getState().answer!(false)

it.each([
  ["listed", () => joinServer("id", "Joining")],
  ["local", () => joinLocal("Joining")],
  ["lan", () => joinLan("192.0.2.4:46060", "Joining")],
  ["address", () => joinAddress("play.example.com:46060", null, "Joining")],
])("a %s join waits for the notice, and goes on once it is accepted", async (where, join) => {
  const joining = join()
  await asked()
  expect(api.joins).toEqual([where])
  await accept()
  expect(await joining).toBe(true)
  expect(api.joins).toEqual([where, where])
  // From now on it does not ask.
  expect(await join()).toBe(true)
  expect(useTelemetryNotice.getState().answer).toBeNull()
})

it("a declined notice starts nothing", async () => {
  const joining = joinServer("id", "Joining")
  await asked()
  decline()
  expect(await joining).toBe(false)
  expect(api.joins).toHaveLength(1)
  expect(api.accepted).toBe(false)
  expect(state.setView).not.toHaveBeenCalled()
})

it("a newer join takes the notice over from one still waiting", async () => {
  const first = askTelemetryNotice()
  const second = askTelemetryNotice()
  expect(await first).toBe(false)
  await accept()
  expect(await second).toBe(true)
})

it("says what, what for, how long and who, and offers both answers before a join", () => {
  expect(renderToStaticMarkup(<TelemetryNotice />)).toBe("")
  const markup = renderToStaticMarkup(<NoticeDialog asking />)
  for (const words of ["What is recorded.", "What it is for.", "90 days", "The ROME VI team.", "If you do not accept."]) expect(markup).toContain(words)
  expect(markup).toContain(t("servers.records.accept"))
  expect(markup).toContain(t("servers.records.notNow"))
  expect(markup).not.toContain(t("servers.records.developer"))
})

it("only reads from Settings, and says when Developer mode records nothing", () => {
  state.snap.settings.developer.on = true
  const markup = renderToStaticMarkup(<NoticeDialog asking={false} />)
  expect(markup).toContain(t("common.close"))
  expect(markup).not.toContain(t("servers.records.accept"))
  expect(markup).toContain(t("servers.records.developer"))
})
