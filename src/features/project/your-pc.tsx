// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { AlertTriangle, Check, ChevronDown, Minus } from "lucide-react"
import { useMemo, useState } from "react"
import { setGpuFilter } from "@/api/library"
import { Button } from "@/components/ui/button"
import { ClassPicker, CommunityDetails, CommunityFinePrint, CommunityLevel, CommunityNumbers, communityMain, DetailRow, DetailSection, useCommunity } from "@/features/bench/community-panel"
import { fps } from "@/features/bench/format"
import { useT } from "@/i18n"
import { assess, type Check as CompatCheck, type Level, mainGpu, matchesCard, withSpec } from "@/lib/compat"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/** The library's card filter (settings.gpu_filter): builds made for NVIDIA, or for AMD. */
const GPU_FILTER_NVIDIA = 1
const GPU_FILTER_AMD = 2

function Mark({ level }: { level: Level }) {
  const t = useT()
  switch (level) {
    case "good":
      return <Check className="size-4 text-ok" strokeWidth={2.25} aria-label={t("library.pc.mark.good")} />
    case "close":
      return <Minus className="size-4 text-warn" aria-label={t("library.pc.mark.close")} />
    case "concern":
      return <AlertTriangle className="size-4 text-warn" aria-label={t("library.pc.mark.concern")} />
    case "unknown":
      return <Minus className="size-4 text-fg-4" aria-label={t("library.pc.mark.unknown")} />
  }
}

/**
 * A processor's name as people say it: "13th Gen Intel(R) Core(TM) i5-13400F" is
 * "Intel Core i5-13400F", "AMD Ryzen 7 5800X 8-Core Processor" is "AMD Ryzen 7 5800X".
 */
export function shortCpu(name: string): string {
  return (
    name
      .replace(/\((R|TM|C)\)/gi, "")
      .replace(/\b\d+(st|nd|rd|th) Gen\b/i, "")
      .replace(/\b\d+-Core\b/i, "")
      .replace(/\b(Processor|CPU)\b/gi, "")
      .replace(/@.*$/, "")
      .replace(/\s+/g, " ")
      .trim() || name
  )
}

/** Below this median frame rate, players' numbers turn "can run" into "can run, but slowly". */
const SLOW_FPS = 20

/**
 * One verdict from the author's report (`author`) and other players' median frame rate on a
 * card like the player's (`med`, null when none was shared): the author's word on whether it
 * fits, the players' on how well it runs.
 */
export function verdict(author: Level, med: number | null): { key: "good" | "slow" | "close" | "concern" | "unknown"; level: Level } {
  if (author === "concern") return { key: "concern", level: "concern" }
  if (author === "unknown" && med == null) return { key: "unknown", level: "unknown" }
  if (med != null && med < SLOW_FPS) return { key: "slow", level: "close" }
  if (author === "close") return { key: "close", level: "close" }
  return { key: "good", level: "good" }
}

/**
 * How this build suits the player's PC, in one panel: the verdict from the author's report,
 * other players' numbers on a card like theirs, and their hardware at a glance. Explanations,
 * the extra figures and the fine print are behind Details.
 */
