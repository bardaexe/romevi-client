// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's state as the window reads it: the snapshot, a job's log, and the event that says
// either changed (main.rs snapshot, log; notify.rs).

import { backend } from "./backend"
import type { LogView, Snapshot } from "./types/snapshot"

export async function snapshot(): Promise<Snapshot> {
  return (await backend()).snapshot()
}

/** A job's log from line `from` on: the launcher's own job, or `repo`'s build. */
export async function jobLog(from: number, repo?: string): Promise<LogView> {
  return (await backend()).log(from, repo)
}

/** Calls `listener` when the launcher's state changed (launcher://changed); returns the way to stop. */
export async function onLauncherChange(listener: () => void): Promise<() => void> {
  return (await backend()).onChange(listener)
}
