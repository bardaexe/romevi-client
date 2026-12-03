// The languages the window speaks. Keep in step with `Locale` in
// src-tauri/src/i18n.rs, which matches system languages the same way.

export const LOCALES = ["en", "de", "zh-TW", "zh-CN", "fr", "hu", "es", "ru", "pt-BR", "pl", "tr", "fa"] as const

export type Locale = (typeof LOCALES)[number]

/** Languages written right to left (fa today). */
const RTL_TAGS: ReadonlySet<string> = new Set(["fa"])

/** Whether the language reads right to left. */
export function isRtl(locale: Locale): boolean {
  return RTL_TAGS.has(locale)
}

/** Each language's name in itself, as a language menu shows it. */
export const LOCALE_NAMES: Record<Locale, string> = {
  en: "English",
  de: "Deutsch",
  "zh-TW": "繁體中文",
  "zh-CN": "简体中文",
  fr: "Français",
  hu: "Magyar",
  es: "Español",
  ru: "Русский",
  "pt-BR": "Português (Brasil)",
  pl: "Polski",
  tr: "Türkçe",
  fa: "فارسی",
}

export function isLocale(tag: unknown): tag is Locale {
  return typeof tag === "string" && (LOCALES as readonly string[]).includes(tag)
}

/**
 * The closest language for a BCP 47 tag ("zh-Hant-HK", "en-GB"): traditional Chinese for
 * Taiwan, Hong Kong, Macau and Hant, simplified for the rest of Chinese. Null when none fits.
 */
export function matchLocale(tag: string): Locale | null {
  const parts = tag.trim().toLowerCase().replace(/_/g, "-").split("-")
  if (parts[0] === "en") return "en"
  if (parts[0] === "de") return "de"
  if (parts[0] === "fr") return "fr"
  if (parts[0] === "hu") return "hu"
  if (parts[0] === "es") return "es"
  if (parts[0] === "ru") return "ru"
  if (parts[0] === "pt") return "pt-BR"
  if (parts[0] === "pl") return "pl"
  if (parts[0] === "tr") return "tr"
  if (parts[0] === "fa") return "fa"
  if (parts[0] === "zh") return parts.slice(1).some((p) => ["hant", "tw", "hk", "mo"].includes(p)) ? "zh-TW" : "zh-CN"
  return null
}

/** The first of the system's languages the window speaks, else English. */
export function systemLocale(languages: readonly string[] = typeof navigator === "undefined" ? [] : navigator.languages): Locale {
  for (const tag of languages) {
    const locale = matchLocale(tag)
    if (locale) return locale
  }
  return "en"
}
