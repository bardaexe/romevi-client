// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { renderToStaticMarkup } from "react-dom/server"
import { beforeEach, expect, it, vi } from "vitest"
import { t } from "@/i18n"
import { GeneralSection } from "./general-section"

const state = vi.hoisted(() => ({
  snap: {
    version: "1.0.0",
    job: { running: false },
    active_builds: 0,
    updater: { state: "idle" },
    settings: { discord_presence: true, developer: { on: false } },
  },
  screenshot: false,
  setScreenshot: () => {},
}))
vi.mock("@/state/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state) }))
// Rows of their own, with their own state.
vi.mock("./language-row", () => ({ LanguageRow: () => null }))
vi.mock("./site-consent", () => ({ SiteConsentRow: () => null }))
vi.mock("./asset-consent", () => ({ AssetConsentRow: () => null }))
vi.mock("@/features/bench/never-ask-row", () => ({ NeverAskShareRow: () => null }))

/** Text as React writes it into markup. */
const html = (text: string) => text.replaceAll("'", "&#x27;")

beforeEach(() => {
  state.snap.settings.developer.on = false
})

it("has what ROME VI records to read, and no switch for it", () => {
  const markup = renderToStaticMarkup(<GeneralSection />)
  expect(markup).toContain(html(t("settings.privacy.recordsHint")))
  expect(markup).toContain(t("settings.privacy.recordsRead"))
  const switches = markup.match(/<button[^>]*role="switch"[^>]*>/g) ?? []
  expect(switches.length).toBeGreaterThan(0)
  expect(switches.some((tag) => tag.includes(t("settings.privacy.records")))).toBe(false)
})

it("says in Developer mode that nothing is recorded", () => {
  state.snap.settings.developer.on = true
  const markup = renderToStaticMarkup(<GeneralSection />)
  expect(markup).toContain(html(t("settings.privacy.recordsDeveloper")))
  expect(markup).not.toContain(html(t("settings.privacy.recordsHint")))
})
