// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import type { BulkKind, Project } from "@/lib/types"

/** Whether a project can be picked for a bulk action: any but a build already on the PC or a taken-down one not installed. */
export const pickable = (project: Project) => project.kind !== "local" && !(project.listing.nuked && !project.installed)

/** What of `projects` each bulk action applies to. */
export function bulkTargets(kind: BulkKind, projects: Project[]) {
  const ours = projects.filter(pickable)
  if (kind === "install") return ours.filter((p) => !p.installed && p.kind === "git" && !p.listing.nuked)
  if (kind === "update") return ours.filter((p) => p.installed && p.update && !p.listing.nuked)
  if (kind === "warm") return ours.filter((p) => p.installed && !p.standalone)
  return ours.filter((p) => p.installed)
}
