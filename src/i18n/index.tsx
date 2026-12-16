// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The window's words in the player's language. See docs/I18N.md.
//
// - `useT()` in components: `const t = useT()`, then `t("settings.language.label")`.
//   Keys and their `{placeholders}` are checked by TypeScript.
// - `t()` outside components (toasts, stores); `useT()` is the same function, but
//   it also re-renders the component when the language changes.
// - `<Trans k="…" values={{…}} tags={{ code: (s) => <code>{s}</code> }} />` for a
//   message with markup (`<code>…</code>`) or React elements in its placeholders.
// - `formatNumber`, `formatBytes`, `formatList` write numbers and lists the language's way.
//
// The language is the launcher's (the snapshot's `locale`): the player's choice in
// Settings, else the system's. Until the first snapshot arrives, the last language
// used on this PC, else the system's.

import { Fragment, type ReactNode, useSyncExternalStore } from "react"
import { ENGLISH, isLocale, isRtl, type Locale, registerLanguage, systemLocale } from "./locales"
import { en, type Messages } from "./messages/en"
import type { MessageAt, MessageKey, MessageTree, ParamNames, ParamValue, PluralForms } from "./types"

export {
  ENGLISH,
  isRtl,
  keepLanguages,
  knownLanguages,
  languageName,
  type Locale,
  matchLocale,
  registerLanguage,
  systemLocale,
} from "./locales"

/** The window's messages per language: English, and each installed pack's once it is loaded. */
const catalogs = new Map<string, MessageTree>([[ENGLISH, en]])

/** The tag Intl formats with: Persian keeps Latin digits and the Gregorian calendar. */
const INTL_TAGS: Readonly<Record<string, string>> = { fa: "fa-u-ca-gregory-nu-latn" }
const intlTag = (locale: Locale) => INTL_TAGS[locale] ?? locale
const STORAGE_KEY = "romevi.locale"
/** The last pack shown, so the next start shows it before the launcher answers. */
const PACK_KEY = "romevi.language-pack"

export type Key = MessageKey<Messages>

/** The parameters a message needs: none, or an object with each placeholder (and `count`). */
export type ParamsFor<K extends Key> = [ParamNames<MessageAt<Messages, K>>] extends [never]
  ? [params?: Record<string, never>]
  : [params: Record<ParamNames<MessageAt<Messages, K>>, ParamValue>]

function initialLocale(): Locale {
  try {
    const cached = JSON.parse(localStorage.getItem(PACK_KEY) ?? "null") as { tag: string; name: string; rtl: boolean; window: MessageTree } | null
    if (cached && isLocale(cached.tag) && cached.window && typeof cached.window === "object") {
      registerLanguage(cached.tag, { name: cached.name, rtl: cached.rtl })
      catalogs.set(cached.tag.toLowerCase(), cached.window)
    }
    const saved = localStorage.getItem(STORAGE_KEY)
    if (isLocale(saved)) return saved
  } catch {
    // No storage (tests, private mode), or a cache that doesn't read: the system's language.
  }
  return systemLocale()
}

let current: Locale = initialLocale()
const listeners = new Set<() => void>()

function apply() {
  if (typeof document !== "undefined") {
    document.documentElement.lang = current
    document.documentElement.dir = isRtl(current) ? "rtl" : "ltr"
  }
}
apply()

function notify() {
  apply()
  listeners.forEach((listener) => listener())
}

/** The language the window is in now. */
export function getLocale(): Locale {
  return current
}

/** The tag Intl formats with: Persian keeps Latin digits and the Gregorian calendar. */
export function intlLocale(): string {
  return intlTag(current)
}

/** Whether the window has `locale`'s messages (English always). */
export function hasCatalog(locale: Locale): boolean {
  return catalogs.has(locale.toLowerCase())
}

/**
 * Adds an installed pack's window messages (from the launcher's `language_window`). The pack
 * of the language shown now is also kept for the next start.
 */
export function registerCatalog(locale: Locale, info: { name: string; rtl: boolean }, window: MessageTree) {
  registerLanguage(locale, info)
  catalogs.set(locale.toLowerCase(), window)
  if (locale.toLowerCase() === current.toLowerCase()) {
    rememberPack(locale, info, window)
    notify()
  }
}

function rememberPack(locale: Locale, info: { name: string; rtl: boolean }, window: MessageTree) {
  try {
    if (locale === ENGLISH) localStorage.removeItem(PACK_KEY)
    else localStorage.setItem(PACK_KEY, JSON.stringify({ tag: locale, ...info, window }))
  } catch {
    // Too large for storage, or none: the next start shows English until the launcher answers.
  }
}

