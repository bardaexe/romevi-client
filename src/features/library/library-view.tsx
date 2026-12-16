// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect } from "react"
import { selectProject } from "@/api/library"
import { run } from "@/state/refresh"
import { useList, useProjects, useSelected } from "@/state/snapshot"
import { ProjectTabs } from "@/features/project/project-tabs"
import { ControlsSkeleton, ListError } from "./list-error"
import { ProjectControls } from "./project-controls"
import { Stage } from "./stage"

/**
 * The library: the selected project over the art, with the one action that matters, and the
 * build's details (overview, graphics, launch options, notes, activity) right under it.
 */
export function LibraryView() {
  const list = useList()
  const all = useProjects()
  const project = useSelected()
  // Nothing picked: an installed project, else the best listed one.
  useEffect(() => {
    if (project || list.status === "loading") return
    const pick = all.find((p) => p.installed) ?? list.items[0] ?? all[0]
    if (pick) void run(selectProject(pick.repo))
  }, [project, list, all])

  return (
    <Stage below={project && <ProjectTabs project={project} />}>
      <GtaTitle />
      {project ? (
        <ProjectControls key={project.repo} project={project} />
      ) : list.status === "error" ? (
        <ListError error={list.error} />
      ) : (
        <ControlsSkeleton />
      )}
    </Stage>
  )
}

function GtaTitle() {
  return (
    <div className="opacity-[calc(1-var(--squish,0)*2.2)]">
      {/* i18n-ignore: the game's name */}
      <img src="/gta6/logo.svg" alt="Grand Theft Auto VI" className="h-[76px] w-[100px] drop-shadow-[0_6px_18px_rgb(30_10_50/0.45)]" draggable={false} />
    </div>
  )
}

/** The library before the first snapshot: the art and logo at once, the controls as bones. */
export function LibrarySkeleton() {
  return (
    <Stage>
      <GtaTitle />
      <ControlsSkeleton />
    </Stage>
  )
}
