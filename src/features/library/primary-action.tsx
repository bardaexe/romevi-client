// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { Download, Play, RefreshCw, Square, Wrench } from "lucide-react"
import { toast } from "sonner"
import { fixProject } from "@/api/fix"
import { rollbackProject, unqueue } from "@/api/install"
import { selectProject, stopJob } from "@/api/library"
import { playProject } from "@/api/play"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { formatList, t, Trans, useT } from "@/i18n"
import { shortCommit, shortStage } from "@/lib/format"
import { useShallow } from "zustand/react/shallow"
import type { Project, Snapshot } from "@/lib/types"
import { isChannel } from "@/lib/utils"
import { requestInstall } from "@/features/dialogs/trust-dialog"
import { run } from "@/state/refresh"
import { useAlias, useJob } from "@/state/snapshot"
import { allProjects, useStore } from "@/state/store"
import { UpdateButton } from "./update-button"
import { progressLabel, progressShare } from "@/components/shell/job-progress"

export type ActionState =
  /** `share`: how much of the stage is done (0 to 1) when its tools say; null otherwise. */
  | { kind: "busy"; label: string; share: number | null }
  /** Waits in the queue for the builds before it (bulk.rs). */
  | { kind: "queued" }
  /** `other`: the name of the project the job is for; null when it isn't one in the list. */
  | { kind: "waiting"; other: string | null }
  | { kind: "setup"; reason: string }
  | { kind: "install" }
  | { kind: "update" }
  | { kind: "play" }
  | { kind: "stop" }
  | { kind: "nothing" }

/** What the main button does for `p` now: never off without a way forward. Texts are in the current language. */
export function actionState(p: Project, snap: Snapshot, name: (p: Project) => string): ActionState {
  const job = snap.job
  if (p.build_job?.running) return busy(p.build_job)
  if (snap.bulk?.waiting.includes(p.repo)) return { kind: "queued" }
  // While the game runs, the main button stops it, as Steam does. "Playing" is the stage a game run sets.
  if (job.running && job.repo === p.repo && job.stoppable && job.stage_kind === "playing") return { kind: "stop" }
  if (job.running && job.repo === p.repo) return busy(job)
  if (job.running) {
    const other = job.repo ? allProjects(snap).find((q) => q.repo === job.repo) : undefined
    return { kind: "waiting", other: other ? name(other) : null }
  }
  const needsTools = !p.installed && p.kind === "git" && !!snap.tools && !snap.tools.ready
  const needsFiles = !p.standalone && !snap.files.ok
  if (!p.installed) {
    if (needsTools) return { kind: "setup", reason: t("library.action.needsTools", { tools: formatList(snap.tools?.missing ?? []) }) }
    return p.kind === "git" ? { kind: "install" } : { kind: "nothing" }
  }
  if (p.update) return { kind: "update" }
  if (snap.active_builds > 0) return { kind: "waiting", other: null }
  if (!p.runnable) return { kind: "nothing" }
  if (needsFiles) return { kind: "setup", reason: t("library.action.needsFiles") }
  return { kind: "play" }
}

/** A running job's button: "Building · 120 of 340" when its tools say how far it is, else its short stage. */
function busy(job: Snapshot["job"]): ActionState {
  return { kind: "busy", label: progressLabel(job.progress) ?? shortStage(job.stage_kind, job.stage), share: progressShare(job.progress) }
}

const ALWAYS_ALLOW_TOLD = "romevi.vicemods-always-allow-told"

export async function startPlay(repo: string) {
  // A ROME VI channel build starts only into a server: Join on the Servers page starts it.
  // The build Join then starts is the selected one: this one.
  if (isChannel(repo)) {
    await run(selectProject(repo))
    useStore.getState().setView("servers")
    toast(t("servers.pickServer"))
    return
  }
  const next = await run(playProject(repo))
  if (!next) return
  const open = useStore.getState().open
  if (next.next === "presets") open({ kind: "presets", repo, choice: next.choice })
  else if (next.next === "saves") open({ kind: "saves", repo })
  else if (next.next === "vicemods_signin") open({ kind: "vicemods_signin", repo })
  else {
    toast(t("library.action.starting"))
    // The first Play with a preset: Vice Mods VI asks before it starts a build from the launcher,
    // which its own setting can skip. Said once on this PC.
    const p = useStore.getState().snap?.list.items.find((x) => x.repo === repo)
    if (p?.vicemods?.preset && !localStorage.getItem(ALWAYS_ALLOW_TOLD)) {
      localStorage.setItem(ALWAYS_ALLOW_TOLD, "1")
      toast(t("library.mods.alwaysAllow"), { duration: 12_000 })
    }
  }
}

