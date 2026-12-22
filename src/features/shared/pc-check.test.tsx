// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { renderToStaticMarkup } from "react-dom/server"
import { beforeAll, expect, it, vi } from "vitest"
import { setLocale } from "@/i18n"
import servers from "@/i18n/messages/en/servers"
import type { PcCheck } from "@/lib/types"
import { PcCheckNotice, PcCheckRow } from "./pc-check"

const launcher: { snap: { brand: { pc_check?: PcCheck | null } } } = { snap: { brand: {} } }
vi.mock("@/state/store", () => ({ useStore: (read: (state: typeof launcher) => unknown) => read(launcher) }))

/** What the server list and the settings say about `check`. */
function said(check?: Partial<PcCheck> | null) {
  launcher.snap = { brand: { pc_check: check && { reason: null, memory_integrity: null, pass_until: null, ...check } } }
  return { list: renderToStaticMarkup(<PcCheckNotice />), settings: renderToStaticMarkup(<PcCheckRow />) }
}

beforeAll(() => setLocale("en"))

it("says nothing until a PC was checked", () => {
  for (const check of [undefined, null]) expect(said(check)).toEqual({ list: "", settings: "" })
})

it("is quiet on the server list for a PC that is ready", () => {
  const ready = said({ memory_integrity: false })
  expect(ready.list).toBe("")
  expect(ready.settings).toContain("There is nothing to do.")
  expect(ready.settings).toContain("It is not needed to play.")
  expect(said({ memory_integrity: true }).settings).not.toContain("Memory integrity")
})

it("says what to do, and until when the PC may join all the same", () => {
  const off = said({ reason: "secure_boot_off" })
  expect(off.list).toContain("Secure Boot is switched off")
  expect(off.settings).toContain("UEFI Firmware Settings")
  const pass = said({ reason: "not_confirmed", pass_until: Date.UTC(2027, 2, 9, 12) / 1000 })
  expect(pass.settings).toContain("until March 9, 2027")
  expect(pass.settings).not.toContain("UEFI Firmware Settings")
})

it("speaks of what to do, never of guilt", () => {
  expect(JSON.stringify(servers.pcCheck)).not.toMatch(/detect|\bbanned\b/i)
})
