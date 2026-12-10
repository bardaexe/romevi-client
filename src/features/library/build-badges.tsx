import { Gauge, Target } from "lucide-react"
import { Tooltip } from "@/components/ui/tooltip"
import { formatNumber, useT } from "@/i18n"
import { assess, gpuFocus, hardwareFitScore, withSpec } from "@/lib/compat"
import { fpsEvidence } from "@/lib/fps-evidence"
import { gpuText } from "@/lib/format"
import { useStore } from "@/lib/store"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"

export function BuildBadges({ project }: { project: Project }) {
  const t = useT()
  const system = useStore((s) => s.snap?.system ?? null)
  const settings = useStore((s) => s.snap?.settings)
  const fit = assess(project, withSpec(system, settings))
  const match = fit.gpu.level === "concern"
    ? "mismatch"
    : fit.level === "close" || fit.level === "concern"
      ? "limits"
      : fit.gpu.level === "good"
        ? "match"
        : "unknown"
  const score = hardwareFitScore(fit)
  const evidence = fpsEvidence(project)
  const fitLabel = match === "unknown" ? t("common.unknown") : t(`library.badges.${match}`)
  const focus = gpuFocus(project)
  const focusLabel = focus.length ? gpuText(focus) : t("common.unknown")
  const badge = "inline-flex min-h-7 max-w-full items-center gap-1.5 rounded-full border border-white/15 bg-[#171121]/90 px-2.5 py-1 text-[12px] leading-4 text-white/90 outline-none focus-visible:ring-2 focus-visible:ring-white/70"
  return (
    <div className="mt-4 flex flex-wrap items-center gap-2">
      <Tooltip label={(
        <span className="grid gap-1">
          <span>{fit.warning ?? (match === "unknown" ? fit.gpu.note : fit.headline)}</span>
          <span>{t("library.badges.scoreGuide")}</span>
        </span>
      )} side="top">
        <span tabIndex={0} className={cn(badge, "gap-2.5 rounded-xl px-2.5 py-1.5")}>
          <strong dir="ltr" className={cn(
            "inline-flex items-baseline font-display text-[21px] leading-6 tabular-nums",
            score != null && score >= 85 && "text-emerald-200",
            score != null && score >= 65 && score < 85 && "text-sky-200",
            score != null && score >= 40 && score < 65 && "text-amber-200",
            score != null && score < 40 && "text-rose-200",
          )}>
            {score == null ? "—" : formatNumber(score)}
            <span className="ms-0.5 text-[11px] font-normal text-white/60">/100</span>
          </strong>
          <span className="flex flex-col leading-3.5">
            <span className="font-semibold">{t("library.badges.fit")}</span>
            <span className="text-[10px] text-white/70">{fitLabel}</span>
          </span>
        </span>
      </Tooltip>
      <span className={badge}>
        <Target aria-hidden className="size-3.5 shrink-0 text-sky-200" />
        <span>{t("library.badges.focus")}</span>
        <strong>{focusLabel}</strong>
      </span>
      <Tooltip label={t(evidence.note)} side="top">
        <span tabIndex={0} className={badge}>
          <Gauge aria-hidden className="size-3.5 shrink-0 text-pink-200" />
          <span>{t("library.badges.confidence")}</span>
          <strong dir="ltr" className="tabular-nums">{evidence.score}/3</strong>
          <span aria-hidden className="flex gap-0.5">
            {[1, 2, 3].map((point) => (
              <span key={point} className={cn("size-1.5 rounded-full", point <= evidence.score ? "bg-pink-300" : "bg-white/25")} />
            ))}
          </span>
        </span>
      </Tooltip>
    </div>
  )
}
