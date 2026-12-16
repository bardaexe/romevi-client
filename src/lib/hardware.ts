// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { t } from "@/i18n"
import type { Check, Level } from "./compat"
import type { Project, SystemInfo } from "./types"

/**
 * Graphics features a build needs beyond a card of the right maker and enough memory: mesh
 * shaders (with shader model 6.6) and Direct3D 12 GPU upload heaps (the game's memory in the
 * card's own memory over Resizable BAR). The launcher asks Direct3D 12 on Windows
 * (src-tauri/src/platform/d3d12.rs, `SystemInfo.graphics`); where it could not, the card's name
 * and the Windows build say what they can, and that judgement is only "close", never "no".
 *
 * Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), launcher/src/core/Runner.cpp
 * (`gpuRunsMeshShaders`, `gpuUploadHeapsProblem`).
 */
export interface Needs {
  meshShaders?: boolean
  uploadHeaps?: boolean
}

/**
 * What the launcher knows builds need, by repository (lower case). From XSEmu's
 * runners/catalog.json (`recommendNeedsMeshShaders`, `recommendNeedsGpuUploadHeaps`).
 */
const KNOWN_NEEDS: Record<string, Needs> = {
  "sandbar-developer/victory-sandbar": { meshShaders: true, uploadHeaps: true },
  "vix0e0e/victory-lite": { meshShaders: true },
  "readmet3xt-lab/foxhound": { meshShaders: true },
}

/** The Windows build that first offers GPU upload heaps: Windows 11 24H2. */
export const UPLOAD_HEAPS_BUILD = 26100

/** The first Radeon series with mesh shaders: the RX 6000 cards (RDNA 2). */
const FIRST_MESH_SHADER_RADEON = 6000

/** What `p` needs of the graphics card, or null when it needs nothing known. */
export function needsOf(project: Pick<Project, "repo">): Needs | null {
  return KNOWN_NEEDS[project.repo.toLowerCase()] ?? null
}

/** Why a build can't have what it needs, most basic first. */
export type Missing = "mesh" | "driver" | "rebarCard" | "windows" | "rebar"

type Gpu = SystemInfo["gpus"][number]

/**
 * Whether a card of this maker and name runs mesh shaders, from its name alone: NVIDIA Turing
 * and later (GTX 16, RTX), AMD RDNA 2 and later (RX 6000 and up), Intel Arc. Null when the name
 * can't say (no name, another maker).
 */
export function nameRunsMeshShaders(gpu: Gpu | null): boolean | null {
  if (!gpu?.name) return null
  const name = gpu.name
  if (gpu.vendor === "NVIDIA") return /\bRTX\b/i.test(name) || /\bGTX\s*16/i.test(name)
  if (gpu.vendor === "AMD") {
    if (!/\bRX\s/i.test(name)) return false
    const model = name.split(/\s+/).find((w) => /^\d+$/.test(w))
    return model != null && Number(model) >= FIRST_MESH_SHADER_RADEON
  }
  if (gpu.vendor === "Intel") return /\bArc\b/i.test(name)
  return null
}

/** NVIDIA's RTX 20 and GTX 16 cards (Turing), which NVIDIA gives no Resizable BAR. */
const TURING = /\bRTX\s*20\d\d\b|\bGTX\s*16\d\d\b|\bTITAN RTX\b|\bQuadro RTX\b/i

/** "6.5" is older than "6.6"; unreadable models are not. */
function olderModel(model: string, than: string): boolean {
  const [modelParts, thanParts] = [model, than].map((m) => m.split(".").map(Number))
  if (modelParts.some(Number.isNaN)) return false
  return modelParts[0] < thanParts[0] || (modelParts[0] === thanParts[0] && (modelParts[1] ?? 0) < (thanParts[1] ?? 0))
}

/**
 * What stops `needs` on this PC, each with whether the PC said so (true) or the card's name
 * only suggests it (false). Empty when nothing is known to be missing.
 */
export function missing(needs: Needs, system: SystemInfo | null): { key: Missing; sure: boolean }[] {
  const graphics = system?.graphics ?? null
  const gpu = system?.gpus[0] ?? null
  const out: { key: Missing; sure: boolean }[] = []
  if (needs.meshShaders) {
    if (graphics?.mesh_shaders === false) out.push({ key: "mesh", sure: true })
    else if (graphics?.mesh_shaders == null && nameRunsMeshShaders(gpu) === false) out.push({ key: "mesh", sure: false })
    else if (graphics?.shader_model && olderModel(graphics.shader_model, "6.6")) out.push({ key: "driver", sure: true })
  }
  if (needs.uploadHeaps && graphics?.upload_heaps !== true) {
    const said = graphics?.upload_heaps === false
    if (gpu && TURING.test(gpu.name)) out.push({ key: "rebarCard", sure: said })
    else if (graphics?.windows_build != null && graphics.windows_build < UPLOAD_HEAPS_BUILD) out.push({ key: "windows", sure: true })
    else if (said) out.push({ key: "rebar", sure: true })
  }
  return out
}

/**
 * The graphics features row of the fit, for a build that needs some; null for one that
 * doesn't. Its note is the plain reason ("Needs Windows 11 24H2 and Resizable BAR").
 */
export function featuresCheck(project: Project, system: SystemInfo | null): Check | null {
  const needs = needsOf(project)
  if (!needs) return null
  const label = t("hardware.label")
  const gone = missing(needs, system)
  if (gone.length > 0) {
    // Without mesh shaders (or shader model 6.6) the world isn't drawn; without GPU upload heaps
    // the build still runs, slower (XSEmu's catalogue note for SandBar), so that is only "close".
    const level: Level = gone.some((m) => m.sure && (m.key === "mesh" || m.key === "driver")) ? "concern" : "close"
    return { label, level, value: t("hardware.value.missing"), note: t(`hardware.need.${gone[0].key}`) }
  }
  const graphics = system?.graphics
  const known = !!graphics && (!needs.meshShaders || graphics.mesh_shaders === true) && (!needs.uploadHeaps || graphics.upload_heaps === true)
  return known
    ? { label, level: "good", value: t("hardware.value.ready"), note: t("hardware.ready") }
    : { label, level: "unknown", value: null, note: t("hardware.unknown") }
}
