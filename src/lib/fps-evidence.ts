// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import type { Project } from "./types"

const notes = [
  "library.badges.evidenceNone",
  "library.badges.evidenceCatalog",
  "library.badges.evidenceLocal",
  "library.badges.evidenceRepeat",
] as const

type Score = 0 | 1 | 2 | 3

/** The score of a frame rate measured on this build. */
const SCORE_MEASURED = 2
/** The score of a frame rate measured again, with the same card, driver and settings. */
const SCORE_REPEATED = 3

/** Grades the provenance of FPS data. A catalog number alone earns one point. */
export function fpsEvidence(project: Pick<Project, "fps" | "sessions" | "build_identity">) {
  const measured = project.sessions.filter((session) =>
    project.build_identity && session.b === project.build_identity && session.fps &&
    session.fps.n > 0 && session.fps.med > 0
  )
  const last = measured.at(-1)
  let score: Score = project.fps != null && Number.isFinite(project.fps) && project.fps > 0 ? 1 : 0
  if (last) {
    score = SCORE_MEASURED
    const { rt: rayTracing, up: upscaler, fg: frameGeneration, scale, ss: seriesS } = last.cfg
    const knownSettings = rayTracing != null && upscaler != null && frameGeneration === false && scale != null && seriesS != null
    if (last.gpu && last.drv && knownSettings && measured.slice(0, -1).some((session) =>
      session.at !== last.at && session.b === last.b && session.gpu === last.gpu &&
      session.drv === last.drv && JSON.stringify(session.cfg) === JSON.stringify(last.cfg)
    )) score = SCORE_REPEATED
  }
  return { score, note: notes[score] }
}
