import { PAGE_COLUMN } from "@/lib/layout"
import { Copy, RefreshCw, Search, ServerOff } from "lucide-react"
import { useCallback, useEffect, useRef, useState } from "react"
import { toast } from "sonner"
import { Button } from "@/components/ui/button"
import { FlatGroups, Group } from "@/components/ui/group"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { copyText, publicServers } from "@/lib/api"
import { joinServer } from "./connect-link"
import type { ServerListing } from "@/lib/types"
import { cn } from "@/lib/utils"

/** Every page's column (lib/layout.ts). */
const COLUMN = PAGE_COLUMN

/**
 * Servers: the portal's public list (romevi/servers.rs), busiest first. Servers are listed while
 * they run with a license key; the list refreshes when the page opens and on Refresh.
 */
export function ServersView() {
  const t = useT()
  const [query, setQuery] = useState("")
  const [servers, setServers] = useState<ServerListing[] | null>(null)
  const [total, setTotal] = useState(0)
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  // Only the newest request may write: a slow answer for an older search is dropped.
  const latest = useRef(0)

  const load = useCallback(async (text: string, offset: number) => {
    const id = ++latest.current
    setBusy(true)
    try {
      const page = await publicServers(text, offset)
      if (id !== latest.current) return
      setServers((list) => (offset === 0 ? page.servers : [...(list ?? []), ...page.servers]))
      setTotal(page.total)
      setError(null)
    } catch (reason) {
      if (id !== latest.current) return
      setError(typeof reason === "string" ? reason : t("servers.failed"))
    } finally {
      if (id === latest.current) setBusy(false)
    }
  }, [t])

  useEffect(() => {
    const timer = window.setTimeout(() => void load(query, 0), query ? 300 : 0)
    return () => window.clearTimeout(timer)
  }, [query, load])

  const players = servers?.reduce((n, s) => n + s.players, 0) ?? 0

  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6 shrink-0" />
      <header className={cn(COLUMN, "flex items-start justify-between gap-6")}>
        <div className="min-w-0">
          <h2 className="font-display text-section font-semibold text-fg">{t("servers.title")}</h2>
          <p className="mt-1 text-secondary text-fg-3">{t("servers.description")}</p>
        </div>
        <Button size="sm" variant="ghost" className="mt-0.5" onClick={() => void load(query, 0)} disabled={busy}>
          {busy ? <Spinner className="size-3.5" /> : <RefreshCw />}
          {t("servers.refresh")}
        </Button>
      </header>
      <div className={cn(COLUMN, "space-y-6 pt-8 pb-12")}>
        <div className="flex items-center gap-4">
          <div className="relative w-[320px] max-w-full">
            <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" strokeWidth={1.75} />
            <Input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={t("servers.search")}
              aria-label={t("servers.search")}
              maxLength={64}
              className="pl-9"
            />
          </div>
          {servers && servers.length > 0 && (
            <span className="text-secondary text-fg-3 tabular-nums">{t("servers.summary", { servers: String(total), players: String(players) })}</span>
          )}
        </div>
        {error && !servers ? (
          <Quiet title={t("servers.failed")} body={error} />
        ) : !servers ? (
          <Loading />
        ) : servers.length === 0 ? (
          query ? <Quiet title={t("servers.noMatch.title")} body={t("servers.noMatch.body")} /> : <Quiet title={t("servers.empty.title")} body={t("servers.empty.body")} />
        ) : (
          <FlatGroups>
            <Group>
              {servers.map((s) => (
                <Row key={s.id} server={s} />
              ))}
            </Group>
            {servers.length < total && (
              <div className="flex justify-center">
                <Button size="sm" onClick={() => void load(query, servers.length)} disabled={busy}>
                  {t("servers.more")}
                </Button>
              </div>
            )}
          </FlatGroups>
        )}
      </div>
    </div>
  )
}

/** One server: name and its tags, then where it is and what it runs; players on the right. */
function Row({ server }: { server: ServerListing }) {
  const t = useT()
  const address = `${server.address}:${server.port}`
  const full = server.max_players > 0 && server.players >= server.max_players
  const [joining, setJoining] = useState(false)
  const join = async () => {
    setJoining(true)
    await joinServer(server.id, t("servers.joining"))
    setJoining(false)
  }
  const copy = async () => {
    try {
      await copyText(address)
      toast.success(t("servers.copied"))
    } catch {
      toast.error(t("servers.copyFailed"))
    }
  }
  return (
    <div className="flex min-h-16 items-center gap-6 py-[14px]">
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="truncate text-lead font-semibold text-fg">{server.name}</span>
          {server.tags.slice(0, 3).map((tag) => (
            <span key={tag} className="hidden h-[18px] shrink-0 items-center rounded-[4px] border border-line-2 px-1.5 text-[11px] text-fg-3 sm:inline-flex">
              {tag}
            </span>
          ))}
        </div>
        <div className="mt-1 truncate text-secondary text-fg-3">
          <span className="font-mono">{address}</span>
          {server.description && <> · {server.description}</>}
        </div>
      </div>
      <div className="shrink-0 text-right">
        <div className={cn("text-lead font-semibold tabular-nums", full ? "text-warn" : "text-fg")}>
          {t("servers.players", { players: String(server.players), max: String(server.max_players) })}
        </div>
        <div className="text-[12px] leading-[16px] text-fg-3">{t("servers.playersLabel")}</div>
      </div>
      <Tooltip label={t("servers.copyAddress")}>
        <Button size="icon-sm" variant="ghost" aria-label={t("servers.copyAddress")} onClick={() => void copy()}>
          <Copy />
        </Button>
      </Tooltip>
      <Button size="sm" variant="primary" onClick={() => void join()} disabled={joining || full} className="min-w-[72px]">
        {joining ? <Spinner className="size-3.5" /> : t("servers.join")}
      </Button>
    </div>
  )
}

/** Empty and error states: one quiet icon, a title, a line. */
function Quiet({ title, body }: { title: string; body: string }) {
  return (
    <div className="mx-auto flex max-w-[440px] flex-col items-center py-16 text-center">
      <ServerOff className="mb-4 size-8 text-fg-4" strokeWidth={1.5} aria-hidden />
      <h3 className="font-display text-section font-semibold text-fg">{title}</h3>
      <p className="mt-1 text-body text-fg-3">{body}</p>
    </div>
  )
}

/** Skeleton rows shaped like the real ones. */
function Loading() {
  return (
    <div className="divide-y divide-line border-y border-line" aria-busy="true">
      {[0, 1, 2].map((i) => (
        <div key={i} className="flex h-16 items-center gap-6">
          <div className="flex-1 space-y-2">
            <div className="h-4 w-48 animate-pulse rounded-md bg-fill-2 motion-reduce:animate-none" />
            <div className="h-3 w-64 animate-pulse rounded-md bg-fill-2/60 motion-reduce:animate-none" />
          </div>
          <div className="h-5 w-10 animate-pulse rounded-md bg-fill-2 motion-reduce:animate-none" />
        </div>
      ))}
    </div>
  )
}
