// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The system's own file and folder pickers (Tauri's dialog plugin). In a browser they pick nothing.

import { inTauri } from "./backend"

/** A file or folder picker (the system's own dialog); null when cancelled. */
export async function pickFolder(title: string): Promise<string | null> {
  if (!inTauri) return null
  const { open } = await import("@tauri-apps/plugin-dialog")
  const picked = await open({ directory: true, title })
  return typeof picked === "string" ? picked : null
}

export async function pickFile(title: string, filters: { name: string; extensions: string[] }[]): Promise<string | null> {
  if (!inTauri) return null
  const { open } = await import("@tauri-apps/plugin-dialog")
  const picked = await open({ title, filters, multiple: false })
  return typeof picked === "string" ? picked : null
}

export async function saveFile(title: string, defaultPath: string, filters: { name: string; extensions: string[] }[]) {
  if (!inTauri) return null
  const { save } = await import("@tauri-apps/plugin-dialog")
  return save({ title, defaultPath, filters })
}
