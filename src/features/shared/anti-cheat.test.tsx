// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { renderToStaticMarkup } from "react-dom/server"
import { beforeAll, expect, it, vi } from "vitest"
import { setLocale } from "@/i18n"
import type { AntiCheatState } from "@/lib/types"
import { AntiCheatNotice } from "./anti-cheat"

const launcher: { snap: { brand: { anti_cheat?: AntiCheatState } } } = { snap: { brand: {} } }
vi.mock("@/state/store", () => ({ useStore: (read: (state: typeof launcher) => unknown) => read(launcher) }))

/** The line over the server list while the launcher says `anti_cheat`. */
function line(anti_cheat?: AntiCheatState) {
  launcher.snap = { brand: { anti_cheat } }
  return renderToStaticMarkup(<AntiCheatNotice />)
}

beforeAll(() => setLocale("en"))

it("says plainly that there is none, also for a launcher that says nothing", () => {
  expect(line("none")).toContain("This launcher comes without the anti-cheat.")
  expect(line()).toBe(line("none"))
})

it("is quiet while the anti-cheat is there and well", () => {
  for (const state of ["installed", "opening", "ready", "watching"] as const) expect(line(state)).toBe("")
  for (const state of ["off", "offline", "refused", "outdated", "stopped"] as const) expect(line(state)).not.toBe("")
})
