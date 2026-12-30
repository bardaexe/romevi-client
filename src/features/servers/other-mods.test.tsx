// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { beforeEach, expect, it, vi } from "vitest"
import { joinServer } from "./connect-link"
import { agree, AskedNow, LeaveStoryDialog, OtherModsDialog, useOtherMods } from "./other-mods"

const api = vi.hoisted(() => ({ agreed: null as boolean | null, joins: 0, mods: ["fps.dll"], restarts: true }))
vi.mock("@/state/store", () => ({ useStore: Object.assign(vi.fn(), { getState: () => ({ setView: vi.fn() }) }) }))
vi.mock("@/state/refresh", () => ({ run: (call: Promise<unknown>) => call }))
vi.mock("sonner", () => ({ toast: Object.assign(vi.fn(), { error: vi.fn() }) }))
vi.mock("@/api/links", () => ({ onLink: vi.fn(), takeLink: vi.fn(), openLink: vi.fn() }))
vi.mock("@/api/play", () => ({
  // As the launcher: no join goes on before the player agreed.
  joinServer: async () => {
    api.joins += 1
    const agreed = api.agreed
    api.agreed = null
    // As the launcher: a yes to a restart is one to a join too, but not the other way round.
    if (agreed || (agreed === false && !api.restarts)) return { next: "switching" }
    if (api.mods.length > 0) return { next: "other_mods", mods: api.mods, viper: false, server: "Vice Nights" }
    return api.restarts ? { next: "restart", server: "Vice Nights", why: "You are in a mission." } : { next: "join", server: "Vice Nights" }
  },
  holdModsBack: async (restart: boolean) => {
    api.agreed = restart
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
  api.agreed = null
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
  await agree(true)
  expect(await joining).toBe(true)
  expect(api.joins).toBe(2)
})

it("stays where it is when the player does not agree", async () => {
  const joining = joinServer("id", "Joining")
  await asked()
  useOtherMods.getState().answer!(false)
  expect(await joining).toBe(false)
  expect(api).toMatchObject({ agreed: null, joins: 1 })
})

it("asks once before a restart that ends the story, also without other mods", async () => {
  api.mods = []
  const joining = joinServer("id", "Joining")
  await asked()
  expect(useOtherMods.getState().question).toEqual({ mods: [], viper: false, server: "Vice Nights", restarts: true, why: "You are in a mission." })
  await agree(true)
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
  await agree(false)
  expect(await joining).toBe(true)
  const html = renderToStaticMarkup(<LeaveStoryDialog server="Vice Nights" restarts={false} why={null} />)
  for (const text of ["Join Vice Nights?", "Your story stays at its last save.", "Cancel"]) expect(html).toContain(text)
  expect(html).not.toContain("estart")
})

it("follows what the game says while the question is open", async () => {
  api.mods = []
  const joining = joinServer("id", "Joining")
  await asked()
  const question = useOtherMods.getState().question!
  const shown = (now: { restart: boolean; why: string | null } | null) => renderToStaticMarkup(<AskedNow question={question} now={now} />)
  expect(shown(null)).toContain("Restart and join")
  expect(shown({ restart: true, why: "Your story is still loading." })).toContain("Your story is still loading.")
  expect(shown({ restart: false, why: null })).toContain("Join Vice Nights?")
  expect(shown({ restart: false, why: null })).not.toContain("estart")
  api.restarts = false
  await agree(false)
  expect(await joining).toBe(true)
})

it("asks again when a restart became necessary after a yes to a plain join", async () => {
  api.mods = []
  api.restarts = false
  const joining = joinServer("id", "Joining")
  await asked()
  // A mission began just as they pressed Join.
  api.restarts = true
  await agree(false)
  await asked()
  expect(useOtherMods.getState().question).toMatchObject({ restarts: true, why: "You are in a mission." })
  useOtherMods.getState().answer!(false)
  expect(await joining).toBe(false)
  expect(api.joins).toBe(2)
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
