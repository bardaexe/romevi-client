import { useEffect, useState } from "react"
import { Select } from "@/components/ui/select"
import { formatNumber, useT } from "@/i18n"
import { run, useStore } from "@/lib/store"
import type { BenchBucket, CommunityView, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { buildShort, duration, fps, gb, num1, percent } from "./format"

/** How often the panel asks again while a newer aggregate downloads. */
const POLL_MS = 4000

/**
 * "Players with a card like yours": the shared results for the player's GPU class (or its
 * tier) and the configuration they last played, per build. The numbers come from players'
 * launchers through the public benchmark; nothing is sent from here.
 */
export function CommunityPanel({ project: p }: { project: Project }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const [view, setView] = useState<CommunityView | null>(null)
  const [picked, setPicked] = useState<string | null>(null)
  const lastBuild = p.sessions.at(-1)?.b ?? ""

  useEffect(() => {
    let live = true
    let timer: ReturnType<typeof setTimeout> | undefined
    let tries = 0
    const ask = () =>
      void run<CommunityView>({ type: "bench_community", repo: p.repo }).then((v) => {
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

  return (
    <section className="space-y-2">
      <h3 className="px-1 text-body font-semibold text-fg">{t("bench.community.title")}</h3>
      <div className="overflow-hidden rounded-lg border border-line bg-fill-1">
        {!view ? (
          <div className="space-y-2 px-4 py-3" aria-busy aria-label={t("bench.community.loading")}>
            <div className="h-4 w-3/5 animate-pulse rounded-xs bg-fill-3" />
            <div className="h-3 w-4/5 animate-pulse rounded-xs bg-fill-2" />
          </div>
        ) : view.status === "missing" ? (
          <p className="px-4 py-3 text-secondary text-fg-3">{view.fetching ? t("bench.community.loading") : t("bench.community.missing")}</p>
        ) : classes.length === 0 ? (
          <p className="px-4 py-3 text-secondary text-fg-3">{t("bench.community.noBuckets")}</p>
        ) : (
          <>
            <div className="flex items-center justify-between gap-3 border-b border-line px-4 py-2.5">
              <p className="min-w-0 truncate text-caption text-fg-3">
                {view.your_class ? t("bench.community.yourClass", { gpu: view.your_class }) : t("bench.community.noCard")}
              </p>
              {classes.length > 1 && (
                <Select
                  label={t("bench.community.otherClasses")}
                  className="h-7 min-w-0 max-w-44 shrink-0 text-caption"
                  value={shown?.gpu ?? ""}
                  placeholder={t("bench.community.otherClasses")}
                  options={classes.map((c) => ({ value: c.gpu, label: c.gpu }))}
                  onChange={setPicked}
                />
              )}
            </div>
            {shown ? (
              <ClassBody rows={shown.rows} gpu={shown.gpu} view={view} tier={shown === yours && view.matched === "tier"} screenshot={screenshot} />
            ) : (
              <p className="px-4 py-3 text-secondary text-fg-3">{t("bench.community.noBuckets")}</p>
            )}
          </>
        )}
      </div>
      {view?.status === "ready" && classes.length > 0 && (
        <p className="px-1 text-caption text-fg-4">
          {t("bench.community.trackerNote")} {t("bench.community.readingsNote")}
          {view.generated && <> {t("bench.community.updated", { date: view.generated })}</>}
        </p>
      )}
    </section>
  )
}

function LevelBadge({ bucket: b }: { bucket: BenchBucket }) {
  const t = useT()
  const label = b.level === "full" ? t("bench.community.level.full") : b.level === "early" ? t("bench.community.level.early", { count: b.n }) : t("bench.community.level.none")
  return (
    <span
      className={cn(
        "shrink-0 rounded-sm px-1.5 py-0.5 text-caption font-medium",
        b.level === "full" ? "bg-ok/12 text-ok" : b.level === "early" ? "bg-warn/12 text-warn" : "bg-fill-3 text-fg-3",
      )}
    >
      {label}
    </span>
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

function Stat({ label, value, note }: { label: string; value: string | null; note?: string | null }) {
  const t = useT()
  return (
    <div className="flex items-baseline justify-between gap-4 py-1">
      <dt className="min-w-0 text-secondary text-fg-2">
        {label}
        {note && <span className="block text-caption text-fg-4">{note}</span>}
      </dt>
      <dd className={cn("shrink-0 text-secondary tabular-nums", value == null ? "text-fg-4" : "text-fg")}>{value ?? t("bench.unit.unknown")}</dd>
    </div>
  )
}

function ClassBody({ rows, gpu, view, tier, screenshot }: { rows: BenchBucket[]; gpu: string; view: CommunityView; tier: boolean; screenshot: boolean }) {
  const t = useT()
  // The installed build's bucket when it has numbers, else the build with the most players.
  const withData = rows.filter((r) => r.level !== "none")
  const main = rows.find((r) => r.yours && r.level !== "none") ?? withData[0] ?? rows[0]
  const f = main.fps
  return (
    <div className="px-4 py-3">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          {gpu !== view.your_class && <p className="text-body font-medium text-fg">{gpu}</p>}
          <p className="text-caption text-fg-3">{levelNote(main, view.threshold, t)}</p>
        </div>
        <LevelBadge bucket={main} />
      </div>
      {tier && <p className="mt-1 text-caption text-fg-3">{t("bench.community.tierNote")}</p>}

      {main.level !== "none" && (
        <>
          {f && (
            <div className="mt-3">
              <p className="text-caption text-fg-3">{t("bench.community.median")}</p>
              <p className="font-display text-section font-semibold text-fg tabular-nums">{fps(f.med)}</p>
              <p className="text-caption text-fg-3 tabular-nums">{t("bench.community.iqr", { low: num1(f.iqr[0]), high: num1(f.iqr[1]) })}</p>
            </div>
          )}
          <dl className="mt-2 divide-y divide-line">
            <Stat label={t("bench.community.p1")} value={f ? fps(f.p1) : null} />
            <Stat
              label={t("bench.community.crashes")}
              value={main.crashes_per_hour == null ? null : formatNumber(main.crashes_per_hour, { maximumFractionDigits: 2 })}
              note={main.hours == null ? null : t("bench.community.hours", { count: Math.round(main.hours) })}
            />
            <Stat label={t("bench.community.ram")} value={main.mem?.ram_med == null ? null : gb(main.mem.ram_med)} />
            <Stat
              label={t("bench.community.vram")}
              value={main.mem?.vram_med == null ? null : gb(main.mem.vram_med)}
              note={main.mem?.vram_limit_share ? t("bench.community.vramLimit", { value: formatNumber(Math.round(main.mem.vram_limit_share * 100)) }) : null}
            />
            <Stat label={t("bench.community.ttff")} value={main.tel?.ttff_med == null ? null : duration(main.tel.ttff_med)} />
            <Stat label={t("bench.community.pcache")} value={main.tel?.pcache_hit_med == null ? null : percent(main.tel.pcache_hit_med)} />
          </dl>
        </>
      )}

      <p className="mt-3 text-caption text-fg-3">{t("bench.community.cfg", { cfg: cfgText(main, t) })}</p>
      {!screenshot && (
        <>
          <p className="mt-2 text-caption text-fg-3">
            {t("bench.community.commits")}:{" "}
            {rows.map((r, i) => (
              <span key={r.build}>
                {i > 0 && ", "}
                <span className="font-mono text-fg-2">{buildShort(r.build)}</span>
                {r.yours && <span className="text-accent-fg"> ({t("bench.community.yourBuild")})</span>}
              </span>
            ))}
          </p>
          {!main.yours && main.level !== "none" && <p className="mt-1 text-caption text-fg-3">{t("bench.community.notYourBuild", { build: buildShort(main.build) ?? "" })}</p>}
          {withData.length >= 2 && <BuildVsBuild rows={withData} />}
        </>
      )}
    </div>
  )
}

/** The same card class on each build with numbers, side by side. */
function BuildVsBuild({ rows }: { rows: BenchBucket[] }) {
  const t = useT()
  return (
    <div className="mt-3">
      <p className="text-caption font-medium text-fg-3">{t("bench.community.compare")}</p>
      <table className="mt-1 w-full text-caption">
        <thead>
          <tr className="text-left text-fg-4">
            <th className="py-1 font-normal">{t("bench.community.build")}</th>
            <th className="py-1 text-right font-normal">{t("bench.community.players")}</th>
            <th className="py-1 text-right font-normal">{t("bench.report.fps.med")}</th>
            <th className="py-1 text-right font-normal">{t("bench.report.fps.p1")}</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-line">
          {rows.map((r) => (
            <tr key={r.build} className={r.yours ? "text-fg" : "text-fg-2"}>
              <td className="py-1 font-mono">{buildShort(r.build)}</td>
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
