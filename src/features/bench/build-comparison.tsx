// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useT } from "@/i18n"
import type { SessionRecord } from "@/lib/types"
import { buildShort, cacheHitRate, duration, fps, formatGigabytes, percent } from "./format"
import { ExitMark } from "./session-report"

/**
 * The newest session against the last one on another build, when the build changed: the
 * same measures side by side, so an update's effect on this PC reads at a glance.
 */
export function BuildComparison({ sessions }: { sessions: SessionRecord[] }) {
  const t = useT()
  const now = sessions[0]
  const before = sessions.find((s) => s.b && s.b !== now.b)
  if (!now.b || !before?.b) return null
  const hitNow = cacheHitRate(now)
  const hitBefore = cacheHitRate(before)
  const rows: { label: string; a: string | null; b: string | null }[] = [
    { label: t("bench.report.fps.med"), a: before.fps && fps(before.fps.med), b: now.fps && fps(now.fps.med) },
    { label: t("bench.report.fps.p1"), a: before.fps && fps(before.fps.p1), b: now.fps && fps(now.fps.p1) },
    { label: t("bench.report.length"), a: duration(before.len), b: duration(now.len) },
    { label: t("bench.report.memory.ram"), a: before.mem.ram == null ? null : formatGigabytes(before.mem.ram), b: now.mem.ram == null ? null : formatGigabytes(now.mem.ram) },
    { label: t("bench.report.memory.vram"), a: before.mem.vram == null ? null : formatGigabytes(before.mem.vram), b: now.mem.vram == null ? null : formatGigabytes(now.mem.vram) },
    { label: t("bench.report.tel.ttff"), a: before.tel?.ttff == null ? null : duration(before.tel.ttff), b: now.tel?.ttff == null ? null : duration(now.tel.ttff) },
    { label: t("bench.report.tel.pcache"), a: hitBefore == null ? null : percent(hitBefore), b: hitNow == null ? null : percent(hitNow) },
  ].filter((r) => r.a != null || r.b != null)
  return (
    <div className="rounded-lg border border-line bg-fill-1 px-4 py-3">
      <h4 className="text-body font-medium text-fg">{t("bench.report.compare.title")}</h4>
      <p className="mt-0.5 text-caption text-fg-3">
        {t("bench.report.compare.intro", { previous: buildShort(before.b) ?? "", current: buildShort(now.b) ?? "" })}
      </p>
      <table className="mt-2 w-full max-w-2xl text-secondary">
        <thead>
          <tr className="text-start text-caption text-fg-4">
            <th className="py-1 font-normal">{t("bench.report.compare.metric")}</th>
            <th className="py-1 text-right font-normal">{t("bench.report.compare.before")}</th>
            <th className="py-1 text-right font-normal">{t("bench.report.compare.after")}</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-line">
          {rows.map((row) => (
            <tr key={row.label}>
              <td className="py-1.5 text-fg-2">{row.label}</td>
              <td className="py-1.5 text-right text-fg-3 tabular-nums">{row.a ?? t("bench.unit.unknown")}</td>
              <td className="py-1.5 text-right font-medium text-fg tabular-nums">{row.b ?? t("bench.unit.unknown")}</td>
            </tr>
          ))}
          {now.exit !== before.exit && (
            <tr>
              <td className="py-1.5 text-fg-2">{t("bench.report.compare.ending")}</td>
              <td className="py-1.5 text-right text-fg-3">
                <ExitMark exit={before.exit} />
              </td>
              <td className="py-1.5 text-right">
                <ExitMark exit={now.exit} />
              </td>
            </tr>
          )}
        </tbody>
      </table>
    </div>
  )
}
