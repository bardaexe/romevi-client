// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useShallow } from "zustand/react/shallow"
import { pickFolder } from "@/api/dialogs"
import { fixProject } from "@/api/fix"
import { unqueue } from "@/api/install"
import { stopJob } from "@/api/library"
import { chooseInstallDir } from "@/api/settings"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { startPlay } from "@/features/shared/start-play"
import { requestInstall } from "@/features/shared/trust"
import { Trans, useT } from "@/i18n"
import { hideHome, shortCommit, shortStage } from "@/lib/format"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useAlias, useJob, useSettings } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { actionState } from "./primary-action"
import { askUpdate } from "./update-button"
import { BIG, BIG_PRIMARY, DOT, type Tone } from "./controls-style"
import { Identity, Stats } from "./identity"
import { Kebab } from "./kebab"

/** Who made it, the button and kebab, where it comes from, its status and the downloads folder. */
export function ProjectControls({ project }: { project: Project }) {
  const t = useT()
  const appJob = useJob()!
  const open = useStore((s) => s.open)
  const setTab = useStore((s) => s.setTab)
  const alias = useAlias()
  const state = useStore(useShallow((s) => actionState(project, s.snap!, (q) => alias(q).name)))
  const showLog = () => {
    setTab("activity")
    document.getElementById("library-details")?.scrollIntoView({ behavior: "smooth", block: "start" })
  }
  const link = (label: React.ReactNode, onClick: () => void) => (
    <button type="button" onClick={onClick} className="cursor-pointer text-accent-art underline-offset-2 hover:underline">
      {label}
    </button>
  )
  const job = project.build_job ?? (appJob.repo === project.repo ? appJob : null)
  const failed = !!job?.failed

  let label: React.ReactNode
  let onClick: (() => void) | undefined
  let tone: Tone
  let status: React.ReactNode
  switch (state.kind) {
    case "install":
      label = t("library.action.download")
      onClick = () => requestInstall(project)
      // Not installed yet is nothing wrong: grey, not a warning colour.
      tone = "grey"
      status = t("library.status.notInstalled")
      break
    case "busy":
      label = (
        // One line in the fixed-size button (a short stage, cut if a language runs long): the full stage is in the status line below.
        <span className="flex min-w-0 items-center justify-center gap-3 px-4 whitespace-nowrap">
          <Spinner className="size-5 shrink-0" /> <span className="truncate">{state.label}</span>
        </span>
      )
      tone = "pink"
      status = <>{job?.stage ?? appJob.stage} · {link(t("library.note.viewLog"), showLog)}</>
      break
    case "waiting":
      label = t("library.action.waiting")
      tone = "amber"
      status = state.other ? t("library.note.waitingFor", { name: state.other }) : t("library.note.waitingForJob")
      break
    case "queued":
      label = t("library.action.queued")
      tone = "grey"
      status = <Trans k="library.status.queued" tags={{ link: (s) => link(s, () => void run(unqueue(project.repo))) }} />
      break
    case "setup":
      label = t("library.action.setUp")
      onClick = () => open({ kind: "setup", repo: project.repo })
      tone = "amber"
      status = state.reason
      break
    case "update":
      label = t("library.action.update")
      onClick = () => askUpdate(project.repo)
      tone = "amber"
      status = <Trans k="library.status.update" tags={{ link: (s) => link(s, () => void startPlay(project.repo)) }} />
      break
    case "play":
      label = t("library.action.play")
      onClick = () => void startPlay(project.repo)
      tone = failed ? "red" : "green"
      status = failed ? (
        <>{job?.stage ?? appJob.stage} · {link(t("library.fix"), () => void run(fixProject(project.repo)))} · {link(t("library.note.viewLog"), showLog)}</>
      ) : (
        [project.activity?.last_run ? t("library.status.lastPlayed", { time: project.activity.last_run }) : t("library.status.ready"), project.playtime && `${t("library.hero.playtime")} ${project.playtime}`]
          .filter(Boolean)
          .join(" · ")
      )
      break
    case "stop":
      label = t("library.action.stop")
      onClick = () => void run(stopJob())
      tone = "green"
      status = <>{t("library.status.playing")} · {link(t("library.note.viewLog"), showLog)}</>
      break
    case "nothing":
      label = t("library.action.built")
      tone = "grey"
      status = t("library.status.nothing")
      break
  }

  // A queued project says so, even when its last build failed.
  if (failed && job && state.kind !== "queued") {
    if (state.kind !== "busy") label = <span className="block px-4">{shortStage(job.stage_kind, job.stage)}</span>
    tone = "red"
    status = <>{job.stage} · {state.kind === "play" && <>{link(t("library.fix"), () => void run(fixProject(project.repo)))} · </>}{link(t("library.note.viewLog"), showLog)}</>
  }

  return (
    <>
      <Identity project={project} />
      <div className="mt-[24px] flex items-center gap-[12px]">
        <button
          type="button"
          disabled={!onClick}
          aria-busy={state.kind === "busy" || undefined}
          onClick={onClick}
          className={cn(BIG, BIG_PRIMARY, state.kind === "stop" && "bg-bad shadow-none hover:bg-bad/90")}
        >
          {label}
        </button>
        <Kebab project={project} />
      </div>

      <p className="mt-[16px] flex min-h-[18px] items-start gap-[9px] text-[14.5px] leading-[18px] font-bold text-white [text-shadow:0_1px_8px_rgb(20_10_35/0.6)]">
        <span className={cn("mt-[5.5px] size-[7px] shrink-0 rounded-full", DOT[tone])} aria-hidden />
        <span role="status" className="min-w-0">{status}</span>
      </p>

      <Stats project={project} />
      {/* Where builds download to matters only before this one is installed. */}
      {!project.installed && <DownloadsLine project={project} />}
    </>
  )
}

