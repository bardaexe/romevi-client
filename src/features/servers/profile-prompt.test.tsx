// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { setLocale, t } from "@/i18n"
import { loadPack } from "@/i18n/test-packs"
import type { ProfilePrompt } from "@/lib/types"
import { initialChoice, ProfilePromptDialog } from "./profile-prompt"

const state = vi.hoisted(() => ({ snap: { profile_prompt: null as ProfilePrompt | null } }))
const profileAnswer = vi.hoisted(() => vi.fn())
vi.mock("@/state/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state) }))
vi.mock("@/api/account", () => ({ profileAnswer }))
// Portals are not emitted by server rendering: keep the dialog's own parts.
vi.mock("@/components/ui/dialog", () => ({
  Dialog: ({ eyebrow, title, description, children, footer }: Record<string, ReactNode>) => (
    <div>
      <p>{eyebrow}</p>
      <h2>{title}</h2>
      <p>{description}</p>
      {children}
      <footer>{footer}</footer>
    </div>
  ),
}))
afterEach(() => {
  state.snap.profile_prompt = null
  setLocale("en")
  profileAnswer.mockClear()
})

for (const tag of ["de", "fa"]) loadPack(tag)

/** Text as React writes it into markup. */
const html = (text: string) => text.replaceAll("'", "&#x27;")

const PROMPT: ProfilePrompt = {
  id: "0193b7d2-aaaa-7000-8000-000000000001",
  server: "Vice Roleplay",
  fields: ["avatar", "nickname", "email"],
  email_verified: true,
  expires_in: 118,
}

it("shows nothing while no server asks", () => {
  expect(renderToStaticMarkup(<ProfilePromptDialog />)).toBe("")
})

it("names the server, asks field by field and warns about the email address", () => {
  state.snap.profile_prompt = PROMPT
  const markup = renderToStaticMarkup(<ProfilePromptDialog />)
  expect(markup).toContain("<span class=\"font-semibold text-fg\">Vice Roleplay</span> asks to see:")
  for (const field of PROMPT.fields) expect(markup).toContain(t(`servers.profile.fields.${field}`))
  expect(markup).not.toContain(t("servers.profile.fields.about"))
  // The picture and the nickname are always shared: no box. The email address waits for the
  // player's own tick; the other box is "Don't ask again".
  expect(markup.match(/type="checkbox"/g)).toHaveLength(2)
  expect(markup.match(/checked=""/g)).toBeNull()
  expect(markup.match(new RegExp(t("servers.profile.always"), "g"))).toHaveLength(2)
  expect(markup).toContain(html(t("servers.profile.emailWarning")))
  expect(markup).toContain(html(t("servers.profile.neverAsk")))
  expect(markup).toContain("118 s left")
  // Rendering answers nothing.
  expect(profileAnswer).not.toHaveBeenCalled()
})

it("asks without the warning when the email address is not asked for", () => {
  state.snap.profile_prompt = { ...PROMPT, fields: ["nickname"] }
  const markup = renderToStaticMarkup(<ProfilePromptDialog />)
  expect(markup).not.toContain(html(t("servers.profile.emailWarning")))
  expect([...initialChoice(PROMPT)]).toEqual([])
  expect([...initialChoice({ ...PROMPT, fields: ["about", "screenshots"] })]).toEqual(["about"])
})

it.each(["de", "fa"])("is translated in %s", (locale) => {
  setLocale(locale)
  state.snap.profile_prompt = PROMPT
  const markup = renderToStaticMarkup(<ProfilePromptDialog />)
  expect(t("servers.profile.title")).not.toBe("Share your ROME VI profile?")
  expect(markup).toContain(html(t("servers.profile.title")))
  expect(markup).toContain("Vice Roleplay")
})

it("warns about screenshots, which start unticked", () => {
  state.snap.profile_prompt = { ...PROMPT, fields: ["username", "screenshots"] }
  const markup = renderToStaticMarkup(<ProfilePromptDialog />)
  expect(markup).toContain(html(t("servers.profile.fields.screenshots")))
  expect(markup).toContain(html(t("servers.profile.screenshotsWarning")))
  expect(markup).not.toContain(html(t("servers.profile.emailWarning")))
  expect(markup.match(/checked=""/g)).toBeNull()
})
