// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { t } from "@/i18n"
import type { ServerSites } from "@/api/types/snapshot"
import { SiteConsentRow } from "./site-consent"

const state = vi.hoisted(() => ({ snap: { site_consent: [] as ServerSites[] } }))
vi.mock("@/state/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state) }))
vi.mock("@/api/settings", () => ({ forgetSite: vi.fn() }))
/** Text as React writes it into markup. */
const html = (text: string) => text.replaceAll("'", "&#x27;")

afterEach(() => {
  state.snap.site_consent = []
})

it("says when no server's pages were answered yet", () => {
  const markup = renderToStaticMarkup(<SiteConsentRow />)
  expect(markup).toContain(html(t("settings.privacy.sites")))
  expect(markup).toContain(t("settings.privacy.sitesNone"))
})

it("lists each server's sites, allowed and not, each with Forget", () => {
  state.snap.site_consent = [
    { server: "srv-1", name: "Vice Roleplay", allowed: ["https://cdn.example.com"], refused: ["https://tracker.example.net"] },
  ]
  const markup = renderToStaticMarkup(<SiteConsentRow />)
  expect(markup).toContain("Vice Roleplay")
  expect(markup).toContain("https://cdn.example.com")
  expect(markup).toContain("https://tracker.example.net")
  expect(markup).toContain(t("settings.privacy.sitesAllowed"))
  expect(markup).toContain(t("settings.privacy.sitesRefused"))
  expect(markup.match(new RegExp(`>${t("settings.privacy.sitesForget")}<`, "g"))).toHaveLength(2)
  expect(markup).toContain(t("settings.privacy.sitesForgetAll"))
})
