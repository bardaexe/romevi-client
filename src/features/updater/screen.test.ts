// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest"
import type { Snapshot } from "@/lib/types"
import { phaseOf, shareOf, shouldDownload, shouldRestart, troubleOf } from "./screen"

type Updater = Snapshot["updater"]
const updater = (over: Partial<Updater>): Updater => ({
  state: "idle",
  tag: "v9.9.9",
  error: null,
  restart_error: null,
  releases: "https://example.invalid/releases",
  self_update: true,
  got: 0,
  total: 0,
  limited_until: null,
  beside_a_game: false,
  waits: null,
  ...over,
})

describe("update screen", () => {
  it("restarts once the update is in, and not again after a failed restart until Retry", () => {
    const done = updater({ state: "downloaded" })
    expect(shouldRestart(done, false, troubleOf(done, null))).toBe(true)
    expect(shouldRestart(done, true, troubleOf(done, null))).toBe(false)
    expect(shouldRestart(done, false, troubleOf(done, "Could not move the running launcher aside"))).toBe(false)
  })

  it("shows a refused download instead of waiting at 0% for ever", () => {
    const found = updater({ state: "available" })
    expect(shouldDownload(found, false, troubleOf(found, null))).toBe(true)
    expect(shouldDownload(found, true, troubleOf(found, null))).toBe(false)
    const refused = troubleOf(found, "Wait for the current job to finish first.")
    expect(refused).toEqual({ text: "Wait for the current job to finish first." })
    expect(shouldDownload(found, false, refused)).toBe(false)
  })

  it("says so when Try again finds nothing to install", () => {
    expect(troubleOf(updater({ state: "current" }), null)).toEqual({ key: "current" })
    expect(troubleOf(updater({ state: "idle" }), null)).toEqual({ key: "current" })
    expect(troubleOf(updater({ state: "checking" }), null)).toBeNull()
    expect(troubleOf(undefined, null)).toBeNull()
  })

  it("shows the launcher's failure, or its own words when there are none", () => {
    expect(troubleOf(updater({ state: "failed", error: "offline" }), null)).toEqual({ text: "offline" })
    expect(troubleOf(updater({ state: "failed" }), null)).toEqual({ key: "unfinished" })
  })

  it("fills the bar with the download, and shimmers while its size is unknown", () => {
    expect(shareOf(updater({ state: "downloading", got: 25, total: 100 }))).toBe(0.25)
    expect(shareOf(updater({ state: "downloading", got: 5, total: 0 }))).toBeNull()
    expect(shareOf(updater({ state: "available" }))).toBeNull()
    expect(shareOf(updater({ state: "downloading", got: 120, total: 100 }))).toBe(1)
    expect(shareOf(updater({ state: "downloaded" }))).toBe(1)
  })

  it("names each step of the update in turn", () => {
    expect(phaseOf(updater({ state: "checking" }), false, null)).toBe("preparing")
    expect(phaseOf(updater({ state: "downloading", total: 0 }), false, null)).toBe("preparing")
    expect(phaseOf(updater({ state: "downloading", got: 1, total: 9 }), false, null)).toBe("downloading")
    expect(phaseOf(updater({ state: "downloaded" }), false, null)).toBe("installing")
    expect(phaseOf(updater({ state: "downloaded" }), true, null)).toBe("restarting")
    expect(phaseOf(updater({ state: "failed" }), false, { key: "unfinished" })).toBe("error")
  })
})
