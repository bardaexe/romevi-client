// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's snapshot, in slices. A component that reads one part subscribes to that part
// only: refresh keeps every unchanged part's old object (./keep-unchanged.ts), so a new
// snapshot draws again only what shows a part that changed.

import { useShallow } from "zustand/react/shallow"
import { useT } from "@/i18n"
import type { Project, Snapshot } from "@/lib/types"
import { allProjects, useStore } from "./store"

const NO_PROJECTS: Project[] = []

/** The saved settings. Only under a screen that shows once the first snapshot is in. */
export function useSettings(): Snapshot["settings"] {
  return useStore((s) => s.snap!.settings)
}

/** The project list from the project sources: its state, error and items. */
export function useList(): Snapshot["list"] {
  return useStore((s) => s.snap!.list)
}

/** Where the game's files are, and whether they are all there. */
export function useFiles(): Snapshot["files"] {
  return useStore((s) => s.snap!.files)
}

/** The launcher's own update. */
export function useUpdater(): Snapshot["updater"] {
  return useStore((s) => s.snap!.updater)
}

/** Developer mode's settings and tools. */
export function useDeveloper(): Snapshot["settings"]["developer"] {
  return useStore((s) => s.snap!.settings.developer)
}

/** Every project, the player's own first, then the listed ones (empty before the first snapshot). */
export function useProjects(): Project[] {
  return useStore(useShallow((s) => (s.snap ? allProjects(s.snap) : NO_PROJECTS)))
}

/** One project by its repo, or undefined when it is not in the snapshot. */
export function useProject(repo: string | null | undefined): Project | undefined {
  return useStore((s) => (s.snap && repo ? allProjects(s.snap).find((p) => p.repo === repo) : undefined))
}

/**
 * A few parts of the snapshot at once, compared one by one: `useSnap((s) => ({ job: s.job,
 * files: s.files }))`. Null before the first snapshot.
 */
export function useSnap<T>(pick: (snap: Snapshot) => T): T | null {
  return useStore(useShallow((s) => (s.snap ? pick(s.snap) : null)))
}

/** The launcher's job as the window shows it (its log's length is in the store's `logs`). */
export type JobState = Omit<Snapshot["job"], "log_lines">

/** The current job, drawn again only when something shown about it changes. */
export function useJob(): JobState | null {
  return useStore(
    useShallow((state) => {
      if (!state.snap) return null
      const { log_lines: _, ...job } = state.snap.job
      return job
    }),
  )
}

export function useSelected(): Project | null {
  return useStore((state) => {
    if (!state.snap) return null
    const all = allProjects(state.snap)
    return all.find((p) => p.repo === state.snap!.selected) ?? null
  })
}

/** In Screenshot mode, names and links are examples and private text is hidden. */
export function useAlias() {
  const t = useT()
  // Only the projects' order, and only in Screenshot mode: a new snapshot alone draws nothing again.
  const order = useStore((s) => (s.screenshot && s.snap ? allProjects(s.snap).map((p) => p.repo).join("\n") : null))
  return (project: Project) => {
    if (order === null) return { name: project.name, repo: project.repo, owner: project.owner }
    const index = order.split("\n").indexOf(project.repo) + 1
    const paddedIndex = String(index).padStart(2, "0")
    return { name: t("common.exampleProject", { n: paddedIndex }), repo: `example/project-${paddedIndex}`, owner: null }
  }
}
