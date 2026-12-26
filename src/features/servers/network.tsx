// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Users } from "lucide-react"
import { useEffect } from "react"
import { create } from "zustand"
import { lanServers } from "@/api/servers"
import { ServerIcon } from "@/components/ui/picture"
import { useT } from "@/i18n"
import type { LocalServer } from "@/lib/types"
import { cn } from "@/lib/utils"
import { useOpenServer } from "./open-server"
import { JoinButton } from "./parts"

/** How often Servers asks the home network while it shows (each look takes about a second and a half). */
export const LAN_POLL_MS = 5_000

/**
 * The ROME VI servers on the home network and this PC (romevi/lan.rs), for Servers' "On this
 * network" entries: whatever answers the launcher's question within about a second and a half; one that misses a look or two stays.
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
export function useLanPolling() {
  const look = useLanServers((s) => s.look)
  useEffect(() => {
    void look()
    const timer = setInterval(() => {
      if (document.visibilityState === "visible") void look()
    }, LAN_POLL_MS)
    return () => clearInterval(timer)
  }, [look])
}

/** "On this network": the servers that answered, but the one already shown as On this PC (`localId`). */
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

/** One server on the home network: its own players and address; Join pins the key it announced. With a
 * page on the portal it shows its logo and name from there, and the row opens the page. */
function NetworkRow({ server }: { server: LocalServer }) {
  const t = useT()
  const show = useOpenServer((x) => x.show)
  const crowded = server.capacity > 0 && server.players >= server.capacity
  return (
    <div className={cn("relative flex items-center gap-4 border-b border-line px-5 py-3.5 last:border-b-0", server.page && "transition-colors duration-150 hover:bg-fill-1")}>
      {server.page && <button className="absolute inset-0 cursor-pointer focus-visible:-outline-offset-2" aria-label={server.name} onClick={() => show(server.id)} />}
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
      <JoinButton id={null} lan={server.address} name={server.name} full={crowded} />
    </div>
  )
}
