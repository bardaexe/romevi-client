// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Users } from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"
import { onLink, takeLink } from "@/api/links"
import { getServerInfo, joinAddress as sendJoinAddress, joinLan as sendJoinLan, joinLocal as sendJoinLocal, joinServer as sendJoinServer } from "@/api/play"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { showError } from "@/lib/show-error"
import type { PlayNext, ServerJoinable, ServerLink } from "@/lib/types"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"
import { askTelemetryNotice } from "@/features/shared/telemetry-notice"
import { joinFromDiscord, type SwitchQuestion } from "./discord-join"
import { askToLeaveStory } from "./other-mods"
import { SwitchDialog } from "./switch-dialog"

/** Starts the game into a server with the channel build the player is on (the selected one, else
 * the one played last; join_channel in api/actions/play.rs); says so in a toast. */
export async function joinServer(id: string, starting: string): Promise<boolean> {
  return startJoin(() => sendJoinServer(id), starting)
}

/** The same for the server running on this PC (join_local in api/actions/play.rs). */
export async function joinLocal(starting: string): Promise<boolean> {
  return startJoin(() => sendJoinLocal(), starting)
}

/** The same for a server on the home network (join_lan in api/actions/joins.rs). */
export async function joinLan(address: string, starting: string): Promise<boolean> {
  return startJoin(() => sendJoinLan(address), starting)
}

/** The same for the server Direct connect found at an address (join_address in api/actions/joins.rs). */
export async function joinAddress(address: string, agreed: string | null, starting: string): Promise<boolean> {
  return startJoin(() => sendJoinAddress(address, agreed), starting)
}

async function startJoin(join: () => Promise<PlayNext>, starting: string): Promise<boolean> {
  let next = await run(join())
  // What ROME VI records on servers comes first; accepted, the same join is asked for again.
  if (next?.next === "telemetry_notice") {
    if (!(await askTelemetryNotice())) return false
    next = await run(join())
  }
  // A game another launcher started plays its story, which ends for the server: in the running game, or
  // with a restart, then without other mods. Asked again when that changed before the join went on.
  while (next?.next === "other_mods" || next?.next === "restart" || next?.next === "join") {
    const mods = next.next === "other_mods" ? next.mods : []
    const viper = next.next === "other_mods" && next.viper
    const why = next.next === "restart" ? next.why : null
    if (!(await askToLeaveStory({ mods, viper, why, restarts: next.next !== "join", server: next.server }))) return false
    next = await run(join())
  }
  // A switch of the game playing now: it stays on its server until the launcher's checks pass.
  if (next?.next === "switching") {
    toast(starting)
    return true
  }
  if (next?.next !== "started") return false
  toast(starting)
  // The job shows on the build's page.
  useStore.getState().setView("library")
  return true
}

/** Why a switch of servers was refused, said once each (the game stayed on its server). */
export function SwitchNotice() {
  const error = useStore((s) => s.snap?.play?.switch_error ?? null)
  const [said, setSaid] = useState<number | null>(null)
  useEffect(() => {
    if (!error || error.id === said) return
    setSaid(error.id)
    showError(error.text)
  }, [error, said])
  return null
}

type Shown = { id: string; server: ServerJoinable | null; error: string | null }

/** One take of the waiting link at a time, shared: a take is the link's only copy, so two
 * effects asking at once (React's development double run) both see it rather than one losing it. */
let taking: Promise<ServerLink | null> | null = null
function nextLink(): Promise<ServerLink | null> {
  taking ??= takeLink()
    .catch(() => null)
    .finally(() => {
      taking = null
    })
  return taking
}

/**
 * A `romevi://connect/<id>` link from the website (src-tauri/src/links.rs): the launcher comes
 * forward on Servers and asks before anything starts, since any page can open such a link. The
 * server is looked up on the portal again here, never taken from the link. A Join pressed in
 * Discord comes the same way but joins at once (discord-join.ts), or asks before a switch.
 */
export function ConnectLink() {
  const t = useT()
  const [shown, setShown] = useState<Shown | null>(null)
  const [busy, setBusy] = useState(false)
  const [question, setQuestion] = useState<SwitchQuestion | null>(null)

  useEffect(() => {
    let stop: (() => void) | undefined
    let live = true
    const take = async () => {
      const link = await nextLink()
      if (!link || !live) return
      const { id } = link
      if (link.join) {
        const asked = await joinFromDiscord(id)
        if (live && asked) setQuestion(asked)
        return
      }
      useStore.getState().setView("servers")
      setShown({ id, server: null, error: null })
      try {
        const server = await getServerInfo(id)
        if (live) setShown((s) => (s?.id === id ? { id, server, error: null } : s))
      } catch (error) {
        if (live) setShown((s) => (s?.id === id ? { id, server: null, error: String(error) } : s))
      }
    }
    void take()
    void onLink(() => void take()).then((off) => {
      if (live) stop = off
      else off()
    })
    return () => {
      live = false
      stop?.()
    }
  }, [])

  const server = shown?.server ?? null
  const running = !!server?.address && !!server.port
  const close = () => setShown(null)
  const join = async () => {
    if (!shown) return
    setBusy(true)
    const started = await joinServer(shown.id, t("servers.joining"))
    setBusy(false)
    if (started) close()
  }

  if (question) {
    return (
      <SwitchDialog
        open
        always
        from={question.from}
        to={question.name}
        close={() => setQuestion(null)}
        confirm={() => {
          setQuestion(null)
          void joinServer(question.id, t("servers.switching", { name: question.name }))
        }}
      />
    )
  }

  return (
    <Dialog
      open={shown !== null}
      onOpenChange={(open) => !open && close()}
      eyebrow={t("servers.link.eyebrow")}
      title={server ? t("servers.link.title", { name: server.name }) : t("servers.link.loading")}
      description={server && running ? t("servers.link.body") : undefined}
      footer={
        <>
          {running && (
            <Button variant="primary" onClick={() => void join()} disabled={busy}>
              {busy && <Spinner className="size-3.5" />}
              {t("servers.join")}
            </Button>
          )}
          <Button variant="ghost" onClick={close}>
            {running ? t("servers.link.cancel") : t("common.close")}
          </Button>
        </>
      }
    >
      {!server && !shown?.error ? (
        <div className="flex items-center gap-2 pb-2 text-secondary text-fg-3">
          <Spinner className="size-3.5" />
          {t("servers.link.loading")}
        </div>
      ) : shown?.error ? (
        <p className="pb-2 text-secondary text-fg-2">{shown.error}</p>
      ) : server ? (
        <div className="flex items-center justify-between gap-4 rounded-lg bg-fill-1 px-4 py-3">
          <div className="min-w-0">
            <p className="truncate text-lead font-semibold text-fg">{server.name}</p>
            <p className="mt-0.5 truncate text-secondary text-fg-3">
              {server.owner ? t("servers.link.by", { owner: server.owner }) : null}
              {!running && <span className="text-warn"> · {t("servers.link.offline")}</span>}
            </p>
          </div>
          {running && (
            <span className="flex shrink-0 items-center gap-1.5 text-secondary text-fg-2 tabular-nums">
              <Users className="size-3.5 text-fg-3" />
              {t("servers.players", { players: String(server.players), max: String(server.max_players) })}
            </span>
          )}
        </div>
      ) : null}
    </Dialog>
  )
}
