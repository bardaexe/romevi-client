// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { PAGE_COLUMN } from "@/lib/layout"
import { Search, Users } from "lucide-react"
import { lazy, Suspense, useEffect, useMemo, useState } from "react"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Country, ServerIcon } from "@/components/ui/picture"
import { Spinner } from "@/components/ui/spinner"
import { formatNumber, useT } from "@/i18n"
import { countryName } from "@/lib/regions"
import type { LocalServer, ServerListing } from "@/lib/types"
import { cn } from "@/lib/utils"
import { AntiCheatNotice } from "@/features/shared/anti-cheat"
import { PcCheckNotice } from "@/features/shared/pc-check"
import { Updating, useOld } from "@/features/shared/updating"
import { CopyButton, Empty, JoinButton } from "./parts"
import { useLocalServer, useLocalServerPolling } from "./local-server"
import { DirectConnectButton } from "./direct-connect"
import { NetworkList, useLanPolling, useLanServers } from "./network"
import { useOpenServer } from "./open-server"
import { useServerList } from "./server-list"

/** A server's own page, a file of its own: the list shows first. */
const ServerPage = lazy(() => import("./server-page").then((loaded) => ({ default: loaded.ServerPage })))

/** How many of the most used tags the filter offers. */
const TAGS_SHOWN = 12
/** How many tags a server's row shows. */
const ROW_TAGS = 3

/** Every page's column (lib/layout.ts). */
const COLUMN = PAGE_COLUMN
/** The list is read again this often while it is on screen, as the portal's page does. */
const REFRESH_MS = 15_000

/**
 * Servers: the portal's public list (romevi/servers.rs), laid out as the portal's own server list
 * (romevi-portal web/src/pages/browse.tsx): busiest first, searched and filtered by tag here. A
 * row opens the server's page (server-page.tsx); Join starts the game into it.
 */
export function ServersView() {
  const open = useOpenServer((s) => s.id)
  const list = useListPolling()
  useLocalServerPolling()
  useLanPolling()
  const local = useLocalServer((s) => s.server)
  const network = useLanServers((s) => s.servers)
  if (!open) return <ServerList {...list} local={local} network={network} />
  const onThisPc = local?.page && local.id === open ? local.page : null
  const near = network.find((server) => server.page && server.id === open)
  return (
    <Suspense>
      <ServerPage id={open} local={onThisPc} lan={onThisPc ? null : near} />
    </Suspense>
  )
}

type List = Pick<ReturnType<typeof useServerList.getState>, "servers" | "at" | "error" | "busy" | "load">

/** The list (server-list.ts): the last known when Servers opens, read again then and every 15 seconds while it shows. */
function useListPolling(): List {
  const list = useServerList()
  const { open, load } = list
  useEffect(() => {
    void open()
    const seen = () => document.visibilityState === "visible" && void load()
    const timer = window.setInterval(seen, REFRESH_MS)
    // Seen again after a while: at once, not at the next turn.
    document.addEventListener("visibilitychange", seen)
    return () => {
      window.clearInterval(timer)
      document.removeEventListener("visibilitychange", seen)
    }
  }, [open, load])
  return list
}

/** The page: the server on this PC (`local`) when one answers, those on the home network, then
 * the portal's list. */
