// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The bench's numbers and dates in a language pack's conventions (moved from the German and
// Persian tests in src/i18n, which no longer import a feature).
import { afterEach, expect, it } from "vitest"
import { formatBytes, formatNumber, setLocale, t } from "@/i18n"
import { loadPack } from "@/i18n/test-packs"
import { duration, fps, sessionWhen } from "./format"

loadPack("de")
loadPack("fa")
afterEach(() => setLocale("en"))

it("formats session dates, duration and FPS using German conventions", () => {
  setLocale("de")
  const localStart = new Date(2026, 10, 30, 13, 45, 0)
  expect(sessionWhen(localStart.getTime() / 1000)).toBe("30.11.2026, 13:45")
  expect(duration(125 * 60)).toBe("2 h 5 min")
  expect(fps(1234.56)).toBe("1.234,6 FPS")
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
