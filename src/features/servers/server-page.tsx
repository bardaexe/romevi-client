// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ArrowLeft, ArrowUpRight, Link2 } from "lucide-react"
import { useEffect, useState, type ReactNode } from "react"
import { toast } from "sonner"
import { copyText } from "@/api/clipboard"
import { openLink } from "@/api/links"
import { getServerInfo } from "@/api/play"
import { Button } from "@/components/ui/button"
import { Badge, Card, Country, LiveDot, Picture, ServerIcon } from "@/components/ui/picture"
import { formatNumber, intlLocale, useT } from "@/i18n"
import { PAGE_COLUMN } from "@/lib/layout"
import { countryName, webLink } from "@/lib/regions"
import type { LocalServer, ServerJoinable } from "@/lib/types"
import { isOverlay } from "@/lib/shell"
import { cn } from "@/lib/utils"
import { useStore } from "@/state/store"
import { onlineFor, useOpenServer } from "./open-server"
import { LeaveButton } from "./leave-button"
import { CopyIcon, Empty, JoinButton, playingHere } from "./parts"

/** How often an open server page reads the server again, in milliseconds. */
const REFRESH_MS = 15_000
/** How long a copy button shows it copied, in milliseconds. */
const COPIED_MS = 1600

type Loaded = { id: string; server: ServerJoinable | null; error: string | null }

/**
 * A server's page, as its owner set it on the portal, laid out as the portal's own page
 * (romevi-portal web/src/pages/server-page.tsx): the banner (5:1) on top, the icon over its foot,
 * About and Details, then Join and the numbers. Everything the owner wrote is shown as text; only
 * https details become links, opened in the browser.
 *
 * `local`: the page of the server running on this PC when this is it (local-server.ts), with its
 * own players and slots; Join starts the game into this PC, and the portal is not asked again.
 * `lan`: the same for a server on this network (network.tsx).
 */
export function ServerPage({ id, local = null, lan = null }: { id: string; local?: ServerJoinable | null; lan?: LocalServer | null }) {
  const t = useT()
  const [loaded, setLoaded] = useState<Loaded | null>(null)
  const near = local ?? lan?.page ?? null
  const isNear = near !== null
  useEffect(() => {
    if (isNear) return
    let live = true
    const load = () =>
      getServerInfo(id)
        .then((server) => live && setLoaded({ id, server, error: null }))
        .catch((error) => live && setLoaded((l) => (l?.id === id && l.server ? l : { id, server: null, error: String(error) })))
    void load()
    // The players and whether it runs, kept current while the page shows.
    const timer = window.setInterval(() => document.visibilityState === "visible" && void load(), REFRESH_MS)
    return () => {
      live = false
      window.clearInterval(timer)
    }
  }, [id, isNear])
  const current = near ? { id, server: near, error: null } : loaded?.id === id ? loaded : null

  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6 shrink-0" />
      <div className={cn(PAGE_COLUMN, "@container pb-12")}>
        <Back />
        {!current ? (
          <div aria-busy="true">
            <div className="aspect-[5/1] max-h-[300px] w-full animate-pulse rounded-xl bg-fill-2 motion-reduce:animate-none" />
            <div className="mt-6 h-8 w-64 animate-pulse rounded-md bg-fill-2 motion-reduce:animate-none" />
            <div className="mt-8 h-48 w-full animate-pulse rounded-md bg-fill-2 motion-reduce:animate-none" />
          </div>
        ) : !current.server ? (
          <Card>
            <Empty title={t("servers.page.notFound.title")} body={current.error ?? t("servers.page.notFound.body")} />
          </Card>
        ) : (
          <View server={current.server} local={local !== null} lan={lan?.address} />
        )}
      </div>
    </div>
  )
}

function Back() {
  const t = useT()
  const close = useOpenServer((s) => s.close)
  return (
    <button onClick={close} className="mb-6 inline-flex cursor-pointer items-center gap-1.5 pt-4 text-body text-fg-3 transition-colors duration-150 hover:text-fg">
      <ArrowLeft className="size-4 rtl:rotate-180" /> {t("servers.page.back")}
    </button>
  )
}

/** `local`: the server running on this PC, joined there (join_local); `lan`: the address of one on this
 * network, joined there (join_lan). */
