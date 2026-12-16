// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import type { Project, Snapshot } from "@/lib/types"

/**
 * The sidebar's one group: ROME VI's channels, in the launcher's order (Release, Beta, Alpha,
 * then Dev in Developer mode). No filters, sorting or search: the list is never longer than that.
 */
export function sidebarGroups(snap: Pick<Snapshot, "list">): { id: "builds"; rows: Project[] }[] {
  const rows = snap.list.items
  return rows.length ? [{ id: "builds", rows }] : []
}
