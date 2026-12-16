// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { beforeAll, describe, expect, it } from "vitest"
import { setLocale } from "@/i18n"
import { fps, graphicsMode, gpuText, MODES, memoryLabel, outputLabel, recommendedMode, shortCommit, shortStage, withMode } from "./format"
import type { Graphics, Project, SystemInfo } from "./types"

beforeAll(() => setLocale("en"))

const graphics = (over: Partial<Graphics> = {}): Graphics =>
  ({ series_s: true, render_scale: 0.5, output: "Default", memory: "Light", ...over }) as Graphics

describe("graphics modes", () => {
  it("reads each mode back from the settings it writes", () => {
    for (const mode of MODES) {
      expect(graphicsMode(withMode(graphics(), mode.id))).toBe(mode.id)
    }
  })

  it("writes the whole setup for a mode: profile, scale, output and memory saver", () => {
    const old = graphics({ output: "P1080", memory: "Normal" })
    expect(withMode(old, "fast")).toMatchObject({ series_s: true, render_scale: 0.5, output: "Default", memory: "Light" })
    expect(withMode(old, "balanced")).toMatchObject({ series_s: true, render_scale: 0.75, output: "Default", memory: "Normal" })
    expect(withMode(old, "best")).toMatchObject({ series_s: false, render_scale: 1, output: "Screen", memory: "Normal" })
  })

  it("is null once the memory saver differs, or the output on Series X", () => {
    expect(graphicsMode(graphics())).toBe("fast")
    // Series S sends no output size (#237), so a saved one does not change the mode.
    expect(graphicsMode(graphics({ output: "Screen" }))).toBe("fast")
    expect(graphicsMode(graphics({ series_s: false, render_scale: 1, memory: "Normal", output: "P1080" }))).toBeNull()
    expect(graphicsMode(graphics({ memory: "VeryLight" }))).toBeNull()
  })

  it("is null for a scale that matches no mode", () => {
    expect(graphicsMode(graphics({ series_s: true, render_scale: 0.6 }))).toBeNull()
  })

  it("matches Best quality whatever the scale, since it has no Series S profile", () => {
    expect(graphicsMode(graphics({ series_s: false, render_scale: 0.3, memory: "Normal", output: "Screen" }))).toBe("best")
  })
})

describe("recommendedMode", () => {
  const computer = (vram: number | null, ram: number | null): SystemInfo => ({
    gpus: [{ name: "", vendor: "AMD", vram_gb: vram }],
    ram_gb: ram,
    cpu: null,
    cpu_cores: null,
  })

  it("suggests Fast for 8 GB of video memory or 16 GB of RAM", () => {
    expect(recommendedMode(computer(8, 32))).toBe("fast")
    expect(recommendedMode(computer(16, 16))).toBe("fast")
  })

  it("suggests Balanced for bigger PCs and when the PC is not known", () => {
    expect(recommendedMode(computer(12, 32))).toBe("balanced")
    expect(recommendedMode(computer(null, null))).toBe("balanced")
    expect(recommendedMode(null)).toBe("balanced")
  })
})

describe("memoryLabel", () => {
  it("names each level", () => {
    expect(memoryLabel("Light")).toBe("Light (16 GB of RAM)")
  })
})

describe("outputLabel", () => {
  it("names the game default", () => {
    expect(outputLabel("Default")).toBe("Game default")
  })

  it("names the output that fits the screen", () => {
    expect(outputLabel("Screen")).toBe("Fit screen (16:9)")
  })

  it("shows a resolution in pixels, with 4K named", () => {
    expect(outputLabel("P1080")).toBe("1080p")
    expect(outputLabel("P2160")).toBe("2160p (4K)")
  })
})

describe("fps", () => {
  const project = (value: number | null) => ({ fps: value }) as Project

  it("rounds a known frame rate", () => {
    expect(fps(project(59.6))).toBe(60)
  })

  it("is null when the rate is unknown or below half a frame", () => {
    expect(fps(project(null))).toBeNull()
    expect(fps(project(0.4))).toBeNull()
  })
})

describe("shortCommit", () => {
  it("keeps seven characters of a commit", () => {
    expect(shortCommit("0123456789abcdef")).toBe("0123456")
  })

  it("is null without a commit", () => {
    expect(shortCommit(null)).toBeNull()
    expect(shortCommit(undefined)).toBeNull()
    expect(shortCommit("")).toBeNull()
  })
})

describe("shortStage", () => {
  it("shortens a known stage to its short wording", () => {
    expect(shortStage("building", "Building (the first time, this can take a while)")).toBe("Building")
    expect(shortStage("checking", "Checking known problems")).toBe("Checking")
  })

  it("shows any other stage as the launcher wrote it", () => {
    expect(shortStage("other", "Some stage the launcher wrote")).toBe("Some stage the launcher wrote")
  })
})

describe("gpuText", () => {
  it("joins the cards with a middle dot", () => {
    expect(gpuText(["NVIDIA", "AMD"])).toBe("NVIDIA · AMD")
    expect(gpuText([])).toBe("")
  })
})
