// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import type { Snapshot } from "@/lib/types"

type Updater = Snapshot["updater"]

/**
 * What stops the update screen, if anything: a refusal or failure the screen heard itself
 * (`problem`), the launcher's failed download or check, or a check that found nothing to install.
 * `key` names a message the screen words itself; `text` is the launcher's own, already translated.
 */
export type Trouble = { text: string } | { key: "unfinished" | "current" } | null

export function troubleOf(updater: Updater | undefined, problem: string | null): Trouble {
  if (problem) return { text: problem }
  if (!updater) return null
  if (updater.state === "failed") return updater.error ? { text: updater.error } : { key: "unfinished" }
  // The screen only opens for an update; nothing to install now means Try again found none.
  if (updater.state === "current" || updater.state === "idle") return { key: "current" }
  return null
}

/**
 * The one line the screen shows. "preparing": the check or the start of the download, before
 * its size is known; "downloading": the bytes come in; "installing": the download is in and the
 * bar rests full; "restarting": the launcher swaps itself for the new version and starts it.
 */
export type Phase = "error" | "preparing" | "downloading" | "installing" | "restarting"

export function phaseOf(updater: Updater | undefined, restarting: boolean, trouble: Trouble): Phase {
  if (trouble) return "error"
  if (restarting) return "restarting"
  if (updater?.state === "downloaded") return "installing"
  if (updater?.state === "downloading" && updater.total > 0) return "downloading"
  return "preparing"
}

/** How much of the bar is full, 0 to 1; null while the size is unknown (the bar shimmers). */
export function shareOf(updater: Updater | undefined): number | null {
  if (updater?.state === "downloaded") return 1
  if (updater?.state === "downloading" && updater.total > 0) return Math.min(1, updater.got / updater.total)
  return null
}

/** Whether the screen asks for the download now: an update is there, not asked for, nothing wrong. */
export function shouldDownload(updater: Updater | undefined, asked: boolean, trouble: Trouble): boolean {
  return updater?.state === "available" && !asked && !trouble
}

/** Whether the screen restarts into the update: it is in, no restart under way, nothing wrong. */
export function shouldRestart(updater: Updater | undefined, restarting: boolean, trouble: Trouble): boolean {
  return updater?.state === "downloaded" && !restarting && !trouble
}
