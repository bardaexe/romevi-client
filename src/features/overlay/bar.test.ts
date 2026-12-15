// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest"
import { playedFor } from "./bar"

const MIN = 60_000

describe("in-game bar", () => {
  it("says how long the game has run", () => {
    expect(playedFor(0, 59_999)).toEqual({ kind: "justStarted" })
    expect(playedFor(0, MIN)).toEqual({ kind: "minutes", minutes: 1 })
    expect(playedFor(0, 59 * MIN + 59_000)).toEqual({ kind: "minutes", minutes: 59 })
    expect(playedFor(0, 60 * MIN)).toEqual({ kind: "hours", hours: 1, minutes: 0 })
    expect(playedFor(0, 135 * MIN)).toEqual({ kind: "hours", hours: 2, minutes: 15 })
  })

  it("never counts backwards when the clock is behind the start", () => {
    expect(playedFor(10 * MIN, 0)).toEqual({ kind: "justStarted" })
  })
})
