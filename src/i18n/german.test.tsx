import { afterEach, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { formatBytes, formatList, formatNumber, getLocale, setLocale, t, Trans } from "./index"
import { isLocale, LOCALE_NAMES, LOCALES, matchLocale, systemLocale } from "./locales"

afterEach(() => setLocale("en"))

it("registers German in the language picker and resolves German system variants", () => {
  expect(LOCALES).toContain("de")
  expect(LOCALE_NAMES.de).toBe("Deutsch")
  expect(isLocale("de")).toBe(true)
  for (const tag of ["de", "de-DE", "de-AT", "de-CH", "de-LU", "de-Latn-DE", " DE_de "]) expect(matchLocale(tag)).toBe("de")
  expect(systemLocale(["ja-JP", "de-CH", "en-US"])).toBe("de")
  expect(systemLocale(["en-US", "de-DE"])).toBe("en")
  expect(systemLocale(["ja-JP"])).toBe("en")
})

it("uses the selected German catalog without falling back to English", () => {
  setLocale("de")
  expect(getLocale()).toBe("de")
  expect(t("shell.nav.library")).toBe("Bibliothek")
  expect(t("settings.title")).toBe("Einstellungen")
  expect(t("library.overview.newBuild")).toBe("Ein neuer Build ist verfügbar")
  expect(t("library.overview.changes.compare")).toBe("Vollständigen Vergleich ansehen")
  expect(t("settings.storage.saveProtection")).toBe("Spielstandschutz")
  expect(t("settings.mods.title")).toBe("Mods und Steuerung")
})

it.each([
  [0, "Was ist neu? (0 Commits)"],
  [1, "Was ist neu? (1 Commit)"],
  [2, "Was ist neu? (2 Commits)"],
  [1.5, "Was ist neu? (1,5 Commits)"],
  [1234, "Was ist neu? (1.234 Commits)"],
])("formats German commit counts and plurals for %s", (count, expected) => {
  setLocale("de")
  expect(t("library.overview.changes.count", { count })).toBe(expected)
})

it("formats decimals, sizes and conjunctions in German", () => {
  setLocale("de")
  expect(formatNumber(1234.5)).toBe("1.234,5")
  expect(formatBytes(1.5 * 1024 ** 3)).toBe("1,5 GB")
  expect(formatList(["Git", "Rust", "C++"])).toBe("Git, Rust und C++")
  expect(t("library.activity.omitted", { count: 1 })).toBe("1 ältere Zeile ist nicht mehr im Log sichtbar.")
  expect(t("library.activity.omitted", { count: 2 })).toBe("2 ältere Zeilen sind nicht mehr im Log sichtbar.")
})

it("retains version identifiers, technical names and legal markup", () => {
  setLocale("de")
  expect(t("library.overview.newVersion", { version: "012abcd", current: "deadbee" })).toBe("Version 012abcd · installiert: deadbee")
  expect(t("library.launch.switchesHint")).toContain("VICTORY_NAME=value")
  const html = renderToStaticMarkup(<Trans k="legal.notice.points.game" tags={{ b: (s) => <strong>{s}</strong> }} />)
  expect(html).toContain("<strong>Du musst das Spiel selbst bereitstellen.</strong>")
  expect(t("legal.notice.translationNote")).toContain("englische Fassung maßgeblich")
})
