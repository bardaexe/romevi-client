// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { toast } from "sonner"
import { create } from "zustand"
import { useShallow } from "zustand/react/shallow"
import { getLanguageWindow } from "@/api/settings"
import { snapshot } from "@/api/snapshot"
import { ENGLISH, hasCatalog, keepLanguages, registerCatalog, registerLanguage, setLocale, useT } from "@/i18n"
import type { BulkKind, PlayChoice, Project, Snapshot } from "./types"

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
    // A project that left the list (removed, or no longer listed) is no longer picked.
    const picked = get().picked.filter((repo) => allProjects(fresh).some((p) => p.repo === repo))
    if (picked.length !== get().picked.length) set({ picked })
  },
}))

/** The packs whose window messages are being fetched, so each is asked for once. */
const fetchingPacks = new Set<string>()

/**
 * Shows the window in the launcher's language. The installed packs' names and directions come
 * with every snapshot; a pack's window messages are fetched the first time it is shown. Until
 * they arrive, and for every message a pack leaves out, the window shows English.
 */
function followLanguage(fresh: Snapshot) {
  keepLanguages(fresh.languages.map((l) => l.tag))
  for (const l of fresh.languages) registerLanguage(l.tag, { name: l.name, rtl: l.rtl })
  const tag = fresh.locale
  if (tag !== ENGLISH && !hasCatalog(tag) && !fetchingPacks.has(tag)) {
    const info = fresh.languages.find((l) => l.tag === tag) ?? { name: tag, rtl: fresh.locale_rtl }
    fetchingPacks.add(tag)
    getLanguageWindow(tag)
      .then((window) => {
        if (window && typeof window === "object") registerCatalog(tag, { name: info.name, rtl: info.rtl }, window)
      })
      .catch(() => {
        // Removed meanwhile: the next snapshot names the language that follows.
      })
      .finally(() => fetchingPacks.delete(tag))
  }
  setLocale(tag)
}

/** Moves every job's `log_lines` out of a fresh snapshot (setting it to 0 there). */
function takeLogLengths(snap: Snapshot): LogLengths {
  const logs: LogLengths = { "": snap.job.log_lines }
  snap.job.log_lines = 0
  for (const p of allProjects(snap)) {
    if (!p.build_job) continue
    logs[p.repo] = p.build_job.log_lines
    p.build_job.log_lines = 0
  }
  return logs
}

/**
 * `next`, with every part that equals the same part of `prev` replaced by
 * `prev`'s own object; `prev` itself when nothing changed. Snapshots are plain
 * JSON, so arrays, plain objects and primitives are all there is.
 */
export function keepUnchanged<T>(prev: T, next: T): T {
  if (Object.is(prev, next)) return prev
  if (typeof prev !== "object" || typeof next !== "object" || prev === null || next === null) return next
  if (Array.isArray(prev) !== Array.isArray(next)) return next
  if (Array.isArray(prev)) {
    const a = next as unknown[]
    let same = a.length === prev.length
    const out = a.map((item, i) => {
      const kept = i < prev.length ? keepUnchanged(prev[i], item) : item
      if (kept !== prev[i]) same = false
      return kept
    })
    return (same ? prev : out) as T
  }
  const p = prev as Record<string, unknown>
  const n = next as Record<string, unknown>
  const keys = Object.keys(n)
  let same = keys.length === Object.keys(p).length
  const out: Record<string, unknown> = {}
  for (const k of keys) {
    out[k] = k in p ? keepUnchanged(p[k], n[k]) : n[k]
    if (out[k] !== p[k]) same = false
  }
  return (same ? prev : out) as T
}

let queued = false
let inFlight = false
let again = false
/**
 * Asks for a new snapshot on the next frame, once however many changes came in. One is asked
 * at a time: while the launcher is slow to answer (a drive that stopped responding), changes
 * wait for that answer and then ask once more, so requests do not pile up or land out of order.
 */
export function scheduleRefresh() {
  if (inFlight) {
    again = true
    return
  }
  if (queued) return
  queued = true
  requestAnimationFrame(() => {
    queued = false
    inFlight = true
    void useStore
      .getState()
      .refresh()
      .catch(() => {})
      .finally(() => {
        inFlight = false
        if (again) {
          again = false
          scheduleRefresh()
        }
      })
  })
}

/**
 * Waits for an action sent through src/api (`run(installProject(repo))`); a refusal shows as a
 * toast and comes back as undefined. Either way the window asks for a new snapshot.
 */
export async function run<T>(call: Promise<T>, success?: string): Promise<T | undefined> {
  try {
    const value = await call
    if (success) toast.success(success)
    scheduleRefresh()
    return value
  } catch (error) {
    toast.error(String(error))
    scheduleRefresh()
    return undefined
  }
}

/** The launcher's job as the window shows it (its log's length is in the store's `logs`). */
export type JobState = Omit<Snapshot["job"], "log_lines">

/** The current job, drawn again only when something shown about it changes. */
export function useJob(): JobState | null {
  return useStore(
    useShallow((s) => {
      if (!s.snap) return null
      const { log_lines: _, ...job } = s.snap.job
      return job
    }),
  )
}

export function allProjects(snap: Snapshot): Project[] {
  return [...snap.custom, ...snap.list.items]
}

export function useSelected(): Project | null {
  return useStore((s) => {
    if (!s.snap) return null
    const all = allProjects(s.snap)
    return all.find((p) => p.repo === s.snap!.selected) ?? null
  })
}

/** In Screenshot mode, names and links are examples and private text is hidden. */
export function useAlias() {
  const t = useT()
  // Only the projects' order, and only in Screenshot mode: a new snapshot alone draws nothing again.
  const order = useStore((s) => (s.screenshot && s.snap ? allProjects(s.snap).map((p) => p.repo).join("\n") : null))
  return (p: Project) => {
    if (order === null) return { name: p.name, repo: p.repo, owner: p.owner }
    const index = order.split("\n").indexOf(p.repo) + 1
    const n = String(index).padStart(2, "0")
    return { name: t("common.exampleProject", { n }), repo: `example/project-${n}`, owner: null }
  }
}
