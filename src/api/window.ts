// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's own window: the system it runs on, its glass, its frame, and local pictures.

import { inTauri, invoke } from "./backend"

/**
 * The system this runs on, from the browser or webview's own description. The
 * snapshot's `brand.platform` is the launcher's answer; this covers the first
 * paint and the browser mock.
 */
export function platformName(): "windows" | "macos" | "other" {
  const userAgent = typeof navigator === "undefined" ? "" : navigator.userAgent
  if (/Macintosh|Mac OS X/i.test(userAgent)) return "macos"
  if (/Windows/i.test(userAgent)) return "windows"
  return "other"
}

/**
 * The window's own glass and appearance, as the theme asks (main.rs window_look): light or dark,
 * glass on or off, and the tint Acrylic takes on Windows 10. Nothing in a browser.
 */
export async function setWindowLook(dark: boolean, glass: boolean, tint: [number, number, number]) {
  if (!inTauri) return
  await invoke("window_look", { dark, glass, tint }).catch(() => undefined)
}

/** The launcher's window (Tauri's own), for its frame's buttons. Only inside the window. */
export async function appWindow() {
  const { getCurrentWindow } = await import("@tauri-apps/api/window")
  return getCurrentWindow()
}

/** A local picture as the window can load it. */
export async function fileSrc(path: string) {
  if (!inTauri) return path
  const { convertFileSrc } = await import("@tauri-apps/api/core")
  return convertFileSrc(path)
}
