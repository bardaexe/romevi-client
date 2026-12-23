// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { expect, it } from "vitest"
import { en } from "./messages/en"

it("never calls the overlay by another company's mark", () => {
  expect(JSON.stringify(en)).not.toMatch(/social\s*club/i)
})
