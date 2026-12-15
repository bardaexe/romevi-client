// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, it } from "vitest"
import { fpsEvidence } from "./fps-evidence"
import type { SessionRecord } from "./types"

const run = (over: Partial<SessionRecord> = {}) => ({
  at: 10, b: "git:example", gpu: "RTX 3090", drv: "621.47",
  cfg: { rt: true, up: "dlss", fg: false, preset: "native", scale: 1, ss: false, msav: null },
  fps: { n: 60, med: 25 },
  ...over,
}) as SessionRecord

it("keeps catalog FPS at one point even when the claimed number is high", () => {
  expect(fpsEvidence({ fps: 38, sessions: [] }).score).toBe(1)
  expect(fpsEvidence({ fps: null, sessions: [run({ fps: null })] }).score).toBe(0)
})

it("gives two points to a local FPS sample", () => {
  expect(fpsEvidence({ fps: 38, sessions: [run()], build_identity: "git:example" }).score).toBe(2)
  expect(fpsEvidence({ fps: 38, sessions: [run()], build_identity: "git:new" }).score).toBe(1)
})

it("requires matching build, driver and settings to count as repeated evidence", () => {
  const first = run()
  const project = { fps: null, build_identity: "git:example" }
  expect(fpsEvidence({ ...project, sessions: [first, run({ at: 20 })] }).score).toBe(3)
  for (const change of [
    { b: "git:different" },
    { drv: "other" },
    { cfg: { ...first.cfg, scale: 0.66 } },
    { cfg: { ...first.cfg, fg: true } },
  ]) expect(fpsEvidence({ ...project, sessions: [first, run({ at: 20, ...change })] }).score).toBe(2)
  expect(fpsEvidence({ ...project, sessions: [first, run()] }).score).toBe(2)
})