export function ServerList({ servers: all, at, error, busy, load, local, network }: List & { local: LocalServer | null; network: LocalServer[] }) {
  const t = useT()
  const [query, setQuery] = useState("")
  const [tag, setTag] = useState<string | null>(null)
  // A server on this PC or this network with its portal page is shown once, under On this PC or On
  // this network, where Join reaches it; the header's numbers still count it.
  const servers = useMemo(() => {
    const near = new Set([local, ...network].map((server) => server?.page?.id))
    return all?.filter((server) => !near.has(server.id)) ?? null
  }, [all, local, network])

  const tags = useMemo(() => {
    const counts = new Map<string, number>()
    for (const server of servers ?? []) for (const tag of server.tags) counts.set(tag, (counts.get(tag) ?? 0) + 1)
    return [...counts.entries()]
      .sort((a, b) => b[1] - a[1])
      .slice(0, TAGS_SHOWN)
      .map(([x]) => x)
  }, [servers])
  const shown = useMemo(() => {
    const needle = query.trim().toLowerCase()
    return (servers ?? []).filter(
      (server) =>
        (!tag || server.tags.includes(tag)) &&
        (!needle ||
          server.name.toLowerCase().includes(needle) ||
          server.owner.toLowerCase().includes(needle) ||
          server.description.toLowerCase().includes(needle) ||
          (countryName(server.region) ?? "").toLowerCase().includes(needle)),
    )
  }, [servers, query, tag])
  // Numbers from before are drawn as such.
  const old = useOld(at)
  const players = (all ?? []).reduce((n, s) => n + s.players, 0)

  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6 shrink-0" />
      <header className={cn(COLUMN, "flex items-end justify-between gap-6")}>
        <div className="min-w-0">
          <div className="flex items-baseline gap-3">
            <h2 className="font-display text-section font-semibold text-fg">{t("servers.title")}</h2>
            <Updating at={at} busy={busy} />
          </div>
          <p className="mt-1 max-w-[680px] text-secondary text-fg-3">{t("servers.description")}</p>
        </div>
        <div className="flex shrink-0 gap-6 text-right">
          <Stat label={t("servers.stats.servers")} value={all && all.length} old={old} />
          <Stat label={t("servers.stats.players")} value={all && players} old={old} />
        </div>
      </header>
      <div className={cn(COLUMN, "pt-8 pb-12")}>
        <AntiCheatNotice />
        <PcCheckNotice />
        {local && <LocalEntry server={local} />}
        <NetworkList servers={network} localId={local?.id ?? null} />
        <div className="mb-4 flex flex-wrap items-center gap-3">
          <div className="flex max-w-[560px] min-w-[min(100%,360px)] flex-1 gap-3">
            <div className="relative min-w-0 flex-1">
              <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" strokeWidth={1.75} />
              <Input className="pl-9" placeholder={t("servers.search")} aria-label={t("servers.search")} value={query} onChange={(e) => setQuery(e.target.value)} maxLength={64} />
            </div>
            <DirectConnectButton />
          </div>
          {tags.length > 0 && (
            <div className="flex flex-wrap gap-1.5">
              {tags.map((tagName) => (
                <button
                  key={tagName}
                  onClick={() => setTag(tag === tagName ? null : tagName)}
                  aria-pressed={tag === tagName}
                  className={cn(
                    "h-7 cursor-pointer rounded-md border px-2.5 text-caption transition-colors duration-150 active:translate-y-px",
                    tag === tagName ? "border-transparent bg-fill-4 text-fg" : "border-line text-fg-3 hover:bg-fill-2 hover:text-fg",
                  )}
                >
                  {tagName}
                </button>
              ))}
            </div>
          )}
        </div>
        <div className="@container overflow-hidden rounded-lg border border-line bg-fill-1">
          {!servers && error ? (
            <Empty title={t("servers.failed")} body={error}>
              <Button size="sm" onClick={() => void load()} disabled={busy}>
                {busy && <Spinner className="size-3.5" />}
                {t("servers.retry")}
              </Button>
            </Empty>
          ) : !servers ? (
            <Loading />
          ) : shown.length ? (
            shown.map((s) => <Row key={s.id} server={s} old={old} />)
          ) : servers.length ? (
            <Empty title={t("servers.noMatch.title")} body={t("servers.noMatch.body")} />
          ) : (
            <Empty title={t("servers.empty.title")} body={t("servers.empty.body")} />
          )}
        </div>
      </div>
    </div>
  )
}

function Stat({ label, value, old }: { label: string; /** Null until the list is there. */ value: number | null; old: boolean }) {
  return (
    <div>
      <div className="text-caption text-fg-3">{label}</div>
      <div className={cn("text-[20px] leading-[28px] font-semibold tabular-nums", old ? "text-fg-4" : "text-fg")}>{value === null ? "\u2013" : formatNumber(value)}</div>
    </div>
  )
}

/** One server, as a row of the portal's list; the whole row opens its page, Join starts the game. `old`: its
 * players are from before, so it may have room again. */
function Row({ server, old }: { server: ServerListing; old: boolean }) {
  const t = useT()
  const show = useOpenServer((x) => x.show)
  const crowded = !old && server.max_players > 0 && server.players >= server.max_players
  return (
    // [content-visibility:auto]: rows far off screen cost nothing, as the portal's virtual list.
    <div className="group relative flex items-center gap-4 border-b border-line px-5 py-3.5 transition-colors duration-150 [contain-intrinsic-size:auto_68px] [content-visibility:auto] last:border-b-0 hover:bg-fill-1">
      <button className="absolute inset-0 cursor-pointer focus-visible:-outline-offset-2" aria-label={server.name} onClick={() => show(server.id)} />
      <ServerIcon name={server.name} url={server.icon_url} />
      <div className="min-w-0 flex-1">
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate font-medium text-fg">{server.name}</span>
          {/* The country by its flag alone; its name is in the tooltip and for screen readers. */}
          {server.region && <Country code={server.region} nameless className="shrink-0" />}
        </div>
        <div className="mt-0.5 flex min-w-0 items-center gap-2 text-secondary text-fg-3">
          <span className="min-w-0 truncate">{t("servers.by", { owner: server.owner })}</span>
          {server.game_mode && <span className="hidden shrink-0 whitespace-nowrap @md:inline">· {server.game_mode}</span>}
          {server.tags.slice(0, ROW_TAGS).map((tag) => (
            <span key={tag} className="hidden h-[18px] shrink-0 items-center rounded-[4px] border border-line-2 px-1.5 text-[11px] @xl:inline-flex">
              {tag}
            </span>
          ))}
        </div>
      </div>
      <Players players={server.players} max={server.max_players} old={old} />
      <Address value={`${server.address}:${server.port}`} />
      <JoinButton id={server.id} name={server.name} full={crowded} />
    </div>
  )
}

