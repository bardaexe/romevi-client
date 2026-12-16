// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { BadgeCheck } from "lucide-react"
import { openLink } from "@/api/links"
import { ProjectAvatar } from "@/components/art/project-avatar"
import { Tooltip } from "@/components/ui/tooltip"
import { buildSystem, otherSystem, ScoreDelta, shortGpu, systemName } from "@/features/project/activity-feed"
import { useT } from "@/i18n"
import { fps } from "@/lib/format"
import { leadSentence } from "@/lib/lead-sentence"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { useAlias } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { useFpsConfidence, usePcFit } from "./build-badges"

/** The build's name, who made it, and its first sentence: what the player reads first. */
export function Identity({ project: p }: { project: Project }) {
  const t = useT()
  const alias = useAlias()(p)
  const screenshot = useStore((s) => s.screenshot)
  const lead = screenshot ? null : leadSentence(p.summary)
  const platform = useStore((s) => s.snap?.brand.platform)
  const mine = buildSystem(platform)
  const a = p.listing.activity
  // Who made it, as actiVIty names them (no names in screenshots), and the system it is made for
  // when it isn't the player's: said plainly, nothing is blocked.
  const author = screenshot ? null : a?.author?.trim() || null
  const other = otherSystem(a, platform)
  return (
    <div className="mt-[24px]">
      <div className="flex items-center gap-[14px]">
        <ProjectAvatar project={p} owner={alias.owner} size={48} className="shadow-[0_8px_20px_rgb(0_0_0/0.45)]" />
        <h1 className="min-w-0 truncate font-display text-[40px] leading-[46px] font-bold tracking-[-0.03em] text-white [text-shadow:0_2px_20px_rgb(20_10_35/0.55)]">{alias.name}</h1>
        {p.verified && (
          <Tooltip label={t("library.hero.verifiedBy")}>
            <BadgeCheck aria-label={t("library.hero.verified")} tabIndex={0} className="size-6 shrink-0 text-accent-art outline-none" />
          </Tooltip>
        )}
      </div>
      {(author || other) && (
        <p className="mt-[8px] flex flex-wrap items-center gap-x-[10px] text-[14px] leading-5 text-white/60 [text-shadow:0_1px_8px_rgb(20_10_35/0.6)]">
          {author && <span dir="auto">{t("library.activitySite.by", { author })}</span>}
          {author && other && <span aria-hidden className="text-white/30">·</span>}
          {other && mine && (
            <Tooltip label={t("library.activitySite.madeForTip", { system: systemName(other), yours: systemName(mine) })}>
              <span tabIndex={0} className="cursor-default rounded-xs font-semibold text-white/90 outline-none">{t("library.activitySite.madeFor", { system: systemName(other) })}</span>
            </Tooltip>
          )}
        </p>
      )}
      {lead && (
        <p
          className="mt-[14px] max-w-[460px] text-[15px] leading-[22px] text-pretty text-white/80 opacity-[calc(1-var(--squish,0)*2.2)] [text-shadow:0_1px_10px_rgb(20_10_35/0.7)]"
          data-selectable
          dir="auto"
        >
          {lead}
        </p>
      )}
    </div>
  )
}

/**
 * At most three figures in one type: the frame rate (the player's own when measured here), the
 * actiVIty score, and how the build fits this PC. Accuracy, where it was measured and how far it
 * can be trusted are in the fps figure's tooltip; only what is known shows.
 */
