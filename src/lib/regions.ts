// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { intlLocale } from "@/i18n"

/**
 * Flag pictures of every country a server can name (its region, ISO 3166-1 two-letter codes),
 * from country-flag-icons, as the portal shows them (romevi-portal web/src/lib/regions.ts). Each is
 * its own small file, fetched only when a flag is on screen. Pictures, not emoji: Windows draws
 * flag emoji as two letters.
 */
const FLAGS = import.meta.glob<string>("/node_modules/country-flag-icons/3x2/??.svg", { query: "?no-inline", import: "default", eager: true })

const flags = new Map<string, string>()
for (const [path, url] of Object.entries(FLAGS)) {
  const code = /\/([A-Z]{2})\.svg$/.exec(path)?.[1]
  if (code) flags.set(code, url)
}

const names = new Map<string, Intl.DisplayNames | null>()

/** The country's name in the window's language (Germany for DE), or null when there is none to show. */
export function countryName(code: string): string | null {
  const upperCode = code.trim().toUpperCase()
  if (!/^[A-Z]{2}$/.test(upperCode)) return null
  const locale = intlLocale()
  if (!names.has(locale)) {
    try {
      names.set(locale, new Intl.DisplayNames([locale, "en"], { type: "region", fallback: "none" }))
    } catch {
      names.set(locale, null)
    }
  }
  // i18n-ignore: a country's own name, not UI text
  return names.get(locale)?.of(upperCode) ?? (upperCode === "XK" ? "Kosovo" : upperCode)
}

/** The address of the country's flag (3:2), or null when there is no flag for it. */
export function flagUrl(code: string): string | null {
  return flags.get(code.trim().toUpperCase()) ?? null
}

/**
 * A detail's value as a link, only when it is an https address (the only links the launcher
 * opens). Anything else (http, javascript:, data:, a path) stays plain text: what a server owner
 * writes can never run here.
 */
export function webLink(value: string): string | null {
  if (!/^https:\/\//i.test(value.trim())) return null
  try {
    const url = new URL(value.trim())
    return url.protocol === "https:" ? url.href : null
  } catch {
    return null
  }
}
