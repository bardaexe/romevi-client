// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useState } from "react"
import { getBenchCommunity } from "@/api/bench"
import { Select } from "@/components/ui/select"
import { formatNumber, useT } from "@/i18n"
import type { BenchBucket, CommunityView, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"
import { buildShort, duration, fps, gb, num1, percent } from "./format"

/** How often the panel asks again while a newer aggregate downloads. */
const POLL_MS = 4000

type BenchClass = CommunityView["classes"][number]

export type Community = {
  view: CommunityView | null
  classes: BenchClass[]
  /** The card class shown: the one picked, else the player's own. */
  shown: BenchClass | null
  /** Whether the shown class is the player's tier rather than their exact card. */
  tier: boolean
  pick: (gpu: string) => void
}

/**
 * "Players with a card like yours": the shared results for the player's GPU class (or its
 * tier) and the configuration they last played, per build. The numbers come from players'
 * launchers through the public benchmark; nothing is sent from here.
 */
export function useCommunity(p: Project): Community {
  const [view, setView] = useState<CommunityView | null>(null)
  const [picked, setPicked] = useState<string | null>(null)
  const lastBuild = p.sessions.at(-1)?.b ?? ""

  useEffect(() => {
    let live = true
    let timer: ReturnType<typeof setTimeout> | undefined
    let tries = 0
    const ask = () =>
      void run(getBenchCommunity(p.repo)).then((v) => {
        if (!live || !v) return
        setView(v)
        if (v.fetching && tries++ < 8) timer = setTimeout(ask, POLL_MS)
      })
    ask()
    return () => {
      live = false
      clearTimeout(timer)
    }
  }, [p.repo, p.built, lastBuild])
  useEffect(() => setPicked(null), [p.repo])

  const classes = view?.classes ?? []
  const yours = view?.yours != null ? classes[view.yours] : null
  const shown = (picked && classes.find((c) => c.gpu === picked)) || yours || null
  return { view, classes, shown, tier: !!shown && shown === yours && view?.matched === "tier", pick: setPicked }
}

/** The installed build's bucket when it has numbers, else the build with the most players. */
function mainBucket(rows: BenchBucket[]) {
  const withData = rows.filter((r) => r.level !== "none")
  return { withData, main: rows.find((r) => r.yours && r.level !== "none") ?? withData[0] ?? rows[0] }
}

/** The other card classes, for the panel's header. */
export function ClassPicker({ c }: { c: Community }) {
  const t = useT()
  if (c.classes.length < 2) return null
  return (
    <Select
      label={t("bench.community.otherClasses")}
      className="h-7 min-w-0 max-w-48 shrink-0 text-caption"
      value={c.shown?.gpu ?? ""}
      placeholder={t("bench.community.otherClasses")}
      options={c.classes.map((k) => ({ value: k.gpu, label: k.gpu }))}
      onChange={c.pick}
    />
  )
}

function Level({ bucket: b }: { bucket: BenchBucket }) {
  const t = useT()
  const label = b.level === "full" ? t("bench.community.level.full") : b.level === "early" ? t("bench.community.level.early", { count: b.n }) : t("bench.community.level.none")
  return <span className={cn("shrink-0 text-caption", b.level === "full" ? "text-ok" : b.level === "early" ? "text-warn" : "text-fg-3")}>{label}</span>
}

/** One headline number: its value, with a short label under it (so values line up when a label wraps). */
function Tile({ label, value }: { label: string; value: string | null }) {
  const t = useT()
  return (
    <div className="min-w-0">
      <p className={cn("text-body font-semibold tabular-nums", value == null ? "text-fg-4" : "text-fg")}>{value ?? t("bench.unit.unknown")}</p>
      <p className="mt-0.5 text-caption leading-snug text-fg-3">{label}</p>
    </div>
  )
}

/**
 * A row of the Details lists: label and value on one line, an optional note under them. The
 * same row for the PC's checks and the players' figures, so the two lists read alike.
 */
export function DetailRow({ label, value, note }: { label: string; value: string | null; note?: React.ReactNode }) {
  const t = useT()
  return (
    <div className="py-2.5">
      <div className="flex items-baseline justify-between gap-4">
        <dt className="shrink-0 text-secondary text-fg-2">{label}</dt>
        <dd className={cn("min-w-0 truncate text-right text-secondary tabular-nums", value == null ? "text-fg-4" : "text-fg")} title={value ?? undefined}>
          {value ?? t("bench.unit.unknown")}
        </dd>
      </div>
      {note && <p className="mt-0.5 text-caption leading-relaxed text-fg-3">{note}</p>}
    </div>
  )
}

/** A titled part of Details: a small heading, an optional lead line, then rows. */
export function DetailSection({ title, lead, children }: { title: string; lead?: React.ReactNode; children: React.ReactNode }) {
  return (
    <section>
      <h4 className="text-caption font-semibold text-fg">{title}</h4>
      {lead && <p className="mt-1 text-caption leading-relaxed text-fg-3">{lead}</p>}
      <dl className="mt-1.5 divide-y divide-line">{children}</dl>
    </section>
  )
}

/** The shown class's bucket with numbers (the installed build's, else the busiest), or null. */
export function communityMain(c: Community): BenchBucket | null {
  if (!c.view || c.view.status === "missing" || !c.shown) return null
  const { main } = mainBucket(c.shown.rows)
  return main && main.level !== "none" ? main : null
}

/** How much the players' numbers count: "Early data, 2 players". */
export function CommunityLevel({ c }: { c: Community }) {
  const main = c.shown ? mainBucket(c.shown.rows).main : null
  return main ? <Level bucket={main} /> : null
}

/** Other players' numbers at a glance: three figures beside the frame rate the verdict gives. */
export function CommunityNumbers({ c }: { c: Community }) {
  const t = useT()
  const main = communityMain(c)
  if (!main) return null
  const f = main.fps
  return (
    <div className="grid grid-cols-3 gap-4">
      <Tile label={t("bench.report.fps.p1")} value={f ? fps(f.p1) : null} />
      <Tile label={t("bench.community.crashes")} value={main.crashes_per_hour == null ? null : formatNumber(main.crashes_per_hour, { maximumFractionDigits: 1 })} />
      <Tile label={t("bench.report.memory.title")} value={main.mem?.vram_med == null ? null : gb(main.mem.vram_med)} />
    </div>
  )
}

function levelNote(b: BenchBucket, th: CommunityView["threshold"], t: ReturnType<typeof useT>) {
  const players = formatNumber(b.n)
  if (b.level === "full") return t("bench.community.levelNote.full", { players, pcs: formatNumber(b.pcs) })
  if (b.level === "early") return t("bench.community.levelNote.early", { early: formatNumber(th.early), accounts: formatNumber(th.accounts), pcs: formatNumber(th.pcs) })
  return t("bench.community.levelNote.none", { players, accounts: formatNumber(th.accounts) })
}

/** The bucket's configuration in words: what it was measured with. */
function cfgText(b: BenchBucket, t: ReturnType<typeof useT>) {
  const parts: string[] = []
  if (b.cfg.rt) parts.push(t("bench.community.cfgRt"))
  // No upscaler switch from the launcher means not known (the build or its menu decides), not off.
  parts.push(b.cfg.up == null ? t("bench.community.cfgUpUnknown") : b.cfg.up === "off" ? t("bench.community.cfgNative") : b.cfg.up)
  if (b.cfg.fg) parts.push(t("bench.community.cfgFg"))
  if (b.cfg.run) parts.push(b.cfg.run)
  return parts.join(", ")
}

/** The players' part of Details: how much data there is, the figures, and what they were measured on. */
export function CommunityDetails({ c }: { c: Community }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const { view, shown } = c
  if (!view || !shown) return null
  const { withData, main } = mainBucket(shown.rows)
  const f = main.fps
  const hasNumbers = main.level !== "none"
  const lead = (
    <>
      {levelNote(main, view.threshold, t)}
      {c.tier && <> {t("bench.community.tierNote")}</>}
    </>
  )
  return (
    <DetailSection title={t("bench.community.title")} lead={lead}>
      {hasNumbers && (
        <>
          <DetailRow
            label={t("bench.community.median")}
            value={f ? fps(f.med) : null}
            note={f ? t("bench.community.iqr", { low: num1(f.iqr[0]), high: num1(f.iqr[1]) }) : null}
          />
          <DetailRow label={t("bench.report.fps.p1")} value={f ? fps(f.p1) : null} />
          <DetailRow
            label={t("bench.community.crashes")}
            value={main.crashes_per_hour == null ? null : formatNumber(main.crashes_per_hour, { maximumFractionDigits: 2 })}
            note={main.hours == null || main.hours < 1 ? null : t("bench.community.hours", { count: Math.round(main.hours) })}
          />
          <DetailRow label={t("bench.community.ram")} value={main.mem?.ram_med == null ? null : gb(main.mem.ram_med)} />
          <DetailRow
            label={t("bench.community.vram")}
            value={main.mem?.vram_med == null ? null : gb(main.mem.vram_med)}
            note={main.mem?.vram_limit_share ? t("bench.community.vramLimit", { value: formatNumber(Math.round(main.mem.vram_limit_share * 100)) }) : null}
          />
          <DetailRow label={t("bench.community.ttff")} value={main.tel?.ttff_med == null ? null : duration(main.tel.ttff_med)} />
          <DetailRow label={t("bench.community.pcache")} value={main.tel?.pcache_hit_med == null ? null : percent(main.tel.pcache_hit_med)} />
        </>
      )}
      <div className="space-y-2 py-2.5 text-caption text-fg-3">
        <p>{t("bench.community.cfg", { cfg: cfgText(main, t) })}</p>
        {!screenshot && (
          <>
            <div>
              <p>{t("bench.community.commits")}</p>
              <p className="mt-1 flex flex-wrap gap-x-3 gap-y-1">
                {shown.rows.map((r) => (
                  <span key={r.build} className="whitespace-nowrap">
                    <span className="font-mono text-fg-2">{r.version ?? buildShort(r.build)}</span>
                    {r.yours && <span className="text-accent-fg"> ({t("bench.community.yourBuild")})</span>}
                  </span>
                ))}
              </p>
            </div>
            {!main.yours && hasNumbers && <p className="leading-relaxed">{t("bench.community.notYourBuild", { build: main.version ?? buildShort(main.build) ?? "" })}</p>}
            {withData.length >= 2 && <BuildVsBuild rows={withData} />}
          </>
        )}
      </div>
    </DetailSection>
  )
}

/** The players' fine print, for the foot of Details. */
export function CommunityFinePrint({ c }: { c: Community }) {
  const t = useT()
  if (!c.view || !c.shown) return null
  return (
    <>
      {t("bench.community.trackerNote")} {t("bench.community.readingsNote")}
      {c.view.generated && <> {t("bench.community.updated", { date: c.view.generated })}</>}
    </>
  )
}

/** The same card class on each build with numbers, side by side. */
function BuildVsBuild({ rows }: { rows: BenchBucket[] }) {
  const t = useT()
  return (
    <div className="pt-1">
      <p className="text-caption font-medium text-fg-3">{t("bench.community.compare")}</p>
      <table className="mt-1 w-full text-caption">
        <thead>
          <tr className="text-start text-fg-4">
            <th className="py-1 font-normal">{t("bench.community.build")}</th>
            <th className="py-1 text-right font-normal">{t("bench.community.players")}</th>
            <th className="py-1 text-right font-normal">{t("bench.report.fps.med")}</th>
            <th className="py-1 text-right font-normal">{t("bench.report.fps.p1")}</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-line">
          {rows.map((r) => (
            <tr key={r.build} className={r.yours ? "text-fg" : "text-fg-2"}>
              <td className="py-1 font-mono">{r.version ?? buildShort(r.build)}</td>
              <td className="py-1 text-right tabular-nums">{formatNumber(r.n)}</td>
              <td className="py-1 text-right tabular-nums">{r.fps ? num1(r.fps.med) : "–"}</td>
              <td className="py-1 text-right tabular-nums">{r.fps ? num1(r.fps.p1) : "–"}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}