export function Stats({ project: p }: { project: Project }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const pcFit = usePcFit(p)
  const confidence = useFpsConfidence(p)
  const f = fps(p)
  const a = p.listing.activity
  // actiVIty's numbers link back to the build's page there (its terms); not in screenshots.
  const url = !screenshot && a ? p.listing.url : null
  const open = url ? () => openLink(url) : undefined
  const stats: { id: string; value: React.ReactNode; label: string; tip?: React.ReactNode; onClick?: () => void }[] = []
  const accuracy = p.render != null && (p.render > 0 || f != null) ? `${t("library.hero.accuracy")}: ${Math.round(p.render * 100)}%` : null
  if (p.personal_fps != null)
    stats.push({
      id: "personal",
      value: `${p.personal_fps.toFixed(1)} fps`,
      label: t("library.hero.personalFps"),
      tip: statTip([f != null && `${t("library.hero.average")}: ${f} fps`, accuracy, confidence]),
    })
  else if (f != null) {
    // Where the figure was measured, when actiVIty says: the card, and whether it was its reference PC.
    const gpu = a?.bench_gpu?.trim() || null
    const card = gpu && shortGpu(gpu)
    const where = a?.reference_rig
      ? gpu
        ? t("library.activitySite.measuredRef", { gpu })
        : t("library.activitySite.referencePcOnly")
      : gpu && t("library.activitySite.measuredWith", { gpu })
    stats.push({
      id: "fps",
      value: `${f} fps`,
      label: card
        ? t(a?.reference_rig ? "library.activitySite.fpsOnRef" : "library.activitySite.fpsOn", { gpu: card })
        : a?.reference_rig
          ? t("library.activitySite.fpsRef")
          : t("library.hero.average"),
      tip: statTip([where, accuracy, confidence, where && open && t("library.activitySite.open")]),
      onClick: where ? open : undefined,
    })
  }
  if (a?.score != null)
    stats.push({
      id: "score",
      value: (
        <span className="inline-flex items-baseline gap-[8px]">
          <span>
            {Math.round(a.score)}
            <span className="text-[14px] font-medium text-white/55">/100</span>
          </span>
          <ScoreDelta delta={a.score_delta} className="text-[12.5px] font-medium tracking-normal text-white/60" />
        </span>
      ),
      label: t("library.activitySite.scoreStat"),
      tip: statTip([a.status, open && t("library.activitySite.open")]),
      onClick: open,
    })
  if (pcFit)
    stats.push({
      id: "fit",
      value: (
        <span>
          {pcFit.value}
          <span className="text-[14px] font-medium text-white/55">/100</span>
        </span>
      ),
      label: pcFit.label,
      tip: statTip(pcFit.tip),
    })
  if (!stats.length) return null
  // Every figure has its divider before it, pulled out past the clipped edge: when the row wraps,
  // each line starts without one.
  return (
    <div className="mt-[28px] overflow-x-clip">
      <dl className="-ms-[23px] flex flex-wrap items-stretch gap-y-3 [text-shadow:0_1px_10px_rgb(20_10_35/0.6)]">
        {stats.map((s, i) => {
          const hasTip = !!s.tip
          const value = <span dir="ltr">{s.value}</span>
          const body = (
            <div
              className={cn(
                "group relative flex flex-col-reverse border-s border-white/20 ps-[22px]",
                i < stats.length - 1 && "pe-[22px]",
                hasTip && !s.onClick && "cursor-help rounded-xs",
              )}
              tabIndex={hasTip && !s.onClick ? 0 : undefined}
            >
              <dt className={cn("mt-[2px] max-w-[280px] truncate text-[12.5px] leading-4 text-white/60", s.onClick && "transition-colors duration-150 group-hover:text-white/85")}>{s.label}</dt>
              <dd className="font-display text-[20px] leading-[24px] font-semibold tracking-[-0.01em] text-white tabular-nums">
                {s.onClick ? (
                  <Tooltip label={s.tip}>
                    {/* The whole figure is the link: the button's ::after covers its label too. */}
                    <button type="button" onClick={s.onClick} className="cursor-pointer rounded-xs outline-none after:absolute after:inset-0 after:content-[''] focus-visible:shadow-[0_0_0_2px_var(--color-focus)]">
                      {value}
                    </button>
                  </Tooltip>
                ) : (
                  value
                )}
              </dd>
            </div>
          )
          return hasTip && !s.onClick ? <Tooltip key={s.id} label={s.tip}>{body}</Tooltip> : <div key={s.id} className="contents">{body}</div>
        })}
      </dl>
    </div>
  )
}

/** A stat's tooltip, a line or two of plain text; undefined when there is nothing to say. */
function statTip(lines: (string | null | undefined | false)[]): React.ReactNode | undefined {
  const shown = lines.filter((l): l is string => !!l)
  return shown.length ? shown.map((l, i) => <span key={i} className="block">{l}</span>) : undefined
}
