// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { registerCatalog, setLocale } from "@/i18n"
import type { Account } from "@/lib/types"

const state = vi.hoisted(() => {
  // The window's store reads what this PC remembers.
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined, removeItem: () => undefined })
  vi.stubGlobal("matchMedia", () => ({ matches: true, addEventListener() {}, removeEventListener() {} }))
  return { account: null as Account | null, loaded: true, signingIn: false, error: null, load: async () => undefined, signIn: async () => null }
})
// Server rendering shows a store's first state only: the account is set here instead.
vi.mock("@/state/account", () => ({
  useAccount: Object.assign((select: (now: typeof state) => unknown = (now) => now) => select(state), { getState: () => state, subscribe: () => () => undefined }),
}))
const { LauncherSocial } = await import("./host")
const { FriendsRail } = await import("./friends")
const { SupportView } = await import("./support-view")

const player: Account = { id: "me", username: "player", nickname: "Player", roles: [], trusted: true }

function drawn(account: Account | null) {
  state.account = account
  return renderToStaticMarkup(
    <LauncherSocial>
      {/* The portal's own rail draws in a browser only. */}
      {account === null && <FriendsRail />}
      <SupportView />
    </LauncherSocial>,
  )
}

afterEach(() => setLocale("en"))

it("asks for a sign-in where the friends and tickets would be", () => {
  expect(drawn(null).match(/Sign in</g)).toHaveLength(2)
  const signedIn = drawn(player)
  expect(signedIn).not.toContain("Sign in<")
  expect(signedIn).toContain("New ticket")
})

it("a language pack translates the shared words", () => {
  registerCatalog("sv", { name: "Svenska", rtl: false }, { social: { support: { newTicket: "Nytt ärende" } } })
  setLocale("sv")
  const words = drawn(player)
  expect(words).toContain("Nytt ärende")
  // What the pack leaves out is said in English.
  expect(words).toContain("Ask us anything")
})
