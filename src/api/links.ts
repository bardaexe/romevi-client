// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Web links and romevi:// links.

import { isOverlay } from "@/lib/shell"
import { backend, inTauri } from "./backend"
import { openLinkInBrowser } from "./system"
import type { ServerLink } from "./types/online"

/**
 * Opens a web link in the player's browser through the launcher (src-tauri/src/api/actions/system.rs `open_link`:
 * https links only, the system's own way of opening one). The opener plugin is not asked: its
 * permission has no URL scope, so it refused every link and each click went the long way round.
 * Throws when the link could not be opened, so the caller can say so (`openLink` does).
 */
export async function openUrl(url: string) {
  if (inTauri) {
    await openLinkInBrowser(url)
    return
  }
  window.open(url, "_blank", "noopener")
}

/**
 * Opens a web link and tells the player when it could not be opened (a toast), never silently. In
 * the game nothing leaves it for a browser: the link is copied, and the player told so.
 */
export function openLink(url: string) {
  if (isOverlay) {
    void copyLink(url)
    return
  }
  openUrl(url).catch((error) => {
    void import("sonner").then(({ toast }) => toast.error(String(error)))
  })
}

/** Copies a link and says so. What it needs is loaded here: only the overlay comes this way. */
async function copyLink(url: string) {
  const [{ toast }, { copyText }, { t }] = await Promise.all([import("sonner"), import("./clipboard"), import("@/i18n")])
  try {
    await copyText(url)
    toast(t("club.linkCopied"), { description: url })
  } catch (error) {
    toast.error(String(error))
  }
}

/** The server the last romevi://connect link or Discord Join named, once (links.rs take_link); null when none. */
export async function takeLink(): Promise<ServerLink | null> {
  return (await backend()).takeLink()
}

/** Calls `listener` when a link or a Discord Join arrives (links.rs EVENT); returns the way to stop. */
export async function onLink(listener: () => void): Promise<() => void> {
  return (await backend()).onLink(listener)
}
