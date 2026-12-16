// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { afterEach, describe, expect, it, vi } from "vitest"

// Inside the Tauri window every link goes through the launcher's own open_link action, never
// the opener plugin (its permission has no URL scope, so it refused every link), and a refusal
// reaches the caller instead of vanishing.

const invoke = vi.fn()
vi.mock("@tauri-apps/api/core", () => ({ invoke }))
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: () => Promise.reject(new Error("must not be asked")) }))

async function apiInTauri() {
  vi.resetModules()
  vi.stubGlobal("window", { __TAURI_INTERNALS__: {} })
  return import("./links")
}

afterEach(() => {
  invoke.mockReset()
  vi.unstubAllGlobals()
})

describe("openUrl in the window", () => {
  it("asks the launcher to open the link", async () => {
    invoke.mockResolvedValue(null)
    const { openUrl } = await apiInTauri()
    await openUrl("https://vicemods6.com/mods/maksim-mods/menyoo")
    expect(invoke).toHaveBeenCalledTimes(1)
    expect(invoke).toHaveBeenCalledWith("act", { action: { area: "system", type: "open_link", url: "https://vicemods6.com/mods/maksim-mods/menyoo" } })
  })

  it("passes the launcher's refusal on", async () => {
    invoke.mockRejectedValue("Only https links can be opened from the launcher.")
    const { openUrl } = await apiInTauri()
    await expect(openUrl("http://example.com")).rejects.toBe("Only https links can be opened from the launcher.")
  })
})
