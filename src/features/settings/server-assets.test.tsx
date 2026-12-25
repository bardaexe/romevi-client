// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { renderToStaticMarkup } from "react-dom/server"
import { expect, it, vi } from "vitest"
import { t } from "@/i18n"
import { ServerAssetsGroup } from "./server-assets"

vi.mock("@/state/snapshot", () => ({ useSettings: () => ({ server_assets: { choice: "ask", cache_gb: 20 } }) }))
vi.mock("@/api/settings", () => ({ setSettings: vi.fn() }))
vi.mock("@/state/refresh", () => ({ run: vi.fn() }))

it("offers Ask, Always and Never, and no size limit", () => {
  const markup = renderToStaticMarkup(<ServerAssetsGroup />)
  for (const label of [t("settings.serverAssets.ask"), t("settings.serverAssets.always"), t("settings.serverAssets.never")]) expect(markup).toContain(`>${label}<`)
  expect(markup).not.toContain("MB")
  expect(markup).toContain('value="20"')
})
