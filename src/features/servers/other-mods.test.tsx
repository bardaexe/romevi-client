// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { beforeEach, expect, it, vi } from "vitest"
import { joinServer } from "./connect-link"
import { agree, OtherModsDialog, RestartDialog, useOtherMods } from "./other-mods"

const api = vi.hoisted(() => ({ agreed: false, joins: 0, mods: ["fps.dll"] }))
vi.mock("@/state/store", () => ({ useStore: Object.assign(vi.fn(), { getState: () => ({ setView: vi.fn() }) }) }))
vi.mock("@/state/refresh", () => ({ run: (call: Promise<unknown>) => call }))
vi.mock("sonner", () => ({ toast: Object.assign(vi.fn(), { error: vi.fn() }) }))
vi.mock("@/api/links", () => ({ onLink: vi.fn(), takeLink: vi.fn(), openLink: vi.fn() }))
vi.mock("@/api/play", () => ({
  // As the launcher: no join goes on before the player agreed.
  joinServer: async () => {
    api.joins += 1
    if (api.agreed) return { next: "switching" }
    return api.mods.length > 0 ? { next: "other_mods", mods: api.mods, server: "Vice Nights" } : { next: "restart", server: "Vice Nights" }
  },
  holdModsBack: async () => {
    api.agreed = true
    return null
  },
}))
vi.mock("@/components/ui/dialog", () => ({
  Dialog: ({ title, description, children, footer }: Record<string, ReactNode>) => (
    <div>
      {title}
      {description}
      {children}
      {footer}
    </div>
  ),
}))

beforeEach(() => {
  api.agreed = false
  api.joins = 0
  api.mods = ["fps.dll"]
  useOtherMods.setState({ question: null, answer: null })
})

const asked = () => vi.waitFor(() => expect(useOtherMods.getState().question).not.toBeNull())

it("joins without the other mods only once the player agreed", async () => {
  const joining = joinServer("id", "Joining")
  await asked()
  expect(useOtherMods.getState().question).toEqual({ mods: ["fps.dll"], server: "Vice Nights" })
  await agree()
  expect(await joining).toBe(true)
  expect(api.joins).toBe(2)
})

it("stays where it is when the player does not agree", async () => {
  const joining = joinServer("id", "Joining")
  await asked()
  useOtherMods.getState().answer!(false)
  expect(await joining).toBe(false)
  expect(api).toMatchObject({ agreed: false, joins: 1 })
})

it("asks once before a restart that ends the story, also without other mods", async () => {
  api.mods = []
  const joining = joinServer("id", "Joining")
  await asked()
  expect(useOtherMods.getState().question).toEqual({ mods: [], server: "Vice Nights" })
  await agree()
  expect(await joining).toBe(true)
  expect(api.joins).toBe(2)
  const html = renderToStaticMarkup(<RestartDialog server="Vice Nights" />)
  for (const text of ["Vice Nights", "What your story has not saved is lost.", "Restart and join", "Cancel"]) expect(html).toContain(text)
})

it("names every mod and the server", () => {
  const html = renderToStaticMarkup(<OtherModsDialog mods={["fps.dll", "trainer.asi"]} server="Vice Nights" />)
  for (const text of ["fps.dll", "trainer.asi", "Restart without them and join Vice Nights"]) expect(html).toContain(text)
})
