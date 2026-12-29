// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { expect, it } from "vitest"
import { NOTICE_MS, withoutClock } from "./endings"

it("gives each notice of the closed overlay one clock, by its own time or the usual one", () => {
  const notices = [{ id: 1 }, { id: 2, duration: 9000 }, { id: 3, duration: Infinity }]
  expect(withoutClock(notices, new Map())).toEqual([
    { id: 1, after: NOTICE_MS },
    { id: 2, after: 9000 },
  ])
  expect(withoutClock(notices, new Map([[1, 0]]))).toEqual([{ id: 2, after: 9000 }])
})
