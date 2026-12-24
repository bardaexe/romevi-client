// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { renderToStaticMarkup } from "react-dom/server"
import { expect, it } from "vitest"
import { isOld, Updating } from "./updating"

const MINUTE = 60_000
const drawn = (at: number | null, busy: boolean) => renderToStaticMarkup(<Updating at={at} busy={busy} />)

it("draws nothing for what is current, and says of the rest that or when", () => {
  const now = Date.now()
  expect(drawn(now, true)).toBe("")
  expect(drawn(null, true)).toBe("")
  expect(drawn(now - 5 * MINUTE, true)).toContain(">Updating<")
  expect(drawn(now - 5 * MINUTE, false)).toMatch(/>From [^<]*\d/)
})

it("takes a time to come as old", () => {
  expect(isOld(2000, 1000)).toBe(true)
  expect(isOld(1000, 1000)).toBe(false)
})
