// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { t } from "@/i18n"
import type { Graphics, MemorySaver, OutputResolution, Project, StageKind, SystemInfo } from "./types"

/**
 * The graphics presets: a whole setup each, the console profile, render scale, output and memory
 * saver together (after KLBF Lab's Console S / Console X / Low spec). Best quality fits the output to
 * the screen at 16:9; the Series S ones keep the game's own, since the launcher sends no output size
 * on Series S (#237). Labels: `modeLabel`, `modeDetail`.
 */
export const MODES = [
  { id: "fast", seriesS: true, scale: 0.5, output: "Default", memory: "Light" },
  { id: "balanced", seriesS: true, scale: 0.75, output: "Default", memory: "Normal" },
  { id: "best", seriesS: false, scale: 1, output: "Screen", memory: "Normal" },
] as const satisfies readonly { id: string; seriesS: boolean; scale: number; output: OutputResolution; memory: MemorySaver }[]

export type ModeId = (typeof MODES)[number]["id"]

/** How far a render scale may be from a preset's and still be that preset. */
const SCALE_TOLERANCE = 0.01
/** Video memory, in GB, at and under which a PC gets the Fast preset. */
const SMALL_VRAM_GB = 8
/** RAM, in GB, at and under which a PC gets the Fast preset. */
const SMALL_RAM_GB = 16
/** The lowest frame rate shown; under it the rounded rate would read 0. */
const LOWEST_SHOWN_FPS = 0.5
/** The characters of a commit hash shown in short. */
const SHORT_COMMIT_LENGTH = 7

/** A mode's name in the current language ("Best quality"). */
export const modeLabel = (id: ModeId) => t(`format.mode.${id}.label`)

/** What a mode does, in the current language ("Full resolution"). */
export const modeDetail = (id: ModeId) => t(`format.mode.${id}.detail`)

/** The preset the settings are, or null when the player changed one of its parts. */
export function graphicsMode(graphics: Graphics): ModeId | null {
  const mode = MODES.find(
    (candidate) =>
      graphics.series_s === candidate.seriesS &&
      (!candidate.seriesS || Math.abs(graphics.render_scale - candidate.scale) < SCALE_TOLERANCE) &&
      // On Series S no output size is sent, so a Series S setup saved with one is still the mode.
      (candidate.seriesS || graphics.output === candidate.output) &&
      graphics.memory === candidate.memory,
  )
  return mode?.id ?? null
}

export function withMode(graphics: Graphics, id: ModeId): Graphics {
  const mode = MODES.find((m) => m.id === id)!
  return { ...graphics, series_s: mode.seriesS, render_scale: mode.scale, output: mode.output, memory: mode.memory }
}

/**
 * The preset for a PC: Fast for 8 GB of video memory or 16 GB of RAM and under (the memory
 * saver is made for those), Balanced otherwise and when the PC is not known.
 */
export function recommendedMode(system: SystemInfo | null): ModeId {
  const vram = Math.max(0, ...(system?.gpus ?? []).map((g) => g.vram_gb ?? 0))
  const ram = system?.ram_gb ?? 0
  const small = (vram > 0 && vram <= SMALL_VRAM_GB) || (ram > 0 && ram <= SMALL_RAM_GB)
  return small ? "fast" : "balanced"
}

/** The output resolutions, in order. Labels: `outputLabel`. */
export const OUTPUTS: readonly OutputResolution[] = ["Default", "Screen", "P720", "P936", "P1080", "P1440", "P2160"]

/** An output resolution as the player reads it: "Game default", "1080p", "2160p (4K)". */
export function outputLabel(id: OutputResolution): string {
  if (id === "Default") return t("format.output.default")
  if (id === "Screen") return t("format.output.screen")
  return id === "P2160" ? "2160p (4K)" : `${id.slice(1)}p`
}

/** The memory saver's levels, in order. Labels: `memoryLabel`. */
export const MEMORY_SAVERS: readonly MemorySaver[] = ["Normal", "Light", "VeryLight"]

/** A memory saver level as the player reads it ("Light (16 GB of RAM)"). */
export const memoryLabel = (id: MemorySaver) => t(`format.memory.${id}`)

export const gpuText = (gpu: string[]) => gpu.join(" · ")

export function fps(project: Project) {
  return project.fps != null && project.fps >= LOWEST_SHOWN_FPS ? Math.round(project.fps) : null
}

export function shortCommit(commit: string | null | undefined) {
  return commit ? commit.slice(0, SHORT_COMMIT_LENGTH) : null
}

/**
 * A short stage for small places ("Building" for "Building (the first time…)"), from the
 * stage's kind; other stages are shown as the launcher wrote them (already translated).
 */
export function shortStage(kind: StageKind, stage: string) {
  switch (kind) {
    case "downloading":
    case "building":
    case "warming":
    case "installing_tools":
    case "uninstalling":
    case "moving":
    case "importing":
    case "checking":
    case "queued":
    case "playing":
    case "update_failed":
    case "failed":
      return t(`format.stage.${kind}`)
    default:
      return stage
  }
}

/**
 * A path to show in the window without the player's account name: the home folder becomes
 * "/user/..." (macOS /Users/<name>, Linux /home/<name>) or "C:\\Users\\..." on Windows.
 */
export function hideHome(path: string): string {
  return path.replace(/^\/(?:Users|home)\/[^/]+/, "/user/...").replace(/^([A-Za-z]:\\Users\\)[^\\]+/i, "$1...")
}
