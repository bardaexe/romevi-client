// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { formatNumber, useT } from "@/i18n"
import type { SessionRecord } from "@/lib/types"
import { cn } from "@/lib/utils"
import { BANDS, cacheHitRate, duration, fps, formatGigabytes, percent } from "./format"

/** The band shares as one bar: brighter for faster, red for freezes. */
const BAND_FILL = ["bg-fg/80", "bg-fg/55", "bg-fg/35", "bg-warn/60", "bg-warn/85", "bg-bad"]

export function FpsSummary({ fps: frameRates }: { fps: NonNullable<SessionRecord["fps"]> }) {
  const t = useT()
  const all = [
    ["avg", frameRates.avg],
    ["med", frameRates.med],
    ["p5", frameRates.p5],
    ["p1", frameRates.p1],
  ] as const
  // With too few readings every figure is the same number; show it once.
  const stats = all.every(([, v]) => fps(v) === fps(frameRates.avg)) ? all.slice(0, 1) : all
  return (
    <div className="space-y-3">
      <dl className="grid grid-cols-2 gap-x-6 gap-y-2 sm:grid-cols-4">
        {stats.map(([key, value]) => (
          <div key={key}>
            <dt className="text-caption text-fg-3">{t(`bench.report.fps.${key}`)}</dt>
            <dd className="text-lead font-semibold text-fg tabular-nums">{fps(value)}</dd>
          </div>
        ))}
      </dl>
      <div>
        <div className="flex h-2 overflow-hidden rounded-full bg-fill-2" role="img" aria-label={t("bench.report.fps.bands")}>
          {frameRates.bands.map((share, i) => (share > 0 ? <span key={i} className={BAND_FILL[i]} style={{ width: `${share}%` }} /> : null))}
        </div>
        <ul className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-caption text-fg-3">
          {BANDS.map((band, i) =>
            frameRates.bands[i] > 0 ? (
              <li key={band} className="flex items-center gap-1.5">
                <span className={cn("size-2 rounded-full", BAND_FILL[i])} aria-hidden />
                {t(`bench.report.fps.band.${band}`)} <span className="text-fg-2 tabular-nums">{t("bench.unit.percent", { value: formatNumber(frameRates.bands[i]) })}</span>
              </li>
            ) : null,
          )}
        </ul>
        <p className="mt-2 text-caption text-fg-4">
          {t("bench.report.fps.readings", { count: frameRates.n })} · {t("bench.report.fps.lowsNote")}
        </p>
      </div>
    </div>
  )
}

/** A measure and its value; a value the build did not give is left out. */
function Fact({ label, value, note, tone }: { label: string; value: string | null; note?: string; tone?: "bad" | "warn" }) {
  if (value == null) return null
  return (
    <div className="flex items-baseline justify-between gap-4 py-1">
      <dt className="min-w-0 text-secondary text-fg-2">
        {label}
        {note && <span className="block text-caption text-fg-4">{note}</span>}
      </dt>
      <dd className={cn("shrink-0 text-secondary font-medium tabular-nums", tone === "bad" ? "text-bad" : tone === "warn" ? "text-warn" : "text-fg")}>{value}</dd>
    </div>
  )
}

const count = (value: number | null) => (value == null ? null : formatNumber(value))

