// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { getLanguageWindow } from "@/api/settings"
import { ENGLISH, hasCatalog, keepLanguages, registerCatalog, registerLanguage, setLocale } from "@/i18n"
import type { Snapshot } from "@/lib/types"

/** The packs whose window messages are being fetched, so each is asked for once. */
const fetchingPacks = new Set<string>()

/**
 * Shows the window in the launcher's language. The installed packs' names and directions come
 * with every snapshot; a pack's window messages are fetched the first time it is shown. Until
 * they arrive, and for every message a pack leaves out, the window shows English.
 */
export function followLanguage(fresh: Snapshot) {
  keepLanguages(fresh.languages.map((l) => l.tag))
  for (const language of fresh.languages) registerLanguage(language.tag, { name: language.name, rtl: language.rtl })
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