export function PrimaryAction({ project: p }: { project: Project }) {
  const t = useT()
  const open = useStore((s) => s.open)
  const alias = useAlias()
  // Worked out in the selector: drawn again only when the button itself would change, not for each snapshot.
  const state = useStore(useShallow((s) => actionState(p, s.snap!, (q) => alias(q).name)))
  switch (state.kind) {
    case "busy":
      return (
        <Button variant="primary" size="lg" aria-busy aria-disabled tabIndex={-1} className="pointer-events-none relative overflow-hidden">
          {state.share === null ? (
            <span className="absolute inset-0 animate-[busy_1.6s_linear_infinite] bg-[linear-gradient(110deg,transparent_30%,rgb(255_255_255/0.18)_50%,transparent_70%)] bg-[length:200%_100%]" />
          ) : (
            // How far the stage is, as a thin line along the button's foot.
            <span className="absolute inset-x-0 bottom-0 h-0.5 bg-white/15">
              <span className="block h-full bg-white/75 transition-[width] duration-300 ease-out motion-reduce:transition-none" style={{ width: `${state.share * 100}%` }} />
            </span>
          )}
          <Spinner className="relative text-white" /> <span className="relative tabular-nums">{state.label}</span>
        </Button>
      )
    case "waiting":
      return (
        <Button variant="primary" size="lg" disabled>
          <Spinner className="text-white" /> {t("library.action.waiting")}
        </Button>
      )
    case "queued":
      return (
        <Button variant="secondary" size="lg" disabled>
          {t("library.action.queued")}
        </Button>
      )
    case "setup":
      return (
        <Button variant="primary" size="lg" onClick={() => open({ kind: "setup", repo: p.repo })}>
          <Wrench /> {t("library.action.setUp")}
        </Button>
      )
    case "install":
      return (
        <Button variant="primary" size="lg" onClick={() => requestInstall(p)}>
          <Download /> {t("library.action.install")}
        </Button>
      )
    case "update":
      return (
        <UpdateButton repo={p.repo} variant="primary" size="lg">
          <RefreshCw /> {t("library.action.update")}
        </UpdateButton>
      )
    case "play":
      return (
        <Button variant="primary" size="lg" onClick={() => void startPlay(p.repo)}>
          <Play className="fill-current" /> {t("library.action.play")}
        </Button>
      )
    case "stop":
      return (
        <Button variant="danger" size="lg" onClick={() => void run(stopJob())}>
          <Square /> {t("library.action.stop")}
        </Button>
      )
    case "nothing":
      return (
        <Button variant="secondary" size="lg" disabled>
          {t("library.action.built")}
        </Button>
      )
  }
}

/** One quiet line under the main button: what it will do, or what it waits for. */
export function ActionNote({ project: p }: { project: Project }) {
  const t = useT()
  const job = useJob()!
  const setTab = useStore((s) => s.setTab)
  const alias = useAlias()
  const state = useStore(useShallow((s) => actionState(p, s.snap!, (q) => alias(q).name)))
  const link = (label: React.ReactNode, onClick: () => void) => (
    <button type="button" onClick={onClick} className="cursor-pointer font-medium text-fg-2 underline-offset-2 hover:text-fg hover:underline">
      {label}
    </button>
  )
  let text: React.ReactNode
  switch (state.kind) {
    case "busy":
      text = <>{p.build_job?.stage ?? job.stage} · {link(t("library.note.viewLog"), () => setTab("activity"))}</>
      break
    case "waiting":
      text = state.other ? t("library.note.waitingFor", { name: state.other }) : t("library.note.waitingForJob")
      break
    case "queued":
      text = <Trans k="library.note.queued" tags={{ link: (label) => link(label, () => void run(unqueue(p.repo))) }} />
      break
    case "setup":
      text = state.reason
      break
    case "install":
      text = t("library.note.install")
      break
    case "update":
      text = <Trans k="library.note.update" tags={{ link: (label) => link(label, () => void startPlay(p.repo)) }} />
      break
    case "play":
      text =
        (p.build_job ?? (job.repo === p.repo ? job : null))?.failed ? (
          <>
            {p.build_job?.stage ?? job.stage} · {link(t("library.fix"), () => void run(fixProject(p.repo)))} · {link(t("library.note.viewLog"), () => setTab("activity"))}
          </>
        ) : p.activity ? (
          [p.activity.updated_ago, p.activity.last_run ? t("library.note.lastPlayed", { time: p.activity.last_run }) : p.activity.pending].filter(Boolean).join(" · ")
        ) : p.standalone ? (
          t("library.note.standalone")
        ) : (
          t("library.note.play")
        )
      break
    case "stop":
      text = <>{t("library.note.stop")} · {link(t("library.note.viewLog"), () => setTab("activity"))}</>
      break
    case "nothing":
      text = t("library.note.nothing")
      break
  }
  // Going back to the build before the last update: offered next to the update and play notes.
  const restore =
    p.previous_build !== null && (state.kind === "update" || state.kind === "play") ? (
      <p className="text-caption text-fg-3">
        {link(
          p.previous_build ? t("library.note.restoreCommit", { commit: shortCommit(p.previous_build)! }) : t("library.note.restore"),
          () => void run(rollbackProject(p.repo)),
        )}
      </p>
    ) : null
  return (
    <>
      <p className="text-body text-fg-3">{text}</p>
      {restore}
    </>
  )
}