/**
 * The quiet last line: the build's commit once built, where builds
 * download to, Change, and the way in for a copy the player already has.
 */
function DownloadsLine({ project }: { project: Project }) {
  const t = useT()
  const tagged = project.release && project.release.kind !== "repo" ? project.release : null
  const commit = project.built && !tagged ? shortCommit(project.built) : null
  const workspace = useSettings().workspace
  const busy = useStore((s) => s.snap!.job.running)
  const open = useStore((s) => s.open)
  const screenshot = useStore((s) => s.screenshot)
  // The player's account name never shows: the home folder reads "/user/...".
  const path = screenshot ? "C:\\Games\\romevi" : hideHome(workspace)
  return (
    <p className="mt-[22px] flex flex-wrap items-center gap-x-[16px] gap-y-1 text-[13px] leading-[18px] whitespace-nowrap text-white/60 opacity-[calc(1-var(--squish,0)*2.2)] [text-shadow:0_1px_6px_rgb(20_10_35/0.6)]">
      {tagged && (
        <>
          <span>{t("library.identity.release", { tag: tagged.tag })}</span>
          <span aria-hidden className="-mx-[6px] text-white/30">·</span>
        </>
      )}
      {commit && (
        <>
          <span>{t("library.identity.build", { commit })}</span>
          <span aria-hidden className="-mx-[6px] text-white/30">·</span>
        </>
      )}
      <span>{t("library.downloads.to")}</span>
      <Tooltip label={<span className="font-mono break-all">{path}</span>}>
        <span tabIndex={0} className="-ms-[10px] inline-block max-w-[150px] cursor-default truncate rounded-[2px] align-bottom" aria-label={t("library.downloads.folder", { path })} dir="ltr">
          {path}
        </span>
      </Tooltip>
      <button
        type="button"
        disabled={busy}
        title={busy ? t("library.downloads.wait") : undefined}
        onClick={async () => {
          const dir = await pickFolder(t("library.downloads.pickTitle"))
          if (dir) void run(chooseInstallDir(dir))
        }}
        className="cursor-pointer rounded-[2px] text-accent-art underline-offset-2 hover:underline disabled:cursor-default disabled:opacity-50 disabled:hover:no-underline"
      >
        {t("library.downloads.change")}
      </button>
      <button type="button" onClick={() => open({ kind: "import", local: true })} className="cursor-pointer rounded-[2px] text-accent-art underline-offset-2 hover:underline">
        {t("library.downloads.have")}
      </button>
    </p>
  )
}
