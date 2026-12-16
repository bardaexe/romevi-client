// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The window's one store: the launcher's snapshot, and what the window itself shows (the page,
// the tab, the dialog, the picks, the search). Slices of the snapshot: ./snapshot.ts; asking
// for a new one: ./refresh.ts.

import { create } from "zustand"
import { snapshot } from "@/api/snapshot"
import type { BulkKind, PlayChoice, Project, Snapshot } from "@/lib/types"
import { keepUnchanged } from "./keep-unchanged"
import { followLanguage } from "./language"

export type View = "library" | "servers" | "mods" | "system" | "settings"
export type ProjectTab = "overview" | "graphics" | "launch" | "notes" | "activity" | "changes"

export type Dialog =
  | { kind: "import"; folder?: string; /** Only builds already on this PC: no link or ZIP tabs. */ local?: boolean }
  | { kind: "uninstall"; repo: string }
  | { kind: "update"; repo: string }
  | { kind: "bulk"; action: BulkKind; repos: string[] }
  | { kind: "setup"; repo: string }
  | { kind: "trust"; repo: string }
  | { kind: "saves"; repo: string }
  | { kind: "presets"; repo: string; choice: PlayChoice }
  | { kind: "vicemods_signin"; repo: string }
  | { kind: "notice" }
  | { kind: "licenses" }
  | null

/** Whether the library panel is folded to its icons; remembered on this PC. */
const COLLAPSED = "romevi.sidebar-collapsed"
/** How many lines each job's log has: "" for the launcher's job, else a project's repo for its build. */
export type LogLengths = Record<string, number>

interface State {
  /** The launcher's snapshot, with every `log_lines` set to 0: the lengths are in `logs`. */
  snap: Snapshot | null
  logs: LogLengths
  view: View
  collapsed: boolean
  search: string
  tab: ProjectTab
  screenshot: boolean
  dialog: Dialog
  /** The ROME VI build the System page shows (null: the first installed one). */
  systemBuild: string | null
  /** The System page, for 
epo where given. */
  openSystem(repo?: string): void
  /** The projects picked in the list for a bulk action (Ctrl or Cmd + click), by repo. */
  picked: string[]
  togglePick(repo: string): void
  clearPicks(): void
  setView(view: View): void
  setCollapsed(collapsed: boolean): void
  setSearch(search: string): void
  setTab(tab: ProjectTab): void
  setScreenshot(on: boolean): void
  open(dialog: Dialog): void
  refresh(): Promise<void>
}

export const useStore = create<State>((set, get) => ({
  snap: null,
  logs: {},
  view: "library",
  collapsed: localStorage.getItem(COLLAPSED) === "1",
  search: "",
  tab: "overview",
  screenshot: false,
  dialog: null,
  systemBuild: null,
  openSystem: (repo) => set((s) => ({ view: "system", systemBuild: repo ?? s.systemBuild })),
  picked: [],
  togglePick: (repo) => set(({ picked }) => ({ picked: picked.includes(repo) ? picked.filter((r) => r !== repo) : [...picked, repo] })),
  clearPicks: () => set({ picked: [] }),
  setView: (view) => set({ view }),
  setCollapsed: (collapsed) => {
    localStorage.setItem(COLLAPSED, collapsed ? "1" : "0")
    set({ collapsed })
  },
  setSearch: (search) => set({ search }),
  setTab: (tab) => set({ tab }),
  setScreenshot: (screenshot) => set({ screenshot }),
  open: (dialog) => set({ dialog }),
  refresh: async () => {
    const fresh = await snapshot()
    // The launcher's messages in the snapshot are in its language: the window follows it.
    followLanguage(fresh)
    // The logs' lengths grow with every line a build prints; kept apart, only the log on screen
    // follows them. Then parts that did not change keep their old objects, so what shows them does
    // not draw again; a snapshot with no other change (most of them, while a build prints) changes nothing.
    const logs = keepUnchanged(get().logs, takeLogLengths(fresh))
    const snap = keepUnchanged(get().snap, fresh)
    if (snap !== get().snap || logs !== get().logs) set({ snap, logs })
    // A project that left the list (removed, or no longer listed) is no longer picked. The list's
    // repos are gathered once, and only when something is picked (most snapshots, nothing is).
    const picks = get().picked
    if (picks.length > 0) {
      const listed = new Set(allProjects(fresh).map((project) => project.repo))
      const picked = picks.filter((repo) => listed.has(repo))
      if (picked.length !== picks.length) set({ picked })
    }
  },
}))

/** Moves every job's `log_lines` out of a fresh snapshot (setting it to 0 there). */
function takeLogLengths(snap: Snapshot): LogLengths {
  const logs: LogLengths = { "": snap.job.log_lines }
  snap.job.log_lines = 0
  for (const project of allProjects(snap)) {
    if (!project.build_job) continue
    logs[project.repo] = project.build_job.log_lines
    project.build_job.log_lines = 0
  }
  return logs
}

export function allProjects(snap: Snapshot): Project[] {
  return [...snap.custom, ...snap.list.items]
}
