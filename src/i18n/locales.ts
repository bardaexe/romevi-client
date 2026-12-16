// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The languages the window can be shown in: English, built in, and the language packs the
// player installed (src-tauri/src/language_pack.rs). The launcher lists the packs in the
// snapshot (`languages`); `registerLanguage` records each one's name and direction here.
// System languages are matched the way src-tauri/src/i18n.rs `matching` does.

/** A BCP 47 tag: "en", or an installed pack's ("de", "pt-BR", "sr-Latn"). */
export type Locale = string

/** The built-in language, and the one every missing message falls back to. */
export const ENGLISH: Locale = "en"

interface LanguageInfo {
  name: string
  rtl: boolean
}

const known = new Map<string, LanguageInfo & { tag: Locale }>([[ENGLISH, { tag: ENGLISH, name: "English", rtl: false }]])

/** Records an installed language's name and direction (from the snapshot's `languages`). */
export function registerLanguage(tag: Locale, info: LanguageInfo) {
  known.set(tag.toLowerCase(), { tag, ...info })
}

/** Forgets the languages no longer installed: every one but English and `keep`. */
export function keepLanguages(keep: readonly Locale[]) {
  const wanted = new Set(keep.map((tag) => tag.toLowerCase()))
  for (const tag of [...known.keys()]) if (tag !== ENGLISH && !wanted.has(tag)) known.delete(tag)
}

/** The languages known now: English first, then the installed packs by name. */
export function knownLanguages(): { tag: Locale; name: string; rtl: boolean }[] {
  const packs = [...known.values()].filter((l) => l.tag !== ENGLISH).sort((a, b) => a.name.localeCompare(b.name))
  return [known.get(ENGLISH)!, ...packs]
}

/** Whether the language reads right to left: as its pack says. */
export function isRtl(locale: Locale): boolean {
  return known.get(locale.toLowerCase())?.rtl ?? false
}

/** The language's name in itself, as its pack gives it; the tag when it isn't known. */
export function languageName(locale: Locale): string {
  return known.get(locale.toLowerCase())?.name ?? locale
}

const TAG = /^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$/
/** The longest language tag read, in characters. */
const LONGEST_TAG = 35
/** The score of a known language whose subtags all match the wanted ones (less one per subtag). */
const ALL_SUBTAGS_MATCH = 100

/** Whether `tag` is written as a language tag. It need not be installed. */
export function isLocale(tag: unknown): tag is Locale {
  return typeof tag === "string" && tag.length <= LONGEST_TAG && TAG.test(tag)
}

/**
 * Of the known languages, the one closest to a system tag ("zh-Hant-HK", "en-GB", "de_AT"): the
 * same tag, else one of the same language whose subtags the tag has, else any of that language.
 * Chinese for Taiwan, Hong Kong, Macau and Hant is zh-TW, the rest zh-CN. Null when none fits.
 */
export function matchLocale(tag: string, available: readonly Locale[] = knownLanguages().map((l) => l.tag)): Locale | null {
  let parts = tag.trim().toLowerCase().replace(/_/g, "-").split("-").filter(Boolean)
  const language = parts[0]
  if (!language) return null
  if (language === ENGLISH) return ENGLISH
  if (language === "zh") parts = ["zh", parts.slice(1).some((p) => ["hant", "tw", "hk", "mo"].includes(p)) ? "tw" : "cn"]
  const joined = parts.join("-")
  const exact = available.find((a) => a.toLowerCase() === joined)
  if (exact) return exact
  const same = available.filter((candidate) => {
    const lower = candidate.toLowerCase()
    return lower === language || lower.startsWith(`${language}-`)
  })
  if (!same.length) return null
  const score = (candidate: string) => {
    const subtags = candidate.toLowerCase().split("-").slice(1)
    return (subtags.every((s) => parts.slice(1).includes(s)) ? ALL_SUBTAGS_MATCH : 0) - subtags.length
  }
  return same.reduce((best, a) => (score(a) > score(best) ? a : best))
}

/** The first of the system's languages a known language matches, else English. */
export function systemLocale(languages: readonly string[] = typeof navigator === "undefined" ? [] : navigator.languages): Locale {
  for (const tag of languages) {
    const locale = matchLocale(tag)
    if (locale) return locale
  }
  return ENGLISH
}
