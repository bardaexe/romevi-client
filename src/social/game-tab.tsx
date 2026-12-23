// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Square } from "lucide-react"
import { useState } from "react"
import { stopJob } from "@/api/library"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Group, Row } from "@/components/ui/group"
import { FpsSummary } from "@/features/bench/session-details"
import { ActivityTab } from "@/features/project/activity-tab"
import { ChangesTab } from "@/features/project/changes-tab"
import { ActivityFeedSection, ActivityGroup } from "@/features/project/activity-feed"
import { useT } from "@/i18n"
import { shortCommit } from "@/lib/format"
import { PAGE_COLUMN } from "@/lib/layout"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useJob, useProject } from "@/state/snapshot"
import { useStore } from "@/state/store"

const TABS = ["overview", "log", "changes", "notes"] as const
type Tab = (typeof TABS)[number]

/** The build that plays now, to read: its numbers, its log, what changed in it and the player's notes. */
export function GameTab() {
  const t = useT()
  const job = useJob()
  const project = useProject(job?.running && job.stage_kind === "playing" ? job.repo : null)
  const [tab, setTab] = useState<Tab>("overview")
  if (!project) {
    return (
      <div className="grid h-full place-items-center text-center">
        <div>
          <p className="text-lead font-semibold text-fg">{t("club.game.none")}</p>
          <p className="mt-1 text-body text-fg-3">{t("club.game.noneHint")}</p>
        </div>
      </div>
    )
  }
  return (
    <div className="h-full overflow-y-auto">
      <div className={cn(PAGE_COLUMN, "pt-8 pb-12")}>
        <header className="flex items-end justify-between gap-6">
          <h2 className="min-w-0 truncate font-display text-title font-semibold tracking-[-0.02em] text-fg">{project.name}</h2>
          <QuitGame />
        </header>
        <nav aria-label={t("library.tabs.label")} className="mt-6 flex gap-8 border-b border-line">
          {TABS.map((id) => (
            <button
              key={id}
              type="button"
              aria-current={tab === id ? "true" : undefined}
              onClick={() => setTab(id)}
              className={cn("-mb-px h-11 cursor-pointer border-b-2 text-body font-medium transition-colors duration-150", tab === id ? "border-accent text-fg" : "border-transparent text-fg-3 hover:text-fg-2")}
            >
              {t(`club.game.tabs.${id}`)}
            </button>
          ))}
        </nav>
        <div className="pt-8">
          {tab === "overview" ? <Overview project={project} /> : tab === "log" ? <ActivityTab project={project} readOnly /> : tab === "changes" ? <ChangesTab project={project} readOnly /> : <Notes project={project} />}
        </div>
      </div>
    </div>
  )
}

function Overview({ project }: { project: Project }) {
  const t = useT()
  const play = useStore((s) => s.snap?.play ?? null)
  const last = project.sessions.at(-1)
  return (
    <div className="max-w-[760px] space-y-8">
      <Group>
        {play && <Row label={t("club.game.server")} hint={t("club.game.servers", { name: play.name, address: play.address })} />}
        <Row label={t("club.game.version")} hint={project.release?.tag ?? shortCommit(project.built) ?? t("library.details.versionUnknown")} />
        {project.personal_fps != null && <Row label={t("club.game.average")} hint={`${project.personal_fps.toFixed(1)} fps`} />}
        {project.activity?.last_run && <Row label={t("library.details.lastPlayed")} hint={project.activity.last_run} />}
      </Group>
      {last?.fps && (
        <section className="space-y-3">
          <h3 className="px-1 text-body font-semibold text-fg">{t("club.game.session")}</h3>
          <FpsSummary fps={last.fps} />
        </section>
      )}
      <ActivityGroup project={project} />
      <ActivityFeedSection project={project} />
    </div>
  )
}

function Notes({ project }: { project: Project }) {
  const t = useT()
  const { notes } = project.launch
  return (
    <p data-selectable dir="auto" className={cn("max-w-[75ch] text-body whitespace-pre-wrap", notes ? "text-fg-2" : "text-fg-4")}>
      {notes || t("club.game.noNotes")}
    </p>
  )
}

/** Closes the game as the launcher's Stop does, politely first; asked about once more. */
function QuitGame() {
  const t = useT()
  const [asking, setAsking] = useState(false)
  return (
    <>
      <Button variant="danger" onClick={() => setAsking(true)}>
        <Square /> {t("club.game.quit")}
      </Button>
      <Dialog
        open={asking}
        onOpenChange={setAsking}
        title={t("club.game.quitTitle")}
        description={t("club.game.quitText")}
        footer={
          <>
            <Button variant="danger-solid" onClick={() => void run(stopJob())}>
              {t("club.game.quit")}
            </Button>
            <Button variant="ghost" onClick={() => setAsking(false)}>
              {t("common.cancel")}
            </Button>
          </>
        }
      />
    </>
  )
}