export function YourPc({ project }: { project: Project }) {
  const t = useT()
  const detected = useStore((s) => s.snap?.system ?? null)
  const spec = useStore((s) => s.snap?.settings)
  const system = useMemo(() => withSpec(detected, spec), [detected, spec])
  const filter = useStore((s) => s.snap?.settings.gpu_filter ?? 0)
  const community = useCommunity(project)
  const [open, setOpen] = useState(false)
  const assessment = assess(project, system)
  // Builds don't say which processor they need, so the processor is shown, not compared.
  const cpuFull: CompatCheck = {
    label: t("library.pc.processor"),
    value: system?.cpu ?? null,
    level: "unknown",
    note: system?.cpu_cores ? t("library.pc.threads", { count: system.cpu_cores }) : t("library.pc.noCpuNeed"),
  }
  // At a glance the processor's name without its trademarks and generation words, so it fits.
  const cpu: CompatCheck = { ...cpuFull, value: cpuFull.value && shortCpu(cpuFull.value) }
  const vendor = mainGpu(system)?.vendor
  const target = vendor === "NVIDIA" ? GPU_FILTER_NVIDIA : GPU_FILTER_AMD
  const offerFilter = system && assessment.level === "concern" && matchesCard(project, system) === false && filter !== target
  const glance = [assessment.gpu, assessment.ram, assessment.vram, cpu]
  const main = communityMain(community)
  const med = main?.fps?.med ?? null
  const verdictText = verdict(assessment.level, med)
  return (
    <section className="space-y-2.5">
      <div className="flex min-h-7 items-center justify-between gap-3 px-1">
        <h3 className="text-body font-semibold text-fg">{t("library.pc.title")}</h3>
        <ClassPicker community={community} />
      </div>
      {!system ? (
        <div className="space-y-3 rounded-lg border border-line bg-fill-1 px-4 py-4" aria-busy aria-label={t("library.pc.looking")}>
          <div className="h-4 w-4/5 animate-pulse rounded-xs bg-fill-3" />
          <div className="h-8 w-1/3 animate-pulse rounded-xs bg-fill-2" />
          <div className="h-3 w-3/5 animate-pulse rounded-xs bg-fill-2" />
        </div>
      ) : (
        <div className="overflow-hidden rounded-lg border border-line bg-fill-1">
          {/* The verdict: one sentence, the frame rate, where it comes from. */}
          <div className="px-4 pt-4 pb-4">
            <div className="flex gap-2.5">
              <span className="grid h-7 w-4 shrink-0 place-items-center">
                <Mark level={verdictText.level} />
              </span>
              <div className="min-w-0 space-y-1">
                <p className="font-display text-[17px] leading-7 font-semibold text-fg">{t(`library.pc.verdict.${verdictText.key}`)}</p>
                <p className={cn("text-body", med == null ? "text-fg-3" : "text-fg-2")}>
                  {med == null ? t("library.pc.verdict.noFps") : t("library.pc.verdict.fps", { fps: fps(med) })}
                </p>
                <p className="text-caption text-fg-4">
                  {main ? t("library.pc.verdict.source") : t("library.pc.verdict.sourceAuthor")}
                  {main && (
                    <>
                      {" · "}
                      <CommunityLevel community={community} />
                    </>
                  )}
                </p>
              </div>
            </div>
            {offerFilter && (
              <Button variant="ghost" size="sm" className="mt-2 ms-4" onClick={() => void run(setGpuFilter(target))}>
                {t("library.pc.showForCard")}
              </Button>
            )}
          </div>

          {/* Players' figures at a glance. */}
          {main && (
            <div className="border-t border-line px-4 py-3.5">
              <CommunityNumbers community={community} />
            </div>
          )}

          {/* The player's hardware, one line each. */}
          <dl className="border-t border-line px-4 py-2">
            {glance.map((check) => (
              <div key={check.label} className="flex items-center gap-2.5 py-1.5">
                <span className="grid w-4 shrink-0 place-items-center">
                  <Mark level={check.level} />
                </span>
                <dt className="shrink-0 text-secondary text-fg-2">{check.label}</dt>
                <dd className={cn("min-w-0 flex-1 truncate text-right text-secondary", check.value == null ? "text-fg-4" : "text-fg")} title={check.value ?? undefined}>
                  {check.value != null ? <span dir="ltr">{check.value}</span> : t("common.unknown")}
                </dd>
              </div>
            ))}
            {/* A build that needs graphics features: what's missing, in plain words, else that they're here. */}
            {assessment.features && (
              <div className="flex items-start gap-2.5 py-1.5">
                <span className="grid h-5 w-4 shrink-0 place-items-center">
                  <Mark level={assessment.features.level} />
                </span>
                {assessment.features.level === "concern" || assessment.features.level === "close" ? (
                  <>
                    <dt className="sr-only">{assessment.features.label}</dt>
                    <dd className="min-w-0 flex-1 text-secondary text-fg-2">{assessment.features.note}</dd>
                  </>
                ) : (
                  <>
                    <dt className="shrink-0 text-secondary text-fg-2">{assessment.features.label}</dt>
                    <dd className={cn("min-w-0 flex-1 truncate text-right text-secondary", assessment.features.value == null ? "text-fg-4" : "text-fg")} title={assessment.features.note}>
                      {assessment.features.value ?? t("common.unknown")}
                    </dd>
                  </>
                )}
              </div>
            )}
          </dl>

          {open && (
            <div className="space-y-6 border-t border-line bg-fill-2/30 px-4 py-4">
              <DetailSection title={t("library.pc.title")} lead={assessment.headline}>
                {[assessment.gpu, assessment.ram, assessment.vram, assessment.commit, ...(assessment.features ? [assessment.features] : []), cpuFull].map((check) => (
                  <DetailRow key={check.label} label={check.label} value={check.value ?? null} note={check.note} />
                ))}
              </DetailSection>
              <CommunityDetails community={community} />
              <p className="text-caption leading-relaxed text-fg-4">
                {t("library.pc.memoryNote")} <CommunityFinePrint community={community} />
              </p>
            </div>
          )}
          <button
            type="button"
            onClick={() => setOpen(!open)}
            aria-expanded={open}
            className="flex w-full cursor-pointer items-center gap-1.5 border-t border-line px-4 py-2.5 text-caption font-medium text-fg-3 transition-colors hover:text-fg"
          >
            <ChevronDown className={cn("size-3.5 transition-transform duration-150", open && "rotate-180")} aria-hidden />
            {open ? t("bench.report.less") : t("bench.report.more")}
          </button>
        </div>
      )}
    </section>
  )
}