function View({ server, local = false, lan }: { server: ServerJoinable; local?: boolean; lan?: string }) {
  const t = useT()
  const portal = useStore((s) => s.snap?.brand.portal ?? null)
  const here = useStore((s) => playingHere(s.snap?.play ?? null, local ? null : server.id, lan))
  const country = countryName(server.region)
  const running = server.online && !!server.address && !!server.port
  const full = running && server.max_players ? server.players / server.max_players : 0
  const since = server.online ? onlineFor(server.online_since, intlLocale()) : null

  return (
    <div>
      <div className={cn("relative overflow-hidden rounded-xl border border-line bg-fill-1", server.banner_url ? "aspect-[5/1] max-h-[300px] w-full" : "h-24 @lg:h-28")}>
        {server.banner_url ? (
          <Picture src={server.banner_url} width={1500} height={300} fetchPriority="high" className="size-full object-cover" />
        ) : (
          <div aria-hidden className="size-full bg-[radial-gradient(120%_140%_at_0%_0%,var(--color-accent-soft),transparent_60%)]" />
        )}
      </div>

      <div className="relative z-10 flex flex-col gap-4 px-1 @lg:flex-row @lg:items-end @lg:px-6">
        <ServerIcon name={server.name} url={server.icon_url} size="xl" className="-mt-10 ring-4 ring-page @lg:-mt-12" />
        <div className="min-w-0 flex-1 @lg:pb-1">
          <h1 className="font-display text-title font-semibold tracking-[-0.02em] break-words text-fg">{server.name}</h1>
          <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1.5 text-secondary text-fg-3">
            <span className="inline-flex items-center gap-1.5">
              <LiveDot live={server.online} /> {local ? t("servers.local.line") : lan ? t("servers.lan.line") : server.online ? t("servers.page.online") : t("servers.page.offline")}
            </span>
            <span>{t("servers.by", { owner: server.owner })}</span>
            {country && <Country code={server.region} />}
            {server.tags.map((tag) => (
              <Badge key={tag}>{tag}</Badge>
            ))}
          </div>
        </div>
      </div>

      <div className="mt-8 grid gap-6 @3xl:grid-cols-[minmax(0,1fr)_320px]">
        <div className="flex min-w-0 flex-col gap-6">
          <Card className="px-5 py-4">
            <h2 className="text-lead font-semibold text-fg">{t("servers.page.about")}</h2>
            {server.description ? (
              <p className="mt-2 max-w-[65ch] text-body break-words whitespace-pre-line text-fg-2">{server.description}</p>
            ) : (
              <p className="mt-2 text-body text-fg-4">{t("servers.page.noAbout")}</p>
            )}
          </Card>

          {server.details.length > 0 && (
            <Card className="overflow-hidden">
              <h2 className="border-b border-line px-5 py-4 text-lead font-semibold text-fg">{t("servers.page.details")}</h2>
              <dl className="divide-y divide-line">
                {server.details.map((detail, i) => (
                  <div key={`${detail.label}-${i}`} className="grid gap-1 px-5 py-3 sm:grid-cols-[180px_minmax(0,1fr)] sm:gap-4">
                    <dt className="truncate text-secondary text-fg-3">{detail.label}</dt>
                    <dd className="min-w-0 text-body break-words text-fg">
                      <DetailValue value={detail.value} />
                    </dd>
                  </div>
                ))}
              </dl>
            </Card>
          )}
        </div>

        {/* One column (a narrower window): Join and the numbers come first. */}
        <div className="order-first flex flex-col gap-6 @3xl:order-none">
          <Card className="flex flex-col gap-2 p-4">
            {running ? (
              <JoinButton id={local ? null : server.id} lan={lan} name={server.name} full={server.max_players > 0 && server.players >= server.max_players} size="lg" className="w-full" />
            ) : (
              <Button variant="primary" size="lg" className="w-full" disabled>
                {t("servers.page.offline")}
              </Button>
            )}
            {isOverlay && here && <LeaveButton className="w-full" />}
            {portal && (
              <div className={cn("grid gap-2", !isOverlay && "grid-cols-2")}>
                <CopyLink url={`${portal}/browse/${server.id}`} />
                {!isOverlay && (
                  <Button variant="ghost" onClick={() => openLink(`${portal}/browse/${server.id}`)}>
                    <ArrowUpRight /> {t("servers.page.openPortal")}
                  </Button>
                )}
              </div>
            )}
          </Card>

          <Card className="px-5 py-4">
            <dl className="grid grid-cols-2 gap-x-4 gap-y-5">
              <Stat label={t("servers.page.players")} wide>
                {server.online ? (
                  <>
                    <div className="flex items-baseline gap-1">
                      <span className="text-section font-semibold">{formatNumber(server.players)}</span>
                      <span className="text-fg-4">/ {formatNumber(server.max_players)}</span>
                    </div>
                    <div className="mt-2 h-1 overflow-hidden rounded-full bg-fill-2">
                      <div
                        className={cn("h-full origin-left rounded-full transition-transform duration-300 ease-out", full >= 0.9 ? "bg-warn" : "bg-ok")}
                        style={{ transform: `scaleX(${Math.min(1, full)})` }}
                      />
                    </div>
                  </>
                ) : (
                  <span className="text-fg-3">{t("servers.page.offline")}</span>
                )}
              </Stat>
              <Stat label={t("servers.page.peak")}>{formatNumber(server.peak_24h)}</Stat>
              <Stat label={t("servers.page.upvotes")}>{formatNumber(server.upvotes)}</Stat>
              <Stat label={t("servers.page.region")}>{country ? <Country code={server.region} className="max-w-full align-top" /> : "—"}</Stat>
              <Stat label={t("servers.page.onlineFor")}>{since ?? "—"}</Stat>
            </dl>
          </Card>
        </div>
      </div>
    </div>
  )
}

function Stat({ label, children, wide }: { label: string; children: ReactNode; wide?: boolean }) {
  return (
    <div className={cn("min-w-0", wide && "col-span-2")}>
      <dt className="text-caption text-fg-3">{label}</dt>
      <dd className="mt-1 truncate text-body text-fg tabular-nums">{children}</dd>
    </div>
  )
}

/** An https address becomes a link that opens in the browser; anything else stays text. */
function DetailValue({ value }: { value: string }) {
  const href = webLink(value)
  if (!href) return <>{value}</>
  return (
    <button onClick={() => openLink(href)} className="inline-flex max-w-full cursor-pointer items-center gap-1 text-accent-fg hover:underline">
      <span className="truncate">{value}</span>
      <ArrowUpRight className="size-3.5 shrink-0" aria-hidden />
    </button>
  )
}

/** Copies the server's page on the portal, to send to friends. */
function CopyLink({ url }: { url: string }) {
  const t = useT()
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const timer = setTimeout(() => setCopied(false), COPIED_MS)
    return () => clearTimeout(timer)
  }, [copied])
  return (
    <Button
      onClick={async () => {
        try {
          await copyText(url)
          setCopied(true)
        } catch {
          toast.error(t("servers.copyFailed"))
        }
      }}
    >
      <CopyIcon copied={copied} icon={Link2} />
      {copied ? t("servers.page.copied") : t("servers.page.copyLink")}
    </Button>
  )
}
