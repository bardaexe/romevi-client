// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { formatBytes, t } from "@/i18n"
import type { AssetConsent } from "@/api/types/snapshot"
import { AssetConsentRow } from "./asset-consent"

const state = vi.hoisted(() => ({ kept: [] as AssetConsent[] }))
vi.mock("@/state/snapshot", () => ({ useSettings: () => ({ server_assets: { kept: state.kept } }) }))
vi.mock("@/state/refresh", () => ({ run: vi.fn() }))
vi.mock("@/api/settings", () => ({ forgetAssets: vi.fn() }))
/** Text as React writes it into markup. */
const html = (text: string) => text.replaceAll("'", "&#x27;")

afterEach(() => {
  state.kept = []
})

it("says when no server's files were answered for yet", () => {
  const markup = renderToStaticMarkup(<AssetConsentRow />)
  expect(markup).toContain(html(t("settings.privacy.assets")))
  expect(markup).toContain(t("settings.privacy.assetsNone"))
})

it("lists each server's answer with Forget", () => {
  state.kept = [
    { server: "srv-1", name: "Vice Roleplay", allow: true, approved_bytes: 2_469_606_195 },
    { server: "203.0.113.9:46060", name: "203.0.113.9:46060", allow: false, approved_bytes: 0 },
  ]
  const markup = renderToStaticMarkup(<AssetConsentRow />)
  expect(markup).toContain("Vice Roleplay")
  expect(markup).toContain(t("settings.privacy.assetsAllowed", { size: formatBytes(2_469_606_195) }))
  expect(markup).toContain(t("settings.privacy.assetsRefused"))
  expect(markup.match(new RegExp(`>${t("settings.privacy.assetsForget")}<`, "g"))).toHaveLength(2)
})
