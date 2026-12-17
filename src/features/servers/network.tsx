// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Users } from "lucide-react"
import { useEffect, useState } from "react"
import { create } from "zustand"
import { lanServers } from "@/api/servers"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { ServerIcon } from "@/components/ui/picture"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { LocalServer } from "@/lib/types"
import { joinInvite } from "./connect-link"
import { JoinButton } from "./parts"

/** How often Servers asks the home network while it shows (each look takes about half a second). */
export const LAN_POLL_MS = 5_000
/** The longest invite code the field takes: twelve characters with dashes and a few spaces. */
const CODE_MAX = 32

/**
 * The ROME VI servers on the home network and this PC (romevi/lan.rs), for Servers' "On this
 * network" entries: whatever answers the launcher's question within about half a second.
 */
interface LanState {
  servers: LocalServer[]
  look(): Promise<void>
}

let looking: Promise<void> | null = null

export const useLanServers = create<LanState>((set) => ({
  servers: [],
  look: () => {
    looking ??= lanServers()
      .then((servers) => set({ servers }))
      .catch(() => set({ servers: [] }))
      .finally(() => {
        looking = null
      })
    return looking
  },
}))

/** While Servers shows: asks now, then every few seconds while the window is visible. */
function useLanPolling() {
  const look = useLanServers((s) => s.look)
  useEffect(() => {
    void look()
    const timer = setInterval(() => {
      if (document.visibilityState === "visible") void look()
    }, LAN_POLL_MS)
    return () => clearInterval(timer)
  }, [look])
}

/** "On this network": the servers that answered, kept current while Servers shows. */
export function NetworkEntries({ localId }: { localId: string | null }) {
  useLanPolling()
  return <NetworkList servers={useLanServers((s) => s.servers)} localId={localId} />
}

/** The servers that answered, but the one already shown as On this PC (`localId`). */
export function NetworkList({ servers: all, localId }: { servers: LocalServer[]; localId: string | null }) {
  const t = useT()
  const servers = all.filter((server) => server.id !== localId)
  if (!servers.length) return null
  return (
    <section className="mb-8" aria-labelledby="servers-lan">
      <h3 id="servers-lan" className="mb-2 text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">
        {t("servers.lan.title")}
      </h3>
      <div className="@container overflow-hidden rounded-lg border border-line bg-fill-1">
        {servers.map((server) => (
          <NetworkRow key={server.address} server={server} />
        ))}
      </div>
    </section>
  )
}

/** One server on the home network: its own name, players and address; Join pins the key it announced. */
function NetworkRow({ server }: { server: LocalServer }) {
  const t = useT()
  const crowded = server.capacity > 0 && server.players >= server.capacity
  return (
    <div className="flex items-center gap-4 border-b border-line px-5 py-3.5 last:border-b-0">
      <ServerIcon name={server.name} url={server.page?.icon_url ?? null} />
      <div className="min-w-0 flex-1">
        <div className="truncate font-medium text-fg">{server.name}</div>
        <div className="mt-0.5 flex min-w-0 items-center gap-2 text-secondary text-fg-3">
          <span className="min-w-0 truncate">{t("servers.lan.line")}</span>
          {server.mode && <span className="hidden shrink-0 whitespace-nowrap @md:inline">· {server.mode}</span>}
        </div>
      </div>
      <div className="hidden shrink-0 items-center gap-1.5 text-body tabular-nums @lg:flex">
        <Users className="size-3.5 text-fg-3" />
        {server.players}
        <span className="text-fg-4">/ {server.capacity}</span>
      </div>
      <code className="hidden shrink-0 font-mono text-caption text-fg-3 tabular-nums @3xl:block">{server.address}</code>
      <JoinButton id={null} lan={server.address} full={crowded} />
    </div>
  )
}

/** "Join with a code": an invite code a server's owner gave, joined even when their port is not open. */
export function InviteForm() {
  const t = useT()
  const [code, setCode] = useState("")
  const [joining, setJoining] = useState(false)
  const join = async () => {
    if (!code.trim() || joining) return
    setJoining(true)
    if (await joinInvite(code, t("servers.joining"))) setCode("")
    setJoining(false)
  }
  return (
    <section className="mb-8" aria-labelledby="servers-invite">
      <h3 id="servers-invite" className="mb-2 text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">
        {t("servers.invite.title")}
      </h3>
      <form
        className="flex max-w-md items-center gap-2"
        onSubmit={(event) => {
          event.preventDefault()
          void join()
        }}
      >
        <Input
          className="font-mono uppercase"
          aria-label={t("servers.invite.label")}
          placeholder={t("servers.invite.placeholder")}
          value={code}
          maxLength={CODE_MAX}
          spellCheck={false}
          autoComplete="off"
          onChange={(event) => setCode(event.target.value)}
        />
        <Button type="submit" size="sm" variant="primary" className="min-w-[72px]" disabled={joining || !code.trim()}>
          {joining ? <Spinner className="size-3.5 text-white" /> : t("servers.invite.join")}
        </Button>
      </form>
      <p className="mt-1.5 text-caption text-fg-4">{t("servers.invite.hint")}</p>
    </section>
  )
}
