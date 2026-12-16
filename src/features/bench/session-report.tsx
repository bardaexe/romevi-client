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
import { buildShort, duration, fps, formatGigabytes, num1, sessionWhen } from "./format"
import { useShare } from "./share-store"
import { BuildComparison } from "./build-comparison"
import { Details, FpsSummary } from "./session-details"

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
            {sessions.map((session, i) => (
              <li key={session.at}>
                <SessionCard project={project} session={session} open={i === 0} />
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  )
}

export function ExitMark({ exit }: { exit: SessionRecord["exit"] }) {
  const t = useT()
  return (
    <span className={cn("inline-flex items-center gap-1.5", exit === "crash" ? "text-bad" : "text-fg-3")}>
      {exit === "crash" && <AlertTriangle className="size-3.5" aria-hidden />}
      {t(`bench.report.exit.${exit}`)}
    </span>
  )
}

function SessionCard({ project, session, open: initiallyOpen }: { project: Project; session: SessionRecord; open: boolean }) {
  const t = useT()
  const rtl = isRtl(useLocale())
  const [open, setOpen] = useState(initiallyOpen)
  const share = useShare((x) => x.open)
  const build = session.b ? buildShort(session.b) : null
  return (
    <article className="rounded-lg border border-line bg-fill-1">
      <header className="flex flex-wrap items-center gap-x-4 gap-y-1 px-4 pt-3">
        <h4 className="text-body font-medium text-fg">{sessionWhen(session.at)}</h4>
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
          <span className="tabular-nums">{duration(session.len)}</span>
          <ExitMark exit={session.exit} />
        </p>
        {session.b && (
          <Button size="sm" variant="ghost" className="ms-auto -me-2" onClick={() => share({ repo: project.repo, at: session.at })}>
            <Share2 /> {t("bench.report.share")}
          </Button>
        )}
      </header>
      <div className="px-4 pt-2 pb-3">
        {session.fps ? <FpsSummary fps={session.fps} /> : <p className="text-secondary text-fg-3">{t("bench.report.fps.notMeasured")}</p>}
      </div>
      {open && <Details session={session} />}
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
  if (mine.ram_peak != null) figures.push({ label: t("bench.mine.ram"), value: formatGigabytes(mine.ram_peak) })
  if (mine.vram_peak != null) figures.push({ label: t("bench.mine.vram"), value: formatGigabytes(mine.vram_peak) })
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
        {figures.map((figure) => (
          <div key={figure.label} className="min-w-0">
            <dt className="text-caption text-fg-3">{figure.label}</dt>
            <dd className="text-body font-medium text-fg tabular-nums">{figure.value}</dd>
            {figure.note && <dd className="text-caption text-fg-4 tabular-nums">{figure.note}</dd>}
          </div>
        ))}
      </dl>
      <p className="mt-3 text-caption text-fg-4">{t("bench.mine.intro")}</p>
    </div>
  )
}
