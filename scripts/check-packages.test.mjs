// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, it } from "vitest"
import { allowed, refused } from "./check-packages.mjs"

it("takes a choice with one good side, and a pair with two", () => {
  expect(["MIT", "(GPL-2.0-only OR MIT)", "MIT AND ISC"].every(allowed)).toBe(true)
  expect(["Unknown", "SEE LICENSE IN LICENSE", "MIT AND BUSL-1.1", "GPL-2.0-only", ""].some(allowed)).toBe(false)
})

it("names what may not ship", () => {
  expect(refused({ MIT: [{ name: "clsx" }], Unknown: [{ name: "stream-chat" }] })).toEqual(["stream-chat: Unknown"])
})
