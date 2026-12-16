// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { beforeAll, describe, expect, it } from "vitest"
import { setLocale } from "@/i18n"
import { progressLabel, progressShare } from "./job-progress"
import type { JobProgress } from "@/lib/types"

beforeAll(() => setLocale("en"))

const at = (over: Partial<JobProgress>): JobProgress => ({ phase: "compiling", done: 0, total: null, failed: 0, ...over })

describe("job progress", () => {
  it("says nothing when the job's tools said nothing", () => {
    expect(progressLabel(null)).toBeNull()
    expect(progressShare(undefined)).toBeNull()
  })

  it("counts a build against its total", () => {
    const progress = at({ done: 120, total: 340 })
    expect(progressLabel(progress)).toBe("Building · 120 of 340")
    expect(progressShare(progress)).toBeCloseTo(120 / 340)
  })

  it("shows git's object counts as a share, rounded down", () => {
    expect(progressLabel(at({ phase: "receiving", done: 429, total: 1000 }))).toBe("Downloading · 42%")
  })

  it("keeps the bar unsure without a total: the count alone, or the phase", () => {
    const progress = at({ phase: "translating", done: 4000 })
    expect(progressShare(progress)).toBeNull()
    expect(progressLabel(progress)).toBe("Preparing shaders · 4,000")
    expect(progressLabel(at({ phase: "receiving" }))).toBe("Downloading")
  })

  it("never fills past the end", () => {
    expect(progressShare(at({ done: 12, total: 10 }))).toBe(1)
  })
})
