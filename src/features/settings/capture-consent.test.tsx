// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { t } from "@/i18n"
import type { RunningCapture, ServerCaptures } from "@/api/types/snapshot"
import { CaptureConsentRow } from "./capture-consent"

const state = vi.hoisted(() => ({ snap: { capture_consent: [] as ServerCaptures[], captures_running: [] as RunningCapture[] } }))
vi.mock("@/state/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state) }))
vi.mock("@/api/settings", () => ({ endCapture: vi.fn(), forgetCapture: vi.fn() }))
/** Text as React writes it into markup. */
const html = (text: string) => text.replaceAll("'", "&#x27;")

afterEach(() => {
  state.snap.capture_consent = []
  state.snap.captures_running = []
})

it("says when no server asked for a screenshot yet", () => {
  const markup = renderToStaticMarkup(<CaptureConsentRow />)
  expect(markup).toContain(html(t("settings.privacy.captures")))
  expect(markup).toContain(t("settings.privacy.capturesNone"))
})

it("lists each server's kinds, allowed, refused and never asked, each with Forget", () => {
  state.snap.capture_consent = [
    { server: "srv-1", name: "Vice Roleplay", allowed: ["screenshots"], refused: ["microphone"], never_ask: [], last_screenshot: 1798200000 },
    { server: "srv-2", name: "Leaf City", allowed: [], refused: ["microphone"], never_ask: ["microphone"], last_screenshot: null },
  ]
  const markup = renderToStaticMarkup(<CaptureConsentRow />)
  for (const name of ["Vice Roleplay", "Leaf City"]) expect(markup).toContain(name)
  expect(markup).toContain(`>${t("settings.privacy.capturesScreenshots")}<`)
  expect(markup).toContain(`>${t("settings.privacy.capturesMicrophone")}<`)
  expect(markup).toContain(`>${t("settings.privacy.capturesAllowed")}<`)
  expect(markup).toContain(`>${t("settings.privacy.capturesRefused")}<`)
  expect(markup).toContain(html(t("settings.privacy.capturesNeverAsk")))
  expect(markup.match(new RegExp(`>${t("settings.privacy.capturesForget")}<`, "g"))).toHaveLength(3)
  expect(markup.match(new RegExp(`>${t("settings.privacy.capturesForgetAll")}<`, "g"))).toHaveLength(2)
})

it("a recording that runs is listed with an End, without any answer kept", () => {
  state.snap.captures_running = [{ server: "srv-1", id: 4, name: "Leaf City", kind: "microphone", since: 1798200000 }]
  const markup = renderToStaticMarkup(<CaptureConsentRow />)
  expect(markup).toContain(html(t("settings.privacy.capturesRunning", { name: "Leaf City" })))
  expect(markup).toContain(`>${t("settings.privacy.capturesEnd")}<`)
  expect(markup).not.toContain(t("settings.privacy.capturesNone"))
})
