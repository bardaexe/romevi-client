// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { describe, expect, it } from "vitest"
import { waitsForStart } from "./game-settings-rules"

const none = new Set<string>()

describe("the next-start note", () => {
  it("shows only while a live game runs with another value of a start-only option", () => {
    const hdr = { key: "hdr", when: "start" as const, running: "off", value: "on" }
    expect(waitsForStart(hdr, true, true, none)).toBe(true)
    expect(waitsForStart({ ...hdr, value: "OFF" }, true, true, none)).toBe(false)
    // Not running, or a build that locks its settings while it runs: no note.
    expect(waitsForStart(hdr, false, true, none)).toBe(false)
    expect(waitsForStart(hdr, true, false, none)).toBe(false)
    // An option that changes at once never waits.
    expect(waitsForStart({ ...hdr, when: "now" }, true, true, none)).toBe(false)
    expect(waitsForStart({ ...hdr, when: "reset" }, true, true, none)).toBe(false)
  })

  it("falls back to what was changed while the game runs when it did not say", () => {
    const hdr = { key: "hdr", when: "start" as const, running: null, value: "on" }
    expect(waitsForStart(hdr, true, true, none)).toBe(false)
    expect(waitsForStart(hdr, true, true, new Set(["hdr"]))).toBe(true)
  })
})
