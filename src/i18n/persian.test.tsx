// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { afterEach, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { sessionWhen } from "@/features/bench/format"
import { formatBytes, formatNumber, isolateLtrRuns, isRtl, knownLanguages, languageName, matchLocale, setLocale, systemLocale, t, Trans } from "./index"
import { loadPack } from "./test-packs"

loadPack("fa")
afterEach(() => setLocale("en"))

it("registers the Persian pack in the language picker and resolves Persian system variants", () => {
  expect(knownLanguages().map((l) => l.tag)).toContain("fa")
  expect(languageName("fa")).toBe("فارسی")
  expect(isRtl("fa")).toBe(true)
  expect(isRtl("en")).toBe(false)
  for (const tag of ["fa", "fa-IR", "fa-AF", "fa_IR", " FA "]) expect(matchLocale(tag)).toBe("fa")
  expect(systemLocale(["fa-IR", "en"])).toBe("fa")
  expect(systemLocale(["ja-JP", "fa-AF", "en-US"])).toBe("fa")
  expect(systemLocale([""])).toBe("en")
})

it("writes Persian numbers, sizes and dates with Latin digits and the Gregorian calendar", () => {
  setLocale("fa")
  expect(formatNumber(1234.5)).toBe("1,234.5")
  expect(formatBytes(1.5 * 1024 ** 3)).toBe("1.5 GB")
  expect(t("shell.row.badgeUpdate")).toBe("آپدیت")
  expect(t("legal.notice.translationNote")).toContain("انگلیسی")
  const when = sessionWhen(new Date(2026, 10, 30, 13, 45).getTime() / 1000)
  expect(when).toContain("نوامبر 2026")
  expect(when).toMatch(/[0-9]{4}/)
  expect(when).not.toMatch(/[۰-۹٠-٩]/)
})

it("isolates interpolated values only in right-to-left output", () => {
  setLocale("fa")
  expect(t("shell.update.progress", { got: "3.4 MB", total: "17.5 MB" })).toBe("\u20683.4 MB\u2069 از \u206817.5 MB\u2069")
  setLocale("en")
  expect(t("shell.update.progress", { got: "3.4 MB", total: "17.5 MB" })).toBe("3.4 MB of 17.5 MB")
  expect(t("shell.update.progress", { got: "3.4 MB", total: "17.5 MB" })).not.toMatch(/[\u2068\u2069]/)
})

it("isolates fixed Latin runs for right-to-left output only", () => {
  setLocale("fa")
  const detail = t("format.mode.fast.detail")
  expect(detail).toContain("\u20688 GB\u2069")
  expect(detail).toContain("\u206816 GB\u2069")
  expect(t("dialogs.setup.tools.ready")).toContain("\u2068C++\u2069")
  expect(t("library.graphics.renderScale", { percent: 50 })).toContain("\u206850%\u2069")
  expect(t("library.launch.switchesHint")).toContain("\u2068VICTORY_NAME=value\u2069")
  const html = renderToStaticMarkup(<Trans k="legal.notice.points.game" tags={{ b: (s) => <strong>{s}</strong> }} />)
  expect(html).toContain("\u2068ROME VI\u2069")
  setLocale("en")
  const english = "Series S at half scale, memory saver on: for 8 GB cards or 16 GB of RAM"
  expect(t("format.mode.fast.detail")).toBe(english)
  expect(t("format.mode.fast.detail")).not.toMatch(/[\u2068\u2069]/)
})

it("keeps technical runs and their suffixes together", () => {
  expect(isolateLtrRuns("50%")).toBe("\u206850%\u2069")
  expect(isolateLtrRuns("50%.")).toBe("\u206850%\u2069.")
  expect(isolateLtrRuns("8 GB،")).toBe("\u20688 GB\u2069،")
  expect(isolateLtrRuns("https://example.com/?q=1")).toBe("\u2068https://example.com/?q=1\u2069")
  expect(isolateLtrRuns("VICTORY_NAME=value")).toBe("\u2068VICTORY_NAME=value\u2069")
  expect(isolateLtrRuns("C:\\Games\\Build\\file.exe")).toBe("\u2068C:\\Games\\Build\\file.exe\u2069")
})
