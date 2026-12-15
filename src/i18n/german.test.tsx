// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { afterEach, expect, it } from "vitest"
import { duration, fps, sessionWhen } from "@/features/bench/format"
import { renderToStaticMarkup } from "react-dom/server"
import { formatBytes, formatList, formatNumber, getLocale, setLocale, t, Trans } from "./index"
import { isLocale, knownLanguages, languageName, matchLocale, systemLocale } from "./locales"
import { loadPack } from "./test-packs"
import { shortStage } from "@/lib/format"
import type { StageKind } from "@/lib/types"

loadPack("de")
afterEach(() => setLocale("en"))

it("registers the German pack in the language picker and resolves German system variants", () => {
  expect(knownLanguages().map((l) => l.tag)).toContain("de")
  expect(languageName("de")).toBe("Deutsch")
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
  expect(t("library.overview.changes.title")).toBe("Was ist neu?")
  expect(t("library.overview.changes.compare")).toBe("Vollständigen Vergleich ansehen")
  expect(t("settings.storage.saveProtection")).toBe("Spielstandschutz")
  expect(t("settings.mods.title")).toBe("Mods und Steuerung")
})

it.each([
  [0, "0 Commits"],
  [1, "1 Commit"],
  [2, "2 Commits"],
  [1.5, "1,5 Commits"],
  [1234, "1.234 Commits"],
])("formats German commit counts and plurals for %s", (count, expected) => {
  setLocale("de")
  expect(t("library.overview.changes.commits", { count })).toBe(expected)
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
  expect(t("library.overview.changes.versions", { version: "012abcd", current: "deadbee" })).toBe("<code>012abcd</code> · installiert: <code>deadbee</code>")
  expect(t("library.launch.switchesHint")).toContain("VICTORY_NAME=value")
  const html = renderToStaticMarkup(<Trans k="legal.notice.points.game" tags={{ b: (s) => <strong>{s}</strong> }} />)
  expect(html).toContain("<strong>Du musst das Spiel selbst bereitstellen.</strong>")
  expect(t("legal.notice.translationNote")).toContain("englische Fassung maßgeblich")
})


it("keeps the Polish pack registered alongside German", () => {
  loadPack("pl")
  expect(knownLanguages().map((l) => l.tag)).toContain("pl")
  expect(languageName("pl")).toBe("Polski")
  expect(matchLocale("pl-PL")).toBe("pl")
  expect(systemLocale(["pl-PL", "de-DE"])).toBe("pl")
})

it("localizes new reports, network, mods and bulk actions without weakening sharing privacy", () => {
  setLocale("de")
  expect(t("bench.report.title")).toBe("Letzte Sitzungen")
  expect(t("bench.report.fps.readings", { count: 1 })).toBe("1 Messwert, nach den ersten 2 Minuten")
  expect(t("bench.report.fps.readings", { count: 2 })).toBe("2 Messwerte, nach den ersten 2 Minuten")
  expect(t("bench.community.hours", { count: 1 })).toBe("über 1 Stunde")
  expect(t("bench.community.hours", { count: 2 })).toBe("über 2 Stunden")
  // The share dialog's wording changed with the portal: until the pack has it again, English shows.
  expect(t("bench.share.privacyTitle")).toBe("Published without your name")
  expect(t("bench.share.copy")).toBe("Kopieren")
  expect(t("settings.network.hint")).toContain("http://127.0.0.1:7890")
  expect(t("settings.psPads.onHint")).toContain("xinput1_4.dll")
  expect(t("library.mods.title")).toBe("Mods")
  expect(t("library.changes.restoreHint")).toContain("Spielstand wird dabei nicht wiederhergestellt")
  expect(t("shell.bulk.selected.update", { count: 2 })).toBe("Auswahl aktualisieren (2)")
})


it("formats session dates, duration and FPS using German conventions", () => {
  setLocale("de")
  const localStart = new Date(2026, 10, 30, 13, 45, 0)
  expect(sessionWhen(localStart.getTime() / 1000)).toBe("30.11.2026, 13:45")
  expect(duration(125 * 60)).toBe("2 h 5 min")
  expect(fps(1234.56)).toBe("1.234,6 FPS")
})

it.each([
  ["downloading", "Projekt wird heruntergeladen", "Download…"],
  ["building", "Wird kompiliert (beim ersten Mal dauert es mehrere Minuten)", "Kompilierung…"],
  ["warming", "Spiel-Shader werden für diesen Build vorbereitet (einmal pro Build)", "Vorbereitung…"],
  ["warming", "Pipelines früherer Spielstarts werden vorbereitet (nur neue)", "Vorbereitung…"],
  ["installing_tools", "Werkzeuge werden installiert (Windows fragt nach deiner Erlaubnis)", "Installation…"],
  ["uninstalling", "Projekt wird deinstalliert", "Deinstallation…"],
  ["checking", "Bekannte Probleme werden überprüft", "Prüfung…"],
] as const)("uses a compact German label for %s while preserving the detailed text", (kind, detail, compact) => {
  setLocale("de")
  expect(shortStage(kind as StageKind, detail)).toBe(compact)
  expect(shortStage("other", detail)).toBe(detail)
})

it("retains dynamic benchmark limits, a single FPS unit and complete privacy wording", () => {
  setLocale("de")
  expect(t("bench.community.iqr", { low: "20,5", high: "30,5" })).toBe("Mittlere 50 %: 20,5 bis 30,5 FPS")
  expect(t("bench.community.level.early", { count: 1 })).toBe("Vorläufige Daten: 1 Spieler")
  expect(t("bench.community.level.early", { count: 3 })).toBe("Vorläufige Daten: 3 Spieler")
  expect(t("bench.community.levelNote.early", { early: 2, accounts: 5, pcs: 3 })).toBe("Erste Ergebnisse ab 2 Spielern, vollständige Ergebnisse ab 5 Spielern auf 3 PCs.")
  expect(t("library.graphics.renderScale", { percent: 50 })).toBe("Render-Skalierung: 50 %.")
  expect(t("dialogs.presets.currentDetail")).toBe("Startargumente und Umgebungsvariablen beibehalten.")
  expect(t("bench.share.items.pc")).toBe("Deine Grafikkarte, dein Prozessor, RAM und Grafikspeicher in ganzen GB sowie Betriebssystem und Version")
  // Sessions are shared by themselves now: the old "only when you share" line is gone, so English shows.
  expect(t("bench.report.intro")).toContain("Settings › Privacy")
  expect(t("library.updateDialog.description")).toContain("Deine Spielstände werden nicht verändert.")
})
