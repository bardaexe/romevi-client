// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { AlertTriangle, ChevronDown, Share2 } from "lucide-react"
import { useEffect, useState } from "react"
import { getBenchMine } from "@/api/bench"
import { Button } from "@/components/ui/button"
import { Tooltip } from "@/components/ui/tooltip"
import { formatNumber, isRtl, Trans, useLocale, useT } from "@/i18n"
import type { BenchMine, Project, SessionRecord } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { BANDS, buildShort, cacheHitRate, duration, fps, gb, num1, percent, sessionWhen } from "./format"
import { useShare } from "./share-store"

/**
 * The project's recent play sessions, newest first, each with its own report, after the sum of
 * every session kept on this PC. Everything here was measured on this PC and is kept on it; a
 * ROME VI build's sessions also go to the community benchmark unless the player turned sharing
 * off (Settings › Privacy), and any one can be shared from its report.
 */
export function SessionReports({ project }: { project: Project }) {
  const t = useT()
  // The launcher keeps them newest last; the newest is shown first.
  const sessions = [...project.sessions].reverse()
  return (
    <section className="space-y-3">
      <div className="px-1">
        <h3 className="text-body font-semibold text-fg">{t("bench.report.title")}</h3>
        <p className="mt-0.5 max-w-[72ch] text-secondary text-fg-3">{t("bench.report.intro")}</p>
      </div>
      <MySessions project={project} />
      {sessions.length === 0 ? (
        <p className="rounded-lg border border-line bg-fill-1 px-4 py-3 text-body text-fg-3">{t("bench.report.empty")}</p>
      ) : (
        <>
          <BuildComparison sessions={sessions} />
          <ul className="space-y-2">
            {sessions.map((s, i) => (
              <li key={s.at}>
                <SessionCard project={project} session={s} open={i === 0} />
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  )
}

function ExitMark({ exit }: { exit: SessionRecord["exit"] }) {
  const t = useT()
  return (
    <span className={cn("inline-flex items-center gap-1.5", exit === "crash" ? "text-bad" : "text-fg-3")}>
      {exit === "crash" && <AlertTriangle className="size-3.5" aria-hidden />}
      {t(`bench.report.exit.${exit}`)}
    </span>
  )
}

function SessionCard({ project, session: s, open: initiallyOpen }: { project: Project; session: SessionRecord; open: boolean }) {
  const t = useT()
  const rtl = isRtl(useLocale())
  const [open, setOpen] = useState(initiallyOpen)
  const share = useShare((x) => x.open)
  const build = s.b ? buildShort(s.b) : null
  return (
    <article className="rounded-lg border border-line bg-fill-1">
      <header className="flex flex-wrap items-center gap-x-4 gap-y-1 px-4 pt-3">
        <h4 className="text-body font-medium text-fg">{sessionWhen(s.at)}</h4>
        <p className="flex flex-wrap items-center gap-x-3 text-caption text-fg-3">
          {build ? (
            rtl ? (
              <span className="tabular-nums">
                <Trans k="bench.report.build" values={{ build: <span className="font-mono" dir="ltr">{build}</span> }} />
              </span>
            ) : (
              <span className="font-mono tabular-nums">{t("bench.report.build", { build })}</span>
            )
          ) : (
            <Tooltip label={<span className="block max-w-64">{t("bench.report.shareNoBuild")}</span>}>
              <span tabIndex={0} className="cursor-help underline decoration-dotted decoration-fg-4 underline-offset-2">
                {t("bench.report.buildUnknown")}
              </span>
            </Tooltip>
          )}
          <span className="tabular-nums">{duration(s.len)}</span>
          <ExitMark exit={s.exit} />
        </p>
        {s.b && (
          <Button size="sm" variant="ghost" className="ms-auto -me-2" onClick={() => share({ repo: project.repo, at: s.at })}>
            <Share2 /> {t("bench.report.share")}
          </Button>
        )}
      </header>
      <div className="px-4 pt-2 pb-3">
        {s.fps ? <FpsSummary fps={s.fps} /> : <p className="text-secondary text-fg-3">{t("bench.report.fps.notMeasured")}</p>}
      </div>
      {open && <Details session={s} />}
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex w-full cursor-pointer items-center gap-1.5 border-t border-line px-4 py-2 text-caption font-medium text-fg-3 transition-colors hover:text-fg"
      >
        <ChevronDown className={cn("size-3.5 transition-transform duration-150", open && "rotate-180")} aria-hidden />
        {open ? t("bench.report.less") : t("bench.report.more")}
      </button>
    </article>
  )
}

/** The band shares as one bar: brighter for faster, red for freezes. */
const BAND_FILL = ["bg-fg/80", "bg-fg/55", "bg-fg/35", "bg-warn/60", "bg-warn/85", "bg-bad"]

function FpsSummary({ fps: f }: { fps: NonNullable<SessionRecord["fps"]> }) {
  const t = useT()
  const all = [
    ["avg", f.avg],
    ["med", f.med],
    ["p5", f.p5],
    ["p1", f.p1],
  ] as const
  // With too few readings every figure is the same number; show it once.
  const stats = all.every(([, v]) => fps(v) === fps(f.avg)) ? all.slice(0, 1) : all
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
          {f.bands.map((share, i) => (share > 0 ? <span key={i} className={BAND_FILL[i]} style={{ width: `${share}%` }} /> : null))}
        </div>
        <ul className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-caption text-fg-3">
          {BANDS.map((band, i) =>
            f.bands[i] > 0 ? (
              <li key={band} className="flex items-center gap-1.5">
                <span className={cn("size-2 rounded-full", BAND_FILL[i])} aria-hidden />
                {t(`bench.report.fps.band.${band}`)} <span className="text-fg-2 tabular-nums">{t("bench.unit.percent", { value: formatNumber(f.bands[i]) })}</span>
              </li>
            ) : null,
          )}
        </ul>
        <p className="mt-2 text-caption text-fg-4">
          {t("bench.report.fps.readings", { count: f.n })} · {t("bench.report.fps.lowsNote")}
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

const count = (n: number | null) => (n == null ? null : formatNumber(n))

function Details({ session: s }: { session: SessionRecord }) {
  const t = useT()
  const hit = cacheHitRate(s)
  const tel = s.tel ?? { rv: null, ttff: null, shp: null, pmade: null, ploaded: null, prej: null, prefused: null, mguard: null, devrm: null, dips: null }
  const told = Object.values(tel).some((v) => v != null)
  // The trouble counters: a row each only when it counted something, one line when all were clean.
  const trouble = [tel.prefused, tel.prej, tel.mguard, tel.devrm]
  const clean = trouble.some((n) => n != null) && trouble.every((n) => !n)
  const nonzero = (n: number | null) => (n ? formatNumber(n) : null)
  const kp = s.diag?.kp ?? []
  const fix = s.diag?.fix ?? []
  return (
    <div className="grid gap-x-10 gap-y-5 border-t border-line px-4 py-4 md:grid-cols-[repeat(3,minmax(0,20rem))]">
      <section>
        <h5 className="text-caption font-medium text-fg-3">{t("bench.report.memory.title")}</h5>
        <dl className="mt-1">
          <Fact label={t("bench.report.memory.ram")} value={s.mem.ram == null ? null : gb(s.mem.ram)} />
          <Fact label={t("bench.report.memory.vram")} note={t("bench.report.memory.vramNote")} value={s.mem.vram ? gb(s.mem.vram) : null} />
          <Fact
            label={t("bench.report.memory.limit")}
            value={s.mem.vlim == null ? null : s.mem.vlim ? t("bench.unit.yes") : t("bench.unit.no")}
            tone={s.mem.vlim ? "warn" : undefined}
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
          {kp.length ? (
            <div>
              <p className="text-fg-2">{t("bench.report.diag.kp")}</p>
              <ul className="mt-1 flex flex-wrap gap-1.5">
                {kp.map((id) => (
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
            {s.diag?.agi && <Fact label={t("bench.report.diag.agi")} value={s.diag.agi} />}
          </dl>
          {s.diag?.sw != null && <p className="text-caption text-fg-4">{t("bench.report.diag.switches", { count: s.diag.sw })}</p>}
        </div>
      </section>
    </div>
  )
}

/**
 * The newest session against the last one on another build, when the build changed: the
 * same measures side by side, so an update's effect on this PC reads at a glance.
 */
function BuildComparison({ sessions }: { sessions: SessionRecord[] }) {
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
    { label: t("bench.report.memory.ram"), a: before.mem.ram == null ? null : gb(before.mem.ram), b: now.mem.ram == null ? null : gb(now.mem.ram) },
    { label: t("bench.report.memory.vram"), a: before.mem.vram == null ? null : gb(before.mem.vram), b: now.mem.vram == null ? null : gb(now.mem.vram) },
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
          {rows.map((r) => (
            <tr key={r.label}>
              <td className="py-1.5 text-fg-2">{r.label}</td>
              <td className="py-1.5 text-right text-fg-3 tabular-nums">{r.a ?? t("bench.unit.unknown")}</td>
              <td className="py-1.5 text-right font-medium text-fg tabular-nums">{r.b ?? t("bench.unit.unknown")}</td>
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

/** Every session of the build kept on this PC (src-tauri/src/bench.rs `mine`), summed up; read again after each session. */
function MySessions({ project }: { project: Project }) {
  const t = useT()
  const [mine, setMine] = useState<BenchMine | null>(null)
  const latest = project.sessions.at(-1)?.at ?? 0
  useEffect(() => {
    void run(getBenchMine(project.repo)).then((found) => found && setMine(found))
  }, [project.repo, latest])
  if (!mine || mine.sessions === 0) return null
  const figures: { label: string; value: string; note?: string }[] = []
  if (mine.fps_med != null)
    figures.push({
      label: t("bench.mine.median"),
      value: fps(mine.fps_med),
      note: mine.fps_worst != null && mine.fps_best != null && mine.measured > 1 ? t("bench.mine.range", { worst: num1(mine.fps_worst), best: num1(mine.fps_best) }) : undefined,
    })
  if (mine.fps_low != null) figures.push({ label: t("bench.mine.low"), value: fps(mine.fps_low) })
  if (mine.ram_peak != null) figures.push({ label: t("bench.mine.ram"), value: gb(mine.ram_peak) })
  if (mine.vram_peak != null) figures.push({ label: t("bench.mine.vram"), value: gb(mine.vram_peak) })
  figures.push({ label: t("bench.mine.crashes"), value: formatNumber(mine.crashes) })
  figures.push({ label: t("bench.mine.shared"), value: t("bench.mine.sharedOf", { shared: formatNumber(mine.shared), count: formatNumber(mine.sessions) }) })
  return (
    <div className="rounded-lg border border-line bg-fill-1 px-4 py-3.5">
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <h4 className="text-body font-medium text-fg">{t("bench.mine.title")}</h4>
        <p className="text-caption text-fg-3 tabular-nums">
          {t("bench.mine.sessions", { count: mine.sessions })} · {t("bench.mine.played", { time: duration(mine.played) })}
          {mine.first != null && <> · {t("bench.mine.since", { when: sessionWhen(mine.first) })}</>}
        </p>
      </div>
      <dl className="mt-3 grid grid-cols-2 gap-x-6 gap-y-3 sm:grid-cols-3">
        {figures.map((f) => (
          <div key={f.label} className="min-w-0">
            <dt className="text-caption text-fg-3">{f.label}</dt>
            <dd className="text-body font-medium text-fg tabular-nums">{f.value}</dd>
            {f.note && <dd className="text-caption text-fg-4 tabular-nums">{f.note}</dd>}
          </div>
        ))}
      </dl>
      <p className="mt-3 text-caption text-fg-4">{t("bench.mine.intro")}</p>
    </div>
  )
}
