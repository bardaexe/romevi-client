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
    settings: { gameplay_telemetry: true, discord_presence: true, developer: { on: false } },
  },
  screenshot: false,
  setScreenshot: () => {},
}))
vi.mock("@/state/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state) }))
// Rows of their own, with their own state.
vi.mock("./language-row", () => ({ LanguageRow: () => null }))
vi.mock("./site-consent", () => ({ SiteConsentRow: () => null }))
vi.mock("@/features/bench/never-ask-row", () => ({ NeverAskShareRow: () => null }))

/** Text as React writes it into markup. */
const html = (text: string) => text.replaceAll("'", "&#x27;")

/** The telemetry switch's own tag. */
function telemetrySwitch(markup: string): string {
  const label = `aria-label="${t("settings.privacy.telemetry")}"`
  return markup.match(/<[^>]+>/g)!.find((tag) => tag.includes(label))!
}

beforeEach(() => {
  state.snap.settings.developer.on = false
})

it("shows the player's own telemetry choice", () => {
  const markup = renderToStaticMarkup(<GeneralSection />)
  expect(markup).toContain(html(t("settings.privacy.telemetryHint")))
  expect(telemetrySwitch(markup)).toContain('aria-checked="true"')
  expect(telemetrySwitch(markup)).not.toContain("disabled=")
})

it("says in Developer mode that no telemetry is sent, whatever was chosen", () => {
  state.snap.settings.developer.on = true
  const markup = renderToStaticMarkup(<GeneralSection />)
  expect(markup).toContain(html(t("settings.privacy.telemetryDeveloper")))
  expect(markup).not.toContain(html(t("settings.privacy.telemetryHint")))
  expect(telemetrySwitch(markup)).toContain('aria-checked="false"')
  expect(telemetrySwitch(markup)).toContain("disabled=")
})
