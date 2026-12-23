// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { t } from "@/i18n"
import { inGame } from "@/lib/shell"
import { inTauri } from "./backend"
import { invokeFromOverlay } from "./social-link"

/**
 * Copies text: the clipboard plugin, then the browser's clipboard, then a hidden text field.
 * Throws only when every route fails, so the caller can say so.
 */
export async function copyText(text: string) {
  // The overlay's engine has no clipboard: the launcher copies.
  if (inGame) return void (await invokeFromOverlay("clipboard", { text }))
  if (inTauri) {
    try {
      const { writeText } = await import("@tauri-apps/plugin-clipboard-manager")
      await writeText(text)
      return
    } catch {
      // Try the next route.
    }
  }
  try {
    await navigator.clipboard.writeText(text)
    return
  } catch {
    // Try the next route.
  }
  const field = document.createElement("textarea")
  field.value = text
  field.setAttribute("readonly", "")
  field.style.position = "fixed"
  field.style.opacity = "0"
  document.body.appendChild(field)
  field.select()
  const copied = document.execCommand("copy")
  field.remove()
  if (!copied) throw new Error(t("common.errors.copyFailed"))
}
