// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { openLink } from "@/api/links"
import { BadgeCheck, ExternalLink, MoreHorizontal } from "lucide-react"
import { Aurora } from "@/components/art/aurora"
import { avatarUrl, ProjectAvatar } from "@/components/art/project-avatar"
import { Button } from "@/components/ui/button"
import { Menu, MenuContent, MenuTrigger } from "@/components/ui/menu"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { fps, gpuText } from "@/lib/format"
import { PAGE_COLUMN } from "@/lib/layout"
import { leadSentence } from "@/lib/lead-sentence"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { useAlias } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { ActionNote, PrimaryAction } from "./primary-action"
import { ProjectMenuItems } from "./project-menu"
import { CUSTOM_BUILD } from "./custom-build"

/** A whole, in %. */
const PERCENT = 100

const NO_PICTURES: string[] = []

export function Hero({ project }: { project: Project }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const backgrounds = useStore((s) => s.snap!.backgrounds)
  const alias = useAlias()(project)
  const playing = useStore((s) => s.snap!.job.running && s.snap!.job.stage_kind === "playing")
  const source = project.repo === CUSTOM_BUILD ? t("library.hero.customBuild") : project.kind === "zip" ? t("library.hero.imported") : project.custom ? t("library.hero.addedByLink") : "VIPortLive"
  const lead = screenshot ? null : leadSentence(project.summary)
  return (
    <section className="relative isolate shrink-0" style={{ minHeight: "clamp(360px, 50vh, 520px)" }}>
      <Aurora seed={project.repo} still={playing} pictures={screenshot ? NO_PICTURES : backgrounds} art={alias.owner ? avatarUrl(alias.owner, 256) : null} />
      <div className={cn(PAGE_COLUMN, "relative z-10 flex h-full min-h-[inherit] flex-col justify-end pt-16 pb-8")}>
        <div className="flex items-end gap-6">
          <ProjectAvatar project={project} owner={alias.owner} size={88} className="shadow-[0_12px_32px_-8px_rgb(0_0_0/0.6)]" />
          <div className="min-w-0 flex-1">
            <p className="flex items-center gap-2 text-body text-fg-2">
              <span>{source}</span>
              {project.verified && (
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
        <Stats project={project} />
        <div className="mt-6 flex items-center gap-2">
          <PrimaryAction project={project} />
          {project.web_url && !screenshot && (
            <Tooltip label={t("library.hero.openRepo")}>
              <Button variant="secondary" size="icon-lg" aria-label={t("library.hero.openRepo")} onClick={() => openLink(project.web_url!)}>
                <ExternalLink />
              </Button>
            </Tooltip>
          )}
          <MoreMenu project={project} />
        </div>
        <div className="mt-3 min-h-5">
          <ActionNote project={project} />
        </div>
      </div>
    </section>
  )
}

/** What the tracker measured, as a line of type: only what is known. */
function Stats({ project }: { project: Project }) {
  const t = useT()
  const framesPerSecond = fps(project)
  const stats: { value: string; label: string; tip?: string }[] = []
  if (project.playtime) stats.push({ value: project.playtime, label: t("library.hero.playtime") })
  if (project.personal_fps != null)
    stats.push({ value: `${project.personal_fps.toFixed(1)} fps`, label: t("library.hero.personalFps") })
  if (framesPerSecond != null) stats.push({ value: `${framesPerSecond} fps`, label: t("library.hero.average") })
  if (project.render != null && (project.render > 0 || framesPerSecond != null))
    stats.push({ value: `${Math.round(project.render * PERCENT)}%`, label: t("library.hero.accuracy"), tip: t("library.hero.accuracyTip") })
  if (project.gpu.length) stats.push({ value: gpuText(project.gpu), label: t("library.hero.madeFor") })
  if (!stats.length) return null
  return (
    <dl className="mt-6 flex flex-wrap items-stretch gap-y-3">
      {stats.map((stat, i) => {
        const body = (
          <div className={cn("flex flex-col-reverse", i > 0 && "border-s border-line-2 ps-6", i < stats.length - 1 && "pe-6", stat.tip && "cursor-help rounded-xs")} tabIndex={stat.tip ? 0 : undefined}>
            <dt className="text-caption text-fg-3">{stat.label}</dt>
            <dd className="font-display text-section font-semibold tracking-[-0.01em] text-fg tabular-nums"><span dir="ltr">{stat.value}</span></dd>
          </div>
        )
        return stat.tip ? <Tooltip key={stat.label} label={stat.tip}>{body}</Tooltip> : <div key={stat.label} className="contents">{body}</div>
      })}
    </dl>
  )
}

function MoreMenu({ project }: { project: Project }) {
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
        <ProjectMenuItems project={project} />
      </MenuContent>
    </Menu>
  )
}
