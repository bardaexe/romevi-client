// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The language packs the mock has installed.

import { matchLocale } from "@/i18n/locales"
import type { LanguageInfo } from "@/lib/types"
import { state } from "./state"

/** The packs the mock has installed: two of the repo's languages/, one of them right to left. */
/** Only in development (pnpm dev, design shots): a release build ships English alone. */
export const PACKS: Record<string, () => Promise<{ default: { name: string; rtl: boolean; window: unknown } }>> = import.meta.env.DEV
  ? {
      de: () => import("../../../languages/de.json"),
      fa: () => import("../../../languages/fa.json"),
    }
  : {}
export const PACK_INFO: LanguageInfo[] = [
  { tag: "de", name: "Deutsch", rtl: false, window_count: 1900, launcher_count: 504, launcher_total: 520 },
  { tag: "fa", name: "فارسی", rtl: true, window_count: 1900, launcher_count: 504, launcher_total: 520 },
]

/** The language the mocked launcher shows: the choice when it is installed, else the system's. */
export function mockLocale(): string {
  const installed = ["en", ...PACK_INFO.map((p) => p.tag)]
  if (state.language && installed.includes(state.language)) return state.language
  for (const tag of state.systemLanguages) {
    const found = matchLocale(tag, installed)
    if (found) return found
  }
  return "en"
}
