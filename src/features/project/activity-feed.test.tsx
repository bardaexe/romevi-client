// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { afterEach, beforeAll, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { setLocale } from "@/i18n"
import { TooltipProvider } from "@/components/ui/tooltip"
import type { ActivityInfo, Project } from "@/lib/types"
import { ActivityGroup, buildSystem, otherSystem, relativeTime, shortGpu } from "./activity-feed"

const state = vi.hoisted(() => ({ screenshot: false, snap: { brand: { platform: "windows" } } }))
vi.mock("@/state/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state) }))
beforeAll(() => setLocale("en"))
afterEach(() => {
  state.screenshot = false
  state.snap.brand.platform = "windows"
})

const info: ActivityInfo = {
  id: "b1",
  author: "someone",
  rank: 1,
  score: 84,
  score_delta: 3,
  confidence: "high",
  coverage: 0.9,
  status: "Playable",
  os: "windows",
  bench_gpu: "NVIDIA RTX 5050 Laptop 8 GB",
  reference_rig: true,
  events_7d: 4,
  last_event_at: null,
  updated_at: null,
}
const project = (activity: ActivityInfo | null) => ({ repo: "o/r", listing: { url: "https://activity.wtf/builds/b1", activity } }) as unknown as Project
const render = (project: Project) => renderToStaticMarkup(<TooltipProvider><ActivityGroup project={project} /></TooltipProvider>)

it("reads actiVIty's system names and compares them with the player's", () => {
  expect(buildSystem("Windows")).toBe("windows")
  expect(buildSystem("darwin")).toBe("macos")
  expect(buildSystem("linux")).toBe("linux")
  expect(buildSystem("any")).toBeNull()
  expect(otherSystem({ ...info, os: "linux" }, "windows")).toBe("linux")
  expect(otherSystem({ ...info, os: "windows" }, "windows")).toBeNull()
  expect(otherSystem({ ...info, os: null }, "windows")).toBeNull()
  expect(otherSystem({ ...info, os: "linux" }, null)).toBeNull()
})

it("says how long ago, in words", () => {
  const now = Date.parse("2026-12-09T12:00:00Z")
  expect(relativeTime("2026-12-09T11:59:50Z", now)).toBe("now")
  expect(relativeTime("2026-12-09T10:00:00Z", now)).toBe("2 hours ago")
  expect(relativeTime("2026-12-08T12:00:00Z", now)).toBe("yesterday")
  expect(relativeTime("not a time", now)).toBeNull()
  expect(relativeTime(null, now)).toBeNull()
  // An estimated time reads "about 1 day ago", not "about yesterday".
  expect(relativeTime("2026-12-08T12:00:00Z", now, "always")).toBe("1 day ago")
})

it("shortens a card's name for the stats row", () => {
  expect(shortGpu("NVIDIA RTX 5050 Laptop 8 GB")).toBe("RTX 5050 Laptop")
  expect(shortGpu("AMD Radeon RX 7800 XT 16 GB")).toBe("RX 7800 XT")
  expect(shortGpu("AMD Radeon 780M")).toBe("Radeon 780M")
  expect(shortGpu("NVIDIA")).toBe("NVIDIA")
})

it("shows the score with its detail, the reference PC, and links to actiVIty", () => {
  const html = render(project(info))
  expect(html).toContain("84")
  expect(html).toContain("/100")
  expect(html).toContain("Up 3 points")
  expect(html).toContain("Playable · High confidence · 90% measured")
  expect(html).toContain("actiVIty&#x27;s reference PC (NVIDIA RTX 5050 Laptop 8 GB)")
  expect(html).toContain('aria-label="Open on actiVIty"')
})

it("never shows a missing score as zero", () => {
  const html = render(project({ ...info, score: null, score_delta: null }))
  expect(html).toContain("Not scored yet")
  expect(html).not.toContain("/100")
})

it("says plainly when the build is made for another system", () => {
  const html = render(project({ ...info, os: "linux" }))
  expect(html).toContain("Linux. You&#x27;re on Windows, so it may not run here.")
  // Made for the player's own system: nothing to say.
  expect(render(project(info))).not.toContain("Made for")
})

it("shows nothing without actiVIty, and no link in screenshot mode", () => {
  expect(render(project(null))).toBe("")
  state.screenshot = true
  expect(render(project(info))).not.toContain("Open on actiVIty")
})