/**
 * The server running on this PC (local-server.ts), above the list in a card of its own: a row
 * like the list's. The players, slots and address are the server's own answer; when it names a
 * portal id the portal lists, its logo, name, country and tags come from its portal page,
 * and the row opens that page like a listed row. Without one it opens nothing. It goes when the
 * server stops answering.
 */
function LocalEntry({ server }: { server: LocalServer }) {
  const t = useT()
  const show = useOpenServer((x) => x.show)
  const page = server.page
  const crowded = server.capacity > 0 && server.players >= server.capacity
  return (
    <section className="mb-8" aria-labelledby="servers-local">
      <h3 id="servers-local" className="mb-2 text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">
        {t("servers.local.title")}
      </h3>
      <div className="@container overflow-hidden rounded-lg border border-line bg-fill-1">
        <div className={cn("relative flex items-center gap-4 px-5 py-3.5", page && "transition-colors duration-150 hover:bg-fill-1")}>
          {page && <button className="absolute inset-0 cursor-pointer focus-visible:-outline-offset-2" aria-label={server.name} onClick={() => show(server.id)} />}
          <ServerIcon name={server.name} url={page?.icon_url ?? null} />
          <div className="min-w-0 flex-1">
            <div className="flex min-w-0 items-center gap-2">
              <span className="truncate font-medium text-fg">{server.name}</span>
              {page?.region && <Country code={page.region} nameless className="shrink-0" />}
            </div>
            <div className="mt-0.5 flex min-w-0 items-center gap-2 text-secondary text-fg-3">
              <span className="min-w-0 truncate">{t("servers.local.line")}</span>
              {server.mode && <span className="hidden shrink-0 whitespace-nowrap @md:inline">· {server.mode}</span>}
              {page?.tags.slice(0, ROW_TAGS).map((tag) => (
                <span key={tag} className="hidden h-[18px] shrink-0 items-center rounded-[4px] border border-line-2 px-1.5 text-[11px] @xl:inline-flex">
                  {tag}
                </span>
              ))}
            </div>
          </div>
          <Players players={server.players} max={server.capacity} />
          <Address value={server.address} />
          <JoinButton id={null} name={server.name} full={crowded} />
        </div>
      </div>
    </section>
  )
}

/** Players over capacity with a 4 px bar, `warn` from 90 %; drops out on a narrow list. Faint when `old`. */
function Players({ players, max, old = false }: { players: number; max: number; old?: boolean }) {
  const full = max > 0 ? players / max : 0
  return (
    <div className={cn("hidden w-28 shrink-0 @lg:block", old && "opacity-45")}>
      <div className="mb-1 flex items-center justify-end gap-1.5 text-body tabular-nums">
        <Users className="size-3.5 text-fg-3" />
        {players}
        <span className="text-fg-4">/ {max}</span>
      </div>
      <div className="h-1 overflow-hidden rounded-full bg-fill-2">
        <div className={cn("h-full origin-left rounded-full", full >= 0.9 ? "bg-warn" : "bg-ok")} style={{ transform: `scaleX(${Math.min(1, full)})` }} />
      </div>
    </div>
  )
}

/** The address in a mono pill with a copy button; drops out on a narrower list. */
function Address({ value }: { value: string }) {
  const t = useT()
  return (
    <div className="relative z-10 hidden shrink-0 items-center gap-1 rounded-lg border border-line bg-page py-0.5 pr-0.5 pl-2.5 @3xl:flex">
      <code className="font-mono text-caption text-fg-3 tabular-nums">{value}</code>
      <CopyButton value={value} label={t("servers.copyAddress")} className="size-7" />
    </div>
  )
}

/** Skeleton rows shaped like the real ones: the overlay's opening (social.html) has the same. */
function Loading() {
  return (
    <div aria-busy="true">
      {[0, 1, 2, 3, 4].map((i) => (
        <div key={i} className="flex animate-pulse items-center gap-4 border-b border-line px-5 py-3.5 last:border-b-0 motion-reduce:animate-none">
          <div className="size-10 rounded-lg bg-fill-2" />
          <div className="flex-1 space-y-2.5">
            <div className="h-3 w-40 rounded-xs bg-fill-2" />
            <div className="h-2.5 w-56 rounded-xs bg-fill-2" />
          </div>
          <div className="h-8 w-[72px] rounded-md bg-fill-2" />
        </div>
      ))}
    </div>
  )
}
