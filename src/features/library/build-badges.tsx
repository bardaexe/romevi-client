// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { formatNumber, useT } from "@/i18n"
import { assess, gpuFocus, hardwareFitScore, withSpec } from "@/lib/compat"
import { fpsEvidence } from "@/lib/fps-evidence"
import { gpuText } from "@/lib/format"
import type { Project } from "@/lib/types"
import { useStore } from "@/state/store"

/**
 * How well the build fits this PC, as one of the hero's figures: the score out of 100 and its
 * verdict (Match, Check limits, GPU mismatch), with what it rests on in the tooltip. Null when
 * nothing is known about the PC or the build.
 */
export function usePcFit(project: Project): { value: string; label: string; tip: string[] } | null {
  const t = useT()
  const system = useStore((s) => s.snap?.system ?? null)
  const settings = useStore((s) => s.snap?.settings)
  const fit = assess(project, withSpec(system, settings))
  const score = hardwareFitScore(fit)
  if (score == null) return null
  const match = fit.gpu.level === "concern" ? "mismatch" : fit.level === "close" || fit.level === "concern" ? "limits" : fit.gpu.level === "good" ? "match" : null
  const focus = gpuFocus(project)
  return {
    value: formatNumber(score),
    label: match ? `${t("library.badges.fit")} · ${t(`library.badges.${match}`)}` : t("library.badges.fit"),
    tip: [
      fit.warning ?? (match ? fit.headline : fit.gpu.note),
      focus.length ? `${t("library.badges.focus")}: ${gpuText(focus)}` : null,
      t("library.badges.scoreGuide"),
    ].filter((l): l is string => !!l),
  }
}

/** How far the fps figure can be trusted (1-3) and why, for the fps figure's tooltip. */
export function useFpsConfidence(project: Project): string {
  const t = useT()
  const evidence = fpsEvidence(project)
  return `${t("library.badges.confidence")} ${evidence.score}/3: ${t(evidence.note)}`
}
