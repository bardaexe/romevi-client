// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { beforeAll, describe, expect, it } from "vitest"
import { setLocale } from "@/i18n"
import { assess } from "./compat"
import { featuresCheck, missing, nameRunsMeshShaders, needsOf } from "./hardware"
import type { Project, SystemInfo } from "./types"

beforeAll(() => setLocale("en"))

type Graphics = NonNullable<SystemInfo["graphics"]>

const computer = (graphics: Partial<Graphics> | null, name = "NVIDIA GeForce RTX 4070", vendor: SystemInfo["gpus"][number]["vendor"] = "NVIDIA"): SystemInfo => ({
  gpus: [{ name, vendor, vram_gb: 12 }],
  ram_gb: 32,
  cpu: null,
  cpu_cores: null,
  graphics: graphics && { mesh_shaders: null, upload_heaps: null, shader_model: null, windows_build: null, ...graphics },
})

const project = (repo: string) =>
  ({
    name: "Test",
    repo,
    gpu: ["NVIDIA"],
    reported: { ram_gb: null, vram_gb: null, commit_gb: null },
    commit_short: null,
  }) as unknown as Project

const SANDBAR = "SandBar-developer/VIctory-SandBar"
const LITE = "vix0e0e/VIctory-LITE"

describe("needsOf", () => {
  it("knows the builds XSEmu's catalogue marks, whatever the case", () => {
    expect(needsOf({ repo: SANDBAR })).toEqual({ meshShaders: true, uploadHeaps: true })
    expect(needsOf({ repo: LITE.toUpperCase() })).toEqual({ meshShaders: true })
    expect(needsOf({ repo: "example/other" })).toBeNull()
  })
})

describe("nameRunsMeshShaders", () => {
  const card = (name: string, vendor: SystemInfo["gpus"][number]["vendor"]) => ({ name, vendor, vram_gb: null })
  it("reads the generation from the card's name", () => {
    expect(nameRunsMeshShaders(card("NVIDIA GeForce RTX 2060", "NVIDIA"))).toBe(true)
    expect(nameRunsMeshShaders(card("NVIDIA GeForce GTX 1660 SUPER", "NVIDIA"))).toBe(true)
    expect(nameRunsMeshShaders(card("NVIDIA GeForce GTX 1080 Ti", "NVIDIA"))).toBe(false)
    expect(nameRunsMeshShaders(card("AMD Radeon RX 6700 XT", "AMD"))).toBe(true)
    expect(nameRunsMeshShaders(card("AMD Radeon RX 5700 XT", "AMD"))).toBe(false)
    expect(nameRunsMeshShaders(card("Intel(R) Arc(TM) A770 Graphics", "Intel"))).toBe(true)
    expect(nameRunsMeshShaders(card("Apple M3", "Apple"))).toBeNull()
    expect(nameRunsMeshShaders(null)).toBeNull()
  })
})

describe("missing", () => {
  const all = { meshShaders: true, uploadHeaps: true }
  it("is empty when Direct3D 12 offers everything", () => {
    expect(missing(all, computer({ mesh_shaders: true, upload_heaps: true, shader_model: "6.8", windows_build: 26100 }))).toEqual([])
  })
  it("names an old Windows before Resizable BAR", () => {
    expect(missing(all, computer({ mesh_shaders: true, upload_heaps: false, windows_build: 22631 }))).toEqual([{ key: "windows", sure: true }])
    // The build alone says so when the query was not answered.
    expect(missing(all, computer({ mesh_shaders: true, windows_build: 19045 }))).toEqual([{ key: "windows", sure: true }])
  })
  it("names Resizable BAR on a new Windows", () => {
    expect(missing(all, computer({ mesh_shaders: true, upload_heaps: false, windows_build: 26100 }))).toEqual([{ key: "rebar", sure: true }])
  })
  it("names the card on NVIDIA's RTX 20 and GTX 16", () => {
    expect(missing({ uploadHeaps: true }, computer({ upload_heaps: false, windows_build: 26100 }, "NVIDIA GeForce RTX 2080"))).toEqual([{ key: "rebarCard", sure: true }])
    expect(missing({ uploadHeaps: true }, computer({}, "NVIDIA GeForce GTX 1660"))).toEqual([{ key: "rebarCard", sure: false }])
  })
  it("names the card without mesh shaders, surely when Direct3D said, else from its name", () => {
    expect(missing({ meshShaders: true }, computer({ mesh_shaders: false }))).toEqual([{ key: "mesh", sure: true }])
    expect(missing({ meshShaders: true }, computer(null, "NVIDIA GeForce GTX 1050"))).toEqual([{ key: "mesh", sure: false }])
    expect(missing({ meshShaders: true }, computer(null))).toEqual([])
  })
  it("asks for a newer driver below shader model 6.6", () => {
    expect(missing({ meshShaders: true }, computer({ mesh_shaders: true, shader_model: "6.5" }))).toEqual([{ key: "driver", sure: true }])
    expect(missing({ meshShaders: true }, computer({ mesh_shaders: true, shader_model: "6.6" }))).toEqual([])
  })
})

describe("featuresCheck", () => {
  it("is null for a build that needs nothing known", () => {
    expect(featuresCheck(project("example/other"), computer({}))).toBeNull()
  })
  it("says what is missing in plain words", () => {
    const check = featuresCheck(project(SANDBAR), computer({ mesh_shaders: true, upload_heaps: false, windows_build: 22631 }))
    expect(check).toMatchObject({ level: "close", value: "Missing", note: "Needs Windows 11 24H2 and Resizable BAR" })
  })
  it("is no when Direct3D says the card has no mesh shaders", () => {
    expect(featuresCheck(project(LITE), computer({ mesh_shaders: false }))?.level).toBe("concern")
  })
  it("is only close when the card's name suggests it", () => {
    expect(featuresCheck(project(LITE), computer(null, "NVIDIA GeForce GTX 1050"))?.level).toBe("close")
  })
  it("is unknown off Windows, and ready when Direct3D offers all", () => {
    expect(featuresCheck(project(SANDBAR), computer(null, "Apple M3", "Apple"))?.level).toBe("unknown")
    expect(featuresCheck(project(SANDBAR), computer({ mesh_shaders: true, upload_heaps: true }))).toMatchObject({ level: "good", value: "Ready" })
  })
})

describe("assess with graphics features", () => {
  it("turns the fit to no without mesh shaders and gives the reason as the warning", () => {
    const assessment = assess(project(LITE), computer({ mesh_shaders: false }))
    expect(assessment.level).toBe("concern")
    expect(assessment.headline).toBe("This PC lacks a graphics feature this build needs")
    expect(assessment.warning).toBe("Needs a newer graphics card: GeForce GTX 16 or RTX, Radeon RX 6000, Intel Arc, or later")
  })
  it("turns the fit to close without upload heaps (it runs, slower) and names what is missing", () => {
    const assessment = assess(project(SANDBAR), computer({ mesh_shaders: true, upload_heaps: false, windows_build: 22631 }))
    expect(assessment.level).toBe("close")
    expect(assessment.warning).toBe("Needs Windows 11 24H2 and Resizable BAR")
  })
  it("leaves other builds as they were", () => {
    expect(assess(project("example/other"), computer({ upload_heaps: false })).features).toBeNull()
  })
})
