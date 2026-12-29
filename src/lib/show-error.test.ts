// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { expect, it } from "vitest"
import { readableFor } from "./show-error"

it("keeps a short notice as long as before, and one of several sentences until it can be read", () => {
  expect(readableFor("No game is running")).toBe(4000)
  const newer =
    "This server runs a newer version of ROME VI than yours. Update ROME VI in Vice Mods, then start the game again. If there is no update yet, it is still in their review: until then you can join servers that have not updated."
  expect(readableFor(newer)).toBeGreaterThan(14_000)
  expect(readableFor(newer)).toBeLessThan(20_000)
})