export function Details({ session }: { session: SessionRecord }) {
  const t = useT()
  const hit = cacheHitRate(session)
  const tel = session.tel ?? { rv: null, ttff: null, shp: null, pmade: null, ploaded: null, prej: null, prefused: null, mguard: null, devrm: null, dips: null }
  const told = Object.values(tel).some((v) => v != null)
  // The trouble counters: a row each only when it counted something, one line when all were clean.
  const trouble = [tel.prefused, tel.prej, tel.mguard, tel.devrm]
  const clean = trouble.some((n) => n != null) && trouble.every((n) => !n)
  const nonzero = (value: number | null) => (value ? formatNumber(value) : null)
  const keptPipelines = session.diag?.kp ?? []
  const fix = session.diag?.fix ?? []
  return (
    <div className="grid gap-x-10 gap-y-5 border-t border-line px-4 py-4 md:grid-cols-[repeat(3,minmax(0,20rem))]">
      <section>
        <h5 className="text-caption font-medium text-fg-3">{t("bench.report.memory.title")}</h5>
        <dl className="mt-1">
          <Fact label={t("bench.report.memory.ram")} value={session.mem.ram == null ? null : formatGigabytes(session.mem.ram)} />
          <Fact label={t("bench.report.memory.vram")} note={t("bench.report.memory.vramNote")} value={session.mem.vram ? formatGigabytes(session.mem.vram) : null} />
          <Fact
            label={t("bench.report.memory.limit")}
            value={session.mem.vlim == null ? null : session.mem.vlim ? t("bench.unit.yes") : t("bench.unit.no")}
            tone={session.mem.vlim ? "warn" : undefined}
          />
        </dl>
      </section>
      <section>
        <h5 className="text-caption font-medium text-fg-3">{t("bench.report.tel.title")}</h5>
        {told ? (
          <div className="mt-1">
            <dl>
              <Fact label={t("bench.report.tel.ttff")} value={tel.ttff == null ? null : duration(tel.ttff)} />
              <Fact label={t("bench.report.tel.shp")} value={tel.shp == null ? null : duration(tel.shp)} />
              <Fact
                label={t("bench.report.tel.pcache")}
                note={hit == null ? undefined : t("bench.report.tel.pcacheDetail", { loaded: formatNumber(tel.ploaded!), total: formatNumber(tel.ploaded! + tel.pmade!) })}
                value={hit == null ? null : percent(hit)}
              />
              <Fact label={t("bench.report.tel.prefused")} value={nonzero(tel.prefused)} tone="bad" />
              <Fact label={t("bench.report.tel.prej")} value={nonzero(tel.prej)} tone="warn" />
              <Fact label={t("bench.report.tel.mguard")} value={nonzero(tel.mguard)} tone="warn" />
              <Fact label={t("bench.report.tel.devrm")} value={nonzero(tel.devrm)} tone="bad" />
            </dl>
            {clean && <p className="py-1 text-secondary text-fg-3">{t("bench.report.tel.clean")}</p>}
            <dl>
              <Fact label={t("bench.report.tel.dips")} value={count(tel.dips)} />
              {tel.rv && <Fact label={t("bench.report.tel.rv")} value={tel.rv} />}
            </dl>
          </div>
        ) : (
          <p className="mt-1 py-1 text-secondary text-fg-4">{t("bench.report.tel.none")}</p>
        )}
      </section>
      <section>
        <h5 className="text-caption font-medium text-fg-3">{t("bench.report.diag.title")}</h5>
        <div className="mt-1 space-y-2 py-1 text-secondary">
          {keptPipelines.length ? (
            <div>
              <p className="text-fg-2">{t("bench.report.diag.kp")}</p>
              <ul className="mt-1 flex flex-wrap gap-1.5">
                {keptPipelines.map((id) => (
                  <li key={id} className="rounded-sm bg-warn/10 px-1.5 py-0.5 font-mono text-caption text-warn">
                    {id}
                  </li>
                ))}
              </ul>
            </div>
          ) : (
            <p className="text-fg-3">{t("bench.report.diag.kpNone")}</p>
          )}
          {fix.length > 0 && (
            <div>
              <p className="text-fg-2">{t("bench.report.diag.fix")}</p>
              <ul className="mt-1 flex flex-wrap gap-1.5">
                {fix.map((id) => (
                  <li key={id} className="rounded-sm bg-fill-3 px-1.5 py-0.5 font-mono text-caption text-fg-2">
                    {id}
                  </li>
                ))}
              </ul>
            </div>
          )}
          <dl>
            {session.diag?.agi && <Fact label={t("bench.report.diag.agi")} value={session.diag.agi} />}
          </dl>
          {session.diag?.sw != null && <p className="text-caption text-fg-4">{t("bench.report.diag.switches", { count: session.diag.sw })}</p>}
        </div>
      </section>
    </div>
  )
}
