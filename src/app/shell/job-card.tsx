// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { AlertCircle, CheckCircle2, Square, X } from "lucide-react"
import { AnimatePresence, motion, useReducedMotion } from "motion/react"
import { useEffect, useMemo, useState } from "react"
import { selectProject, stopJob } from "@/api/library"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { useShallow } from "zustand/react/shallow"
import { cn } from "@/lib/utils"
import { shortStage } from "@/lib/format"
import { run } from "@/state/refresh"
import { useAlias, useJob } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { JobBar, progressLabel } from "@/components/job-progress"

/** What the launcher is doing now, in the corner of the sidebar, like a download. */
export function JobCard() {
  const t = useT()
  // The projects and the job, without the log's length: the card is not drawn again for each line a build prints.
  const snap = useStore(useShallow((s) => (s.snap ? { list: s.snap.list, custom: s.snap.custom, selected: s.snap.selected } : null)))
  const mainJob = useJob()
  const setTab = useStore((s) => s.setTab)
  const setView = useStore((s) => s.setView)
  const alias = useAlias()
  const still = useReducedMotion()
  const [dismissed, setDismissed] = useState<string | null>(null)
  const projects = useMemo(() => (snap ? [...snap.custom, ...snap.list.items] : []), [snap?.custom, snap?.list])
  const builds = projects.filter((project) => project.build_job?.running)
  const activeBuild = builds.find((project) => project.repo === snap?.selected) ?? builds[0]
  const job = activeBuild?.build_job ?? mainJob
  const key = job ? `${job.repo}|${job.stage}` : ""
  useEffect(() => {
    if (job?.running) setDismissed(null)
  }, [job?.running])
  const show = !!job && !!job.stage && dismissed !== key && job.stage_kind !== "playing"
  const project = job?.repo ? projects.find((p) => p.repo === job.repo) : undefined
  const title = project ? alias(project).name : "ROME VI"
  return (
    <AnimatePresence initial={false}>
      {show && job && (
        // Grows in from nothing, so the list above shortens smoothly instead of jumping.
        <motion.div
          initial={{ opacity: 0, height: 0 }}
          animate={{ opacity: 1, height: "auto" }}
          exit={{ opacity: 0, height: 0 }}
          transition={{ duration: still ? 0 : 0.22, ease: [0.22, 1, 0.36, 1] }}
          className="overflow-hidden"
        >
          <div role="status" aria-live="polite" className="rounded-lg border border-line bg-fill-2 p-3">
            <div className="flex items-center gap-2">
              {job.running ? (
                <span className="grid size-4 shrink-0 place-items-center"><span className="size-2 rounded-full bg-accent" /></span>
              ) : job.failed ? (
                <AlertCircle className="size-4 shrink-0 text-bad" />
              ) : (
                <CheckCircle2 className="size-4 shrink-0 text-ok" />
              )}
              <p className="min-w-0 flex-1 truncate text-secondary font-medium text-fg">{title}</p>
              <button
                type="button"
                onClick={() => {
                  if (job.repo) void run(selectProject(job.repo))
                  setView("library")
                  setTab("activity")
                }}
                className={cn(small, "px-2 text-caption font-medium text-fg-2")}
              >
                {t("shell.job.log")}
              </button>
              {job.stoppable && (
                <Tooltip label={t("common.stop")} side="top">
                  <button type="button" aria-label={t("common.stop")} onClick={() => void run(stopJob())} className={cn(small, "w-6 text-fg-2 hover:text-bad")}>
                    <Square className="size-3" />
                  </button>
                </Tooltip>
              )}
              {!job.running && (
                <button type="button" aria-label={t("shell.job.dismiss")} onClick={() => setDismissed(key)} className={cn(small, "w-6 text-fg-3")}>
                  <X className="size-3.5" />
                </button>
              )}
            </div>
            <p title={job.stage} className="mt-1 break-words ps-6 text-caption tabular-nums text-fg-3">
              {job.running && !job.failed ? (progressLabel(job.progress) ?? shortStage(job.stage_kind, job.stage)) : job.stage}
              {job.running && !!job.progress?.failed && <> · {t("progress.failed", { count: job.progress.failed })}</>}
            </p>
            {builds.length > 1 && (
              <ul className="mt-1 ps-6 text-caption text-fg-3">
                {builds.filter((p) => p.repo !== job.repo).map((build) => (
                  <li key={build.repo}>
                    <button type="button" className="w-full truncate text-start hover:underline" onClick={() => {
                      void run(selectProject(build.repo))
                      setView("library")
                      setTab("activity")
                    }} title={build.build_job?.stage}>{alias(build).name} · {build.build_job && shortStage(build.build_job.stage_kind, build.build_job.stage)}</button>
                  </li>
                ))}
              </ul>
            )}
            {job.running && <JobBar progress={job.progress} className="mt-2 ms-6" />}
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  )
}

const small = "grid h-6 shrink-0 cursor-pointer place-items-center rounded-sm transition-colors duration-150 hover:bg-fill-3 hover:text-fg active:bg-fill-4"
