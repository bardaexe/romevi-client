// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { beforeEach, expect, it, vi } from "vitest"
import { joinServer } from "./connect-link"
import { agree, LeaveStoryDialog, OtherModsDialog, useOtherMods } from "./other-mods"

const api = vi.hoisted(() => ({ agreed: false, joins: 0, mods: ["fps.dll"], restarts: true }))
vi.mock("@/state/store", () => ({ useStore: Object.assign(vi.fn(), { getState: () => ({ setView: vi.fn() }) }) }))
vi.mock("@/state/refresh", () => ({ run: (call: Promise<unknown>) => call }))
vi.mock("sonner", () => ({ toast: Object.assign(vi.fn(), { error: vi.fn() }) }))
vi.mock("@/api/links", () => ({ onLink: vi.fn(), takeLink: vi.fn(), openLink: vi.fn() }))
vi.mock("@/api/play", () => ({
  // As the launcher: no join goes on before the player agreed.
  joinServer: async () => {
    api.joins += 1
    if (api.agreed) return { next: "switching" }
    if (api.mods.length > 0) return { next: "other_mods", mods: api.mods, viper: false, server: "Vice Nights" }
    return api.restarts ? { next: "restart", server: "Vice Nights", why: "You are in a mission." } : { next: "join", server: "Vice Nights" }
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
  api.restarts = true
  useOtherMods.setState({ question: null, answer: null })
})

const asked = () => vi.waitFor(() => expect(useOtherMods.getState().question).not.toBeNull())

it("joins without the other mods only once the player agreed", async () => {
  const joining = joinServer("id", "Joining")
  await asked()
  expect(useOtherMods.getState().question).toEqual({ mods: ["fps.dll"], viper: false, server: "Vice Nights", restarts: true, why: null })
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
  expect(useOtherMods.getState().question).toEqual({ mods: [], viper: false, server: "Vice Nights", restarts: true, why: "You are in a mission." })
  await agree()
  expect(await joining).toBe(true)
  expect(api.joins).toBe(2)
  const html = renderToStaticMarkup(<LeaveStoryDialog server="Vice Nights" restarts why="You are in a mission." />)
  for (const text of ["Vice Nights", "You are in a mission.", "What your story has not saved is lost.", "Restart and join", "Cancel"]) expect(html).toContain(text)
})

it("asks before the story ends in the running game, and says nothing of a restart", async () => {
  api.mods = []
  api.restarts = false
  const joining = joinServer("id", "Joining")
  await asked()
  expect(useOtherMods.getState().question).toMatchObject({ restarts: false, server: "Vice Nights" })
  await agree()
  expect(await joining).toBe(true)
  const html = renderToStaticMarkup(<LeaveStoryDialog server="Vice Nights" restarts={false} why={null} />)
  for (const text of ["Join Vice Nights?", "Your story stays at its last save.", "Cancel"]) expect(html).toContain(text)
  expect(html).not.toContain("estart")
})

it("names every mod and the server", () => {
  const html = renderToStaticMarkup(<OtherModsDialog mods={["fps.dll", "trainer.asi"]} viper={false} server="Vice Nights" />)
  for (const text of ["fps.dll", "trainer.asi", "Restart without them and join Vice Nights"]) expect(html).toContain(text)
  expect(html).not.toContain("VIper")
})

it("says that VIper is off while on the server", () => {
  const html = renderToStaticMarkup(<OtherModsDialog mods={["VIper"]} viper server="Vice Nights" />)
  expect(html).toContain("VIper is off while you are on the server. It is on again when you leave.")
})
