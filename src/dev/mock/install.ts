// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Installing, updating and the queue in the mock (bulk.rs).

import type { Action, Snapshot } from "@/lib/types"
import { mockVersions } from "./library"
import { CHANGED, changed, mockProgress, SKIP, state } from "./state"

/** How long the mock waits before the next queued build starts, in milliseconds. */
const QUEUE_NEXT_MS = 1500

/** The queue (bulk.rs): one project every second and a half; the second one fails, to show the summary. */
function queueNext() {
  const bulk = state.bulk
  if (!bulk) return
  if (bulk.current) {
    if (bulk.done + bulk.failed.length === 1) bulk.failed = [...bulk.failed, { repo: bulk.current, reason: null }]
    else {
      bulk.done += 1
      if (bulk.kind === "install" || bulk.kind === "update") state.installed.add(bulk.current)
      if (bulk.kind === "uninstall") state.installed.delete(bulk.current)
    }
  }
  const [repo = null, ...rest] = bulk.waiting
  state.bulk = { ...bulk, current: repo, waiting: rest, running: repo !== null }
  changed()
  if (repo) setTimeout(queueNext, QUEUE_NEXT_MS)
}

/** The install actions, as the launcher answers them; SKIP for another area's action. */
export async function actInstall(action: Action): Promise<unknown> {
  switch (action.type) {
    case "install":
      // Pressed while another project builds: it waits in the queue (bulk.rs).
      if (state.job || state.bulk?.running) {
        const bulk = state.bulk?.running ? state.bulk : { kind: state.installed.has(action.repo) ? "update" : "install", running: true, total: 0, done: 0, waiting: [], current: null, failed: [] } satisfies NonNullable<Snapshot["bulk"]>
        if (bulk.current !== action.repo && !bulk.waiting.includes(action.repo)) state.bulk = { ...bulk, total: bulk.total + 1, waiting: [...bulk.waiting, action.repo] }
        break
      }
      state.log = ["== Downloading the project", "Cloning into 'repo'..."]
      mockProgress(action.repo, [
        { stage: "Downloading the project", phase: "receiving", total: 1000, ticks: 14 },
        { stage: "Downloading the project", phase: "resolving", total: 640, ticks: 5 },
        { stage: "Building (the first time takes several minutes)", phase: "compiling", total: 340, ticks: 40, line: (n) => `   Compiling crate-${n} v0.1.0` },
      ], () => {
        state.job = null
        state.installed.add(action.repo)
        state.log.push("Finished release profile")
        changed()
        // The queue goes on once the build ends.
        if (state.bulk?.running && !state.bulk.current) queueNext()
      })
      break
    case "start_bulk": {
      const repos = [...new Set(action.repos)]
      if (state.bulk?.running) {
        // Installs and updates join the running queue.
        const bulk = state.bulk
        const more = repos.filter((r) => r !== bulk.current && !bulk.waiting.includes(r))
        state.bulk = { ...bulk, total: bulk.total + more.length, waiting: [...bulk.waiting, ...more] }
        break
      }
      state.bulk = { kind: action.kind, running: true, total: repos.length, done: 0, waiting: repos, current: null, failed: [] }
      if (!state.job) queueNext()
      break
    }
    case "stop_bulk":
      if (state.bulk?.running) state.bulk = { ...state.bulk, waiting: [] }
      else state.bulk = null
      break
    case "move_queued": {
      const bulk = state.bulk
      const at = bulk?.waiting.indexOf(action.repo) ?? -1
      if (!bulk || at < 0) throw new Error("It is not waiting in the queue.")
      const to = action.up ? at - 1 : at + 1
      if (to >= 0 && to < bulk.waiting.length) {
        const waiting = [...bulk.waiting]
        ;[waiting[at], waiting[to]] = [waiting[to]!, waiting[at]!]
        state.bulk = { ...bulk, waiting }
      }
      break
    }
    case "unqueue": {
      const bulk = state.bulk
      if (!bulk?.waiting.includes(action.repo)) throw new Error("It is not waiting in the queue.")
      state.bulk = { ...bulk, total: bulk.total - 1, waiting: bulk.waiting.filter((r) => r !== action.repo) }
      break
    }
    case "set_project_branch":
      if (action.value && /^[A-Za-z0-9._/-]+$/.test(action.value) && !action.value.startsWith("-") && !action.value.includes("..")) state.branches.set(action.repo, action.value.trim())
      else if (!action.value) state.branches.delete(action.repo)
      else throw new Error("That is not a branch name.")
      break
    case "uninstall":
      state.installed.delete(action.repo)
      break
    case "rollback":
      break
    case "install_version": {
      const version = mockVersions(action.repo).versions.find((v) => v.id === action.version)
      const now = state.picked.get(action.repo)?.built ?? "a1b2c3d4e5f6"
      if (version?.commit) state.picked.set(action.repo, { built: version.commit, previous: now })
      break
    }
    case "clear_previous":
      break
    default:
      return SKIP
  }
  return CHANGED
}