/** Shows the window in `locale` (the launcher's, from the snapshot). Unknown tags are ignored. */
export function setLocale(locale: string | null | undefined) {
  if (!isLocale(locale) || locale === current) return
  current = locale
  try {
    localStorage.setItem(STORAGE_KEY, locale)
    if (locale === ENGLISH) localStorage.removeItem(PACK_KEY)
  } catch {
    // Only the first paint of the next start uses it.
  }
  notify()
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

/** The current language, updated when it changes. */
export function useLocale(): Locale {
  return useSyncExternalStore(subscribe, getLocale, getLocale)
}

function lookup(tree: MessageTree, key: string): string | PluralForms | undefined {
  let node: MessageTree | string | PluralForms | undefined = tree
  for (const part of key.split(".")) {
    if (!node || typeof node === "string") return undefined
    node = (node as MessageTree)[part]
  }
  if (typeof node === "string") return node
  if (node && typeof node === "object" && typeof (node as PluralForms).other === "string") return node as PluralForms
  return undefined
}

const pluralRules = new Map<Locale, Intl.PluralRules>()
const numberFormats = new Map<string, Intl.NumberFormat>()

function numberFormat(locale: Locale, options?: Intl.NumberFormatOptions) {
  const id = `${locale}|${JSON.stringify(options ?? {})}`
  let format = numberFormats.get(id)
  if (!format) {
    format = new Intl.NumberFormat(intlTag(locale), options)
    numberFormats.set(id, format)
  }
  return format
}

/** The message's text for this language: the plural form for `count` when it has forms. */
function template(locale: Locale, key: string, params?: Record<string, unknown>): string {
  const found = lookup(catalogs.get(locale.toLowerCase()) ?? en, key) ?? lookup(en, key)
  if (found === undefined) {
    if (import.meta.env.DEV) console.warn(`[i18n] no message "${key}"`)
    return key
  }
  if (typeof found === "string") return found
  const count = Number(params?.count ?? 0)
  let rules = pluralRules.get(locale)
  if (!rules) {
    rules = new Intl.PluralRules(locale)
    pluralRules.set(locale, rules)
  }
  if (count === 0 && found.zero !== undefined) return found.zero
  return found[rules.select(count) as keyof PluralForms] ?? found.other
}

/** Splits a message into text and `{name}` placeholders (`{{` and `}}` are braces). */
function pieces(text: string): (string | { name: string })[] {
  const out: (string | { name: string })[] = []
  let literal = ""
  for (let i = 0; i < text.length; i++) {
    const character = text[i]
    if ((character === "{" || character === "}") && text[i + 1] === character) {
      literal += character
      i++
    } else if (character === "{") {
      const end = text.indexOf("}", i)
      if (end < 0) {
        literal += text.slice(i)
        break
      }
      if (literal) out.push(literal)
      literal = ""
      out.push({ name: text.slice(i + 1, end).trim() })
      i = end
    } else {
      literal += character
    }
  }
  if (literal) out.push(literal)
  return out
}

function written(value: unknown, locale: Locale): string {
  const text = typeof value === "number" ? numberFormat(locale).format(value) : String(value)
  // Catalogs stay free of bidi control characters: a value is isolated only when it is
  // rendered, so «3.4 MB» keeps its order while a Persian value still reads right to left.
  return isRtl(locale) ? `\u2068${text}\u2069` : text
}

const LTR_CORE = /[A-Za-z0-9\u00C0-\u024F]/
const LTR_JOIN = new Set([" ", ".", "_", ":", "/", "\\", "%", "+", ",", "#", "@", "&", "=", "?", ";", "~", "$", "|", "'", "’", "-"])
// A token suffix such as "%", "C++" or a path's last "/" stays with its run; a space or
// sentence punctuation after it does not.
const LTR_SUFFIX = new Set(["%", "+", "#", "/", "\\"])

/**
 * Wraps each maximal Latin run in FSI…PDI, so «8 GB» cannot become «GB 8» inside a Persian
 * sentence. Catalogs stay free of bidi control characters; this is applied at render time for
 * right-to-left output only. Existing isolates (from `written`) are skipped, so values are not
 * wrapped twice.
 */
export function isolateLtrRuns(text: string): string {
  let out = ""
  let i = 0
  let depth = 0
  while (i < text.length) {
    const character = text[i]
    if (character === "\u2068") {
      depth++
    } else if (character === "\u2069" && depth > 0) {
      depth--
    } else if (depth === 0 && LTR_CORE.test(character)) {
      // The run ends after the last core character; trailing join characters stay outside.
      let end = i + 1
      let j = end
      while (j < text.length) {
        if (LTR_CORE.test(text[j])) {
          end = ++j
        } else if (LTR_JOIN.has(text[j])) {
          let next = j
          while (next < text.length && LTR_JOIN.has(text[next])) next++
          if (next < text.length && LTR_CORE.test(text[next])) {
            j = next
          } else {
            // A trailing "%" or "C++" belongs to the value; a trailing space or sentence
            // punctuation stays outside the isolate.
            if (LTR_SUFFIX.has(text[j])) {
              let endOfSuffix = j
              while (endOfSuffix < text.length && LTR_SUFFIX.has(text[endOfSuffix])) endOfSuffix++
              end = endOfSuffix
            }
            break
          }
        } else {
          break
        }
      }
      out += `\u2068${text.slice(i, end)}\u2069`
      i = end
      continue
    }
    out += character
    i++
  }
  // A value's own isolate may be followed by a fixed suffix such as the "%" in "{percent}%":
  // keep the suffix with the value instead of leaving it outside the isolate.
  return out.replace(/\u2069([%+#\/\\]+)/g, "$1\u2069")
}

/**
 * The message `key` in the current language, with its placeholders filled in. Numbers are
 * written the language's way (pass a string for an id or a year). Falls back to English.
 */
export function t<K extends Key>(key: K, ...[params]: ParamsFor<K>): string {
  const locale = current
  const values = params as Record<string, unknown> | undefined
  const text = pieces(template(locale, key, values))
    .map((piece) => (typeof piece === "string" ? piece : piece.name in (values ?? {}) ? written(values![piece.name], locale) : `{${piece.name}}`))
    .join("")
  return isRtl(locale) ? isolateLtrRuns(text) : text
}

/** `t` for components: the same function, and the component re-renders when the language changes. */
export function useT(): typeof t {
  useLocale()
  return t
}

type TagRenderer = (children: ReactNode) => ReactNode

/**
 * A message with markup: `<name>…</name>` tags are drawn by `tags[name]`, and placeholders
 * can hold React elements. Unknown tags are shown as their text.
 */
export function Trans<K extends Key>({
  k: messageKey,
  values,
  tags,
}: {
  k: K
  values?: Partial<Record<ParamNames<MessageAt<Messages, K>>, ReactNode>>
  tags?: Record<string, TagRenderer>
}) {
  const locale = useLocale()
  const params = values as Record<string, unknown> | undefined
  const text = template(locale, messageKey, params)
  // Tokens: tags open and close; the text between them is split into placeholders.
  const tokens = text.split(/(<\/?[a-zA-Z][\w-]*>)/)
  const stack: { tag: string | null; children: ReactNode[] }[] = [{ tag: null, children: [] }]
  let nextKey = 0
  for (const token of tokens) {
    if (!token) continue
    const open = /^<([a-zA-Z][\w-]*)>$/.exec(token)
    const close = /^<\/([a-zA-Z][\w-]*)>$/.exec(token)
    if (open && tags?.[open[1]]) {
      stack.push({ tag: open[1], children: [] })
    } else if (close && stack.length > 1 && stack[stack.length - 1].tag === close[1]) {
      const done = stack.pop()!
      stack[stack.length - 1].children.push(<Fragment key={nextKey++}>{tags![done.tag!](<>{done.children}</>)}</Fragment>)
    } else {
      for (const piece of pieces(token)) {
        const node =
          typeof piece === "string"
            ? isRtl(locale)
              ? isolateLtrRuns(piece)
              : piece
            : piece.name in (params ?? {})
              ? typeof params![piece.name] === "string" || typeof params![piece.name] === "number"
                ? written(params![piece.name], locale)
                : (params![piece.name] as ReactNode)
              : `{${piece.name}}`
        stack[stack.length - 1].children.push(<Fragment key={nextKey++}>{node}</Fragment>)
      }
    }
  }
  while (stack.length > 1) {
    const open = stack.pop()!
    stack[stack.length - 1].children.push(...open.children)
  }
  return <>{stack[0].children}</>
}

/** A number written the current language's way. */
export function formatNumber(value: number, options?: Intl.NumberFormatOptions): string {
  return numberFormat(current, options).format(value)
}

/** Bytes in a kilobyte, as sizes are counted here. */
const BYTES_PER_KIB = 1024

/** A size in B, KB, MB, GB or TB (1024-based) with one decimal, written the language's way. */
export function formatBytes(bytes: number): string {
  if (bytes < BYTES_PER_KIB) return `${formatNumber(bytes)} B`
  const units = ["KB", "MB", "GB", "TB"]
  let value = bytes / BYTES_PER_KIB
  let unit = 0
  while (value >= BYTES_PER_KIB && unit < units.length - 1) {
    value /= BYTES_PER_KIB
    unit++
  }
  return `${formatNumber(value, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} ${units[unit]}`
}

/**
 * Items joined the language's way: "a, b, and c" or "a、b 和 c". In Chinese, a space goes
 * between Chinese and Latin letters or digits (docs/I18N.md), which Intl.ListFormat leaves out.
 */
export function formatList(items: readonly string[], type: "conjunction" | "disjunction" | "unit" = "conjunction"): string {
  const list = new Intl.ListFormat(intlTag(current), { style: "long", type }).format(items)
  return current.startsWith("zh") ? spaceBetweenScripts(list) : list
}

const HAN = "\\p{Script=Han}"
const LATIN = "[A-Za-z0-9+#]"
const HAN_THEN_LATIN = new RegExp(`(${HAN})(${LATIN})`, "gu")
const LATIN_THEN_HAN = new RegExp(`(${LATIN})(${HAN})`, "gu")

/** "NVIDIA和AMD" → "NVIDIA 和 AMD". */
export function spaceBetweenScripts(text: string): string {
  return text.replace(HAN_THEN_LATIN, "$1 $2").replace(LATIN_THEN_HAN, "$1 $2")
}
