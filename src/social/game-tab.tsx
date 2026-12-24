// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, useState } from "react"
import { Group, Row } from "@/components/ui/group"
import { duration } from "@/features/bench/format"
import { FpsSummary } from "@/features/bench/session-details"
import { ActivityTab } from "@/features/project/activity-tab"
import { ChangesTab } from "@/features/project/changes-tab"
import { ActivityFeedSection, ActivityGroup } from "@/features/project/activity-feed"
import { LeaveButton } from "@/features/servers/leave-button"
import { QuitGame } from "@/features/shared/quit-game"
import { useT } from "@/i18n"
import { shortCommit } from "@/lib/format"
import { PAGE_COLUMN } from "@/lib/layout"
import { onServer } from "@/lib/play"
import type { AttachedGame, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { useJob, useProject } from "@/state/snapshot"
import { useStore } from "@/state/store"

/** How often the time played is counted on, in milliseconds. */
const COUNT_MS = 10_000
const MS_PER_SECOND = 1000

const TABS = ["overview", "log", "changes", "notes"] as const
type Tab = (typeof TABS)[number]

/** The build that plays now, to read: its numbers, its log, what changed in it and the player's notes. */
export function GameTab() {
  const t = useT()
  const job = useJob()
  const project = useProject(job?.running && job.stage_kind === "playing" ? job.repo : null)
  const attached = useStore((s) => s.snap?.play?.attached ?? null)
  const [tab, setTab] = useState<Tab>("overview")
  if (!project && attached) return <Attached game={attached} />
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
        <header className="flex flex-wrap items-end justify-between gap-x-6 gap-y-4">
          <h2 className="max-w-full min-w-[min(100%,240px)] flex-1 truncate font-display text-title font-semibold tracking-[-0.02em] text-fg">{project.name}</h2>
          <WaysOut />
        </header>
        <Connection />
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

/** Back to single player from any server, also one without a page of its own (on this PC or the home network), and out of the game. */
function WaysOut() {
  const online = useStore((s) => !!onServer(s.snap?.play))
  return (
    <div className="flex shrink-0 items-center gap-3">
      {online && <LeaveButton />}
      <QuitGame />
    </div>
  )
}

/** What there is to say of the connection to the server; nothing while the game is on it. */
function Connection() {
  const t = useT()
  const connection = useStore((s) => onServer(s.snap?.play)?.connection)
  if (!connection || connection.state === "connected") return null
  const { state, seconds_left: seconds } = connection
  return (
    <p role="status" className="mt-2 px-1 text-body text-fg-2">
      {state === "connecting" ? t("club.game.connecting") : seconds === null ? t("club.game.lost") : t("club.game.lostFor", { seconds: String(seconds) })}
    </p>
  )
}

/** The game another launcher started: that launcher's business, but for what ROME VI needs to say. */
function Attached({ game }: { game: AttachedGame }) {
  const t = useT()
  const server = useStore((s) => onServer(s.snap?.play)?.name)
  const others = game.found ? [...game.found.loaders, ...game.found.vise] : null
  return (
    <div className="h-full overflow-y-auto">
      <div className={cn(PAGE_COLUMN, "pt-8 pb-12")}>
        <header className="flex flex-wrap items-end justify-between gap-x-6 gap-y-4">
          <h2 className="max-w-full min-w-[min(100%,240px)] flex-1 truncate font-display text-title font-semibold tracking-[-0.02em] text-fg">{server ?? t("club.game.single")}</h2>
          <WaysOut />
        </header>
        <Connection />
        <div className="mt-8 max-w-[760px]">
          <Group>
            <Row label={t("club.game.runtime")} hint={game.known ? game.runtime : t("club.game.runtimeNew", { runtime: game.runtime })} />
            <Row label={t("club.game.romevi")} hint={<Version game={game} />} />
            <Row label={t("club.game.others")} hint={server ? t("club.game.othersOut") : others === null ? t("club.game.othersUnknown") : others.length ? t("club.game.othersFound", { names: others.join(", ") }) : t("club.game.othersNone")} />
          </Group>
          <p className="mt-6 px-1 text-secondary text-fg-3">{t("club.game.theirs")}</p>
        </div>
      </div>
    </div>
  )
}

/** ROME VI's version, and the next one on its way. */
function Version({ game }: { game: AttachedGame }) {
  const t = useT()
  const { version, update } = game
  if (!update) return version
  if (update.state === "ready") return t("club.game.updateReady", { version, next: update.version })
  if (update.state === "failed") return t("club.game.updateFailed", { version, why: update.why })
  return t("club.game.updating", { version })
}

function Overview({ project }: { project: Project }) {
  const t = useT()
  const play = useStore((s) => onServer(s.snap?.play))
  const session = useJob()?.session ?? null
  const last = project.sessions.at(-1)
  return (
    <div className="max-w-[760px] space-y-8">
      <Group>
        {play && <Row label={t("club.game.server")} hint={t("club.game.servers", { name: play.name, address: play.address })} />}
        <Row label={t("club.game.version")} hint={project.release?.tag ?? shortCommit(project.built) ?? t("library.details.versionUnknown")} />
        {project.personal_fps != null && <Row label={t("club.game.average")} hint={`${project.personal_fps.toFixed(1)} fps`} />}
        {project.activity?.last_run && <Row label={t("library.details.lastPlayed")} hint={project.activity.last_run} />}
      </Group>
      {session && (
        <section className="space-y-3">
          <h3 className="px-1 text-body font-semibold text-fg">
            {t("club.game.now")} <Played since={session.at} />
          </h3>
          {session.fps ? <FpsSummary fps={session.fps} /> : <p className="px-1 text-secondary text-fg-3">{t("club.game.nowEmpty")}</p>}
        </section>
      )}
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

/** How long the game has been playing, counted on while it shows. */
function Played({ since }: { since: number }) {
  const [now, setNow] = useState(Date.now)
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), COUNT_MS)
    return () => clearInterval(timer)
  }, [])
  return <span className="ms-2 font-normal text-fg-3 tabular-nums">{duration(Math.max(0, now / MS_PER_SECOND - since))}</span>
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
