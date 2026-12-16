// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { ArrowUpRight, ExternalLink } from "lucide-react"
import { useEffect, useState } from "react"
import { buildActivityFeed } from "@/api/library"
import { openLink } from "@/api/links"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { formatNumber, intlLocale, t as translate, useT } from "@/i18n"
import type { ActivityEvent, ActivityFeed, ActivityInfo, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { useStore } from "@/state/store"

/** Milliseconds in a second. */
const MS_PER_SECOND = 1000
/** Seconds in a minute. */
const SECONDS_PER_MINUTE = 60
/** Seconds in an hour. */
const SECONDS_PER_HOUR = 3600
/** Seconds in a day. */
const SECONDS_PER_DAY = 86400
/** Seconds in a week. */
const SECONDS_PER_WEEK = 7 * SECONDS_PER_DAY
/** A month and a year as relative times count them: 30 and 365 days. */
const SECONDS_PER_MONTH = 30 * SECONDS_PER_DAY
const SECONDS_PER_YEAR = 365 * SECONDS_PER_DAY
/** Under this many seconds, a time reads "now". */
const JUST_NOW_SECONDS = 45
/** Under this many minutes, a time is said in minutes. */
const MOST_MINUTES = 45
/** Under this many hours, a time is said in hours. */
const MOST_HOURS = 22

/*
 * What actiVIty (activity.wtf) says about a build, on its page: the score with its detail, where
 * the frame rate was measured, the system it is made for, and its newest repository events.
 * actiVIty's terms: wherever its numbers show, they link back to the build's page there.
 */

export type System = "windows" | "macos" | "linux"

/** The system actiVIty names (`os`), as the launcher names them; null for anything else. */
export function buildSystem(os: string | null | undefined): System | null {
  const system = os?.trim().toLowerCase()
  if (!system) return null
  if (system === "windows" || system === "win" || system === "win32" || system === "win64") return "windows"
  if (system === "macos" || system === "mac" || system === "osx" || system === "darwin") return "macos"
  if (system === "linux") return "linux"
  return null
}

/** The system a build is made for when it isn't the player's own (`snapshot.brand.platform`), else null. */
export function otherSystem(info: ActivityInfo | null | undefined, platform: string | null | undefined): System | null {
  const made = buildSystem(info?.os)
  const mine = buildSystem(platform)
  return made && mine && made !== mine ? made : null
}

export const systemName = (system: System) => translate(`library.activitySite.systems.${system}`)

/**
 * A card's name short enough for the hero's stats row: "NVIDIA RTX 5050 Laptop 8 GB" is
 * "RTX 5050 Laptop", "AMD Radeon RX 7800 XT 16 GB" is "RX 7800 XT". The full name is in the tooltip.
 */
export function shortGpu(name: string): string {
  return (
    name
      .replace(/\((R|TM)\)/gi, "")
      .replace(/\b(NVIDIA|GeForce|AMD|Intel)\b/gi, "")
      .replace(/\bRadeon(?=\s+RX\b)/i, "")
      .replace(/\b\d+\s?GB\b/i, "")
      .replace(/\s+/g, " ")
      .trim() || name
  )
}

/**
 * "3 hours ago", "yesterday", in the window's language; null for a time that can't be read.
 * `numeric` "always" says "1 day ago" instead, for a time that is only estimated ("about 1 day ago").
 */
export function relativeTime(iso: string | null | undefined, now = Date.now(), numeric: "auto" | "always" = "auto"): string | null {
  const at = iso ? Date.parse(iso) : NaN
  if (Number.isNaN(at)) return null
  const seconds = (at - now) / MS_PER_SECOND
  const abs = Math.abs(seconds)
  const format = new Intl.RelativeTimeFormat(intlLocale(), { numeric })
  if (abs < JUST_NOW_SECONDS) return format.format(0, "second")
  if (abs < MOST_MINUTES * SECONDS_PER_MINUTE) return format.format(Math.round(seconds / SECONDS_PER_MINUTE), "minute")
  if (abs < MOST_HOURS * SECONDS_PER_HOUR) return format.format(Math.round(seconds / SECONDS_PER_HOUR), "hour")
  if (abs < SECONDS_PER_WEEK) return format.format(Math.round(seconds / SECONDS_PER_DAY), "day")
  if (abs < SECONDS_PER_MONTH) return format.format(Math.round(seconds / SECONDS_PER_WEEK), "week")
  if (abs < SECONDS_PER_YEAR) return format.format(Math.round(seconds / SECONDS_PER_MONTH), "month")
  return format.format(Math.round(seconds / SECONDS_PER_YEAR), "year")
}

/** "▲ 3" / "▼ 2": the score's change, quiet, with its meaning for screen readers. */
export function ScoreDelta({ delta, className }: { delta: number | null; className?: string }) {
  const t = useT()
  if (delta == null || Math.round(delta) === 0) return null
  const size = Math.abs(Math.round(delta))
  return (
    <span className={cn("tabular-nums", className)} aria-label={t(delta > 0 ? "library.activitySite.up" : "library.activitySite.down", { count: size })}>
      <span aria-hidden>{delta > 0 ? "▲" : "▼"}</span> <span aria-hidden>{formatNumber(size)}</span>
    </span>
  )
}

/** "High confidence"; a word actiVIty adds later shows as it writes it. */
function confidenceText(confidence: string | null) {
  if (!confidence) return null
  return confidence === "high" || confidence === "medium" || confidence === "low" ? translate(`library.activitySite.confidence.${confidence}`) : translate("library.activitySite.confidence.named", { value: confidence })
}

/** The Overview's actiVIty card: the score and its detail, where the frame rate comes from, the system. */
export function ActivityGroup({ project }: { project: Project }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const platform = useStore((s) => s.snap?.brand.platform)
  const activity = project.listing.activity
  if (!activity) return null
  const url = project.listing.url
  const updated = relativeTime(activity.updated_at)
  const confidence = confidenceText(activity.confidence)
  const coverage = activity.coverage != null ? t("library.activitySite.coverage", { percent: formatNumber(Math.min(1, Math.max(0, activity.coverage)), { style: "percent" }) }) : null
  const detail = [activity.status, confidence, coverage].filter(Boolean).join(" · ")
  const other = otherSystem(activity, platform)
  const mine = buildSystem(platform)
  return (
    <Group
      title={t("library.activitySite.title")}
      description={updated ? t("library.activitySite.updated", { time: updated }) : undefined}
      action={
        url && !screenshot ? (
          <Button size="icon-sm" variant="ghost" aria-label={t("library.activitySite.open")} onClick={() => openLink(url)}>
            <ExternalLink />
          </Button>
        ) : undefined
      }
    >
      {activity.score != null ? (
        <Row label={t("library.activitySite.score")} hint={detail || undefined}>
          <span className="flex items-baseline gap-2">
            <span className="font-display text-[20px] leading-6 font-semibold text-fg tabular-nums" dir="ltr">
              {formatNumber(Math.round(activity.score))}
              <span className="text-secondary font-normal text-fg-3">/100</span>
            </span>
            <ScoreDelta delta={activity.score_delta} className="text-caption text-fg-3" />
          </span>
        </Row>
      ) : (
        // Not enough measured data yet: said so, never a zero.
        <Row label={t("library.activitySite.score")} hint={detail || t("library.activitySite.notScoredHint")}>
          <span className="text-body text-fg-2">{t("library.activitySite.notScored")}</span>
        </Row>
      )}
      {(activity.bench_gpu || activity.reference_rig) && (
        <Row
          label={t("library.activitySite.measuredOn")}
          hint={
            activity.reference_rig
              ? activity.bench_gpu
                ? t("library.activitySite.referencePc", { gpu: activity.bench_gpu })
                : t("library.activitySite.referencePcName")
              : <span dir="ltr">{activity.bench_gpu}</span>
          }
        />
      )}
      {/* Only when it is made for another system than the player's: nothing is blocked. */}
      {other && mine && (
        <Row
          label={t("library.activitySite.system")}
          hint={<span className="text-fg-2">{t("library.activitySite.systemOther", { system: systemName(other), yours: systemName(mine) })}</span>}
        />
      )}
    </Group>
  )
}

/** Feeds already fetched this session, so going back to a build shows its list at once. */
const feeds = new Map<string, ActivityFeed>()

/**
 * The Overview's "Recent activity": the build's newest events on actiVIty, fetched when the page
 * opens. Nothing shows while it loads (it sits at the end of the column, so nothing moves), and
 * nothing at all when actiVIty can't be reached or has no key; no events is one quiet line.
 */
export function ActivityFeedSection({ project }: { project: Project }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const id = project.listing.activity?.id ?? null
  const [feed, setFeed] = useState<ActivityFeed | null>(() => (id ? (feeds.get(id) ?? null) : null))
  useEffect(() => {
    if (!id || screenshot) return
    let active = true
    setFeed(feeds.get(id) ?? null)
    buildActivityFeed(id).then(
      (loaded) => {
        feeds.set(id, loaded)
        if (active) setFeed(loaded)
      },
      () => {
        if (active && !feeds.has(id)) setFeed(null)
      },
    )
    return () => {
      active = false
    }
  }, [id, screenshot])
  // Commit titles and people's names: not in screenshots.
  if (!id || screenshot || !feed) return null
  const all = feed.url ?? project.listing.url
  return (
    <section className="max-w-[68ch] animate-[fade-in_200ms_ease-out] motion-reduce:animate-none">
      <div className="flex items-baseline justify-between gap-4">
        <h3 className="text-lead font-semibold text-fg">{t("library.activitySite.feed.title")}</h3>
        {all && (
          <button
            type="button"
            onClick={() => openLink(all)}
            className="flex shrink-0 cursor-pointer items-center gap-1 rounded-xs text-secondary text-fg-3 transition-colors duration-150 hover:text-fg"
          >
            {t("library.activitySite.feed.all")}
            <ArrowUpRight aria-hidden className="size-3.5" />
          </button>
        )}
      </div>
      {feed.events.length === 0 ? (
        <p className="mt-3 text-body text-fg-3">{t("library.activitySite.feed.empty")}</p>
      ) : (
        <ul className="mt-3 divide-y divide-line border-y border-line">
          {feed.events.map((event, i) => (
            <li key={`${event.created_at}-${event.kind}-${i}`}>
              <EventRow event={event} />
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}

function kindText(kind: string) {
  return kind === "commit" || kind === "release" || kind === "tag" || kind === "fork" ? translate(`library.activitySite.feed.kind.${kind}`) : kind
}

function EventRow({ event }: { event: ActivityEvent }) {
  const t = useT()
  const link = event.source_url ?? event.url
  const ago = relativeTime(event.created_at, Date.now(), event.time_is_estimate ? "always" : "auto")
  const when = ago && (event.time_is_estimate ? t("library.activitySite.feed.about", { time: ago }) : ago)
  const body = (
    <>
      <span className="w-[72px] shrink-0 text-secondary text-fg-3">{kindText(event.kind)}</span>
      <span className="min-w-0 flex-1 truncate text-body text-fg-2 transition-colors duration-150 group-hover:text-fg" dir="auto" title={event.title}>
        {event.title}
      </span>
      {event.actor && (
        <span className="max-w-[140px] shrink-0 truncate text-secondary text-fg-3" dir="ltr">
          {event.actor}
        </span>
      )}
      {when && (
        <span className="shrink-0 text-end text-secondary text-fg-3 tabular-nums" title={event.time_is_estimate ? t("library.activitySite.feed.estimated") : undefined}>
          {when}
        </span>
      )}
    </>
  )
  const row = "flex w-full items-baseline gap-4 px-1 py-2.5 text-start"
  return link ? (
    <button type="button" onClick={() => openLink(link)} className={cn(row, "group cursor-pointer transition-colors duration-150 hover:bg-fill-1")}>
      {body}
    </button>
  ) : (
    <div className={row}>{body}</div>
  )
}
