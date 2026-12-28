// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { describe, expect, it } from "vitest"
import type { Snapshot } from "@/lib/types"
import { nextStep } from "./update-step"

const NOW = 1_000_000

const updater = (over: Partial<Snapshot["updater"]>): Snapshot["updater"] => ({
  state: "current",
  tag: null,
  error: null,
  restart_error: null,
  releases: "https://portal.romevi.net/downloads",
  self_update: true,
  got: 0,
  total: 0,
  limited_until: null,
  beside_a_game: false,
  waits: null,
  ...over,
})

describe("the launcher's update", () => {
  it("is looked for every sixth look", () => {
    const steps = [1, 2, 3, 4, 5, 6].map((look) => nextStep(updater({}), false, look, NOW))
    expect(steps).toEqual([null, null, null, null, null, "check"])
  })

  it("is tried again at every look after a failure, but not before the portal's time", () => {
    expect(nextStep(updater({ state: "failed", tag: "3.0.1" }), false, 1, NOW)).toBe("check")
    expect(nextStep(updater({ state: "failed", limited_until: NOW + 1 }), false, 6, NOW)).toBeNull()
    expect(nextStep(updater({ state: "failed", limited_until: NOW - 1 }), false, 1, NOW)).toBe("check")
  })

  it("is put in place again when that failed, never while a game or a job runs", () => {
    expect(nextStep(updater({ state: "downloaded" }), false, 1, NOW)).toBe("install")
    expect(nextStep(updater({ state: "downloaded" }), true, 1, NOW)).toBeNull()
    expect(nextStep(updater({ state: "downloading" }), false, 6, NOW)).toBeNull()
  })
})
