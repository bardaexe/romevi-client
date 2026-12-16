// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { openLink } from "@/api/links"
import { PAGE_COLUMN } from "@/lib/layout"
import { BadgeCheck, ExternalLink, MoreHorizontal } from "lucide-react"
import { Aurora } from "@/components/art/aurora"
import { avatarUrl, ProjectAvatar } from "@/components/art/project-avatar"
import { Button } from "@/components/ui/button"
import { Menu, MenuContent, MenuTrigger } from "@/components/ui/menu"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { fps, gpuText } from "@/lib/format"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { useAlias } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { ActionNote, PrimaryAction } from "./primary-action"
import { ProjectMenuItems } from "./project-menu"
import { CUSTOM_BUILD } from "./custom-build"

/**
 * The summary's first sentence, whole, or nothing: never cut mid-word. Too
 * long for two lines under the title, or no full sentence at all (the
 * tracker's text can be clipped), and it is left to Overview > About.
 */
export function leadSentence(summary: string): string | null {
  const m = summary.trim().match(/^[\s\S]+?[.!?](?=["”’)]?(\s+["“(]?[A-Z0-9]|\s*$))/)
  const s = m?.[0].trim()
  return s && s.length <= 170 ? s : null
}

const NO_PICTURES: string[] = []

export function Hero({ project: p }: { project: Project }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const backgrounds = useStore((s) => s.snap!.backgrounds)
  const alias = useAlias()(p)
  const playing = useStore((s) => s.snap!.job.running && s.snap!.job.stage_kind === "playing")
  const source = p.repo === CUSTOM_BUILD ? t("library.hero.customBuild") : p.kind === "zip" ? t("library.hero.imported") : p.custom ? t("library.hero.addedByLink") : "VIPortLive"
  const lead = screenshot ? null : leadSentence(p.summary)
  return (
    <section className="relative isolate shrink-0" style={{ minHeight: "clamp(360px, 50vh, 520px)" }}>
      <Aurora seed={p.repo} still={playing} pictures={screenshot ? NO_PICTURES : backgrounds} art={alias.owner ? avatarUrl(alias.owner, 256) : null} />
      <div className={cn(PAGE_COLUMN, "relative z-10 flex h-full min-h-[inherit] flex-col justify-end pt-16 pb-8")}>
        <div className="flex items-end gap-6">
          <ProjectAvatar project={p} owner={alias.owner} size={88} className="shadow-[0_12px_32px_-8px_rgb(0_0_0/0.6)]" />
          <div className="min-w-0 flex-1">
            <p className="flex items-center gap-2 text-body text-fg-2">
              <span>{source}</span>
              {p.verified && (
                <>
                  <span className="text-fg-4">·</span>
                  <span className="inline-flex items-center gap-1"><BadgeCheck className="size-4" /> {t("library.hero.verified")}</span>
                </>
              )}
            </p>
            <h1 className="mt-1 pb-1 break-words text-balance font-display text-hero font-bold tracking-[-0.035em] text-fg [text-shadow:0_2px_24px_rgb(0_0_0/0.35)]">
              {alias.name}
            </h1>
          </div>
        </div>
        {lead && <p className="mt-4 max-w-[640px] text-lead text-pretty text-fg-2" data-selectable dir="auto">{lead}</p>}
        <Stats project={p} />
        <div className="mt-6 flex items-center gap-2">
          <PrimaryAction project={p} />
          {p.web_url && !screenshot && (
            <Tooltip label={t("library.hero.openRepo")}>
              <Button variant="secondary" size="icon-lg" aria-label={t("library.hero.openRepo")} onClick={() => openLink(p.web_url!)}>
                <ExternalLink />
              </Button>
            </Tooltip>
          )}
          <MoreMenu project={p} />
        </div>
        <div className="mt-3 min-h-5">
          <ActionNote project={p} />
        </div>
      </div>
    </section>
  )
}

/** What the tracker measured, as a line of type: only what is known. */
function Stats({ project: p }: { project: Project }) {
  const t = useT()
  const f = fps(p)
  const stats: { value: string; label: string; tip?: string }[] = []
  if (p.playtime) stats.push({ value: p.playtime, label: t("library.hero.playtime") })
  if (p.personal_fps != null)
    stats.push({ value: `${p.personal_fps.toFixed(1)} fps`, label: t("library.hero.personalFps") })
  if (f != null) stats.push({ value: `${f} fps`, label: t("library.hero.average") })
  if (p.render != null && (p.render > 0 || f != null))
    stats.push({ value: `${Math.round(p.render * 100)}%`, label: t("library.hero.accuracy"), tip: t("library.hero.accuracyTip") })
  if (p.gpu.length) stats.push({ value: gpuText(p.gpu), label: t("library.hero.madeFor") })
  if (!stats.length) return null
  return (
    <dl className="mt-6 flex flex-wrap items-stretch gap-y-3">
      {stats.map((s, i) => {
        const body = (
          <div className={cn("flex flex-col-reverse", i > 0 && "border-s border-line-2 ps-6", i < stats.length - 1 && "pe-6", s.tip && "cursor-help rounded-xs")} tabIndex={s.tip ? 0 : undefined}>
            <dt className="text-caption text-fg-3">{s.label}</dt>
            <dd className="font-display text-section font-semibold tracking-[-0.01em] text-fg tabular-nums"><span dir="ltr">{s.value}</span></dd>
          </div>
        )
        return s.tip ? <Tooltip key={s.label} label={s.tip}>{body}</Tooltip> : <div key={s.label} className="contents">{body}</div>
      })}
    </dl>
  )
}

function MoreMenu({ project: p }: { project: Project }) {
  const t = useT()
  return (
    <Menu>
      <Tooltip label={t("library.hero.more")}>
        <MenuTrigger asChild>
          <Button variant="secondary" size="icon-lg" aria-label={t("library.hero.more")}>
            <MoreHorizontal />
          </Button>
        </MenuTrigger>
      </Tooltip>
      <MenuContent>
        <ProjectMenuItems project={p} />
      </MenuContent>
    </Menu>
  )
}
