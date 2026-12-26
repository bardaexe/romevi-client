// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ShieldQuestion, Users, X } from "lucide-react"
import { useEffect, useState } from "react"
import { forgetAddress } from "@/api/play"
import { lookAtAddress, recentAddresses } from "@/api/servers"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { onServer } from "@/lib/play"
import type { AddressFound, RecentAddress } from "@/lib/types"
import { useStore } from "@/state/store"
import { joinAddress, joinServer } from "./connect-link"

/** The field's name for its label. */
const FIELD = "direct-connect-address"
/** The longest text the field takes: a server's link with room to spare. */
const TEXT_MAX_LENGTH = 512

type Server = Extract<AddressFound, { kind: "server" }>

/**
 * Direct connect: one field for an address or a server's link, and the addresses joined last. The
 * launcher looks first (online/direct.rs), sending nothing of the player's; a server nobody
 * vouches for is joined only after the player said so here.
 */
export function DirectConnectDialog({ close }: { close(): void }) {
  const t = useT()
  const [text, setText] = useState("")
  const [recent, setRecent] = useState<RecentAddress[]>([])
  const [looking, setLooking] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [asked, setAsked] = useState<Server | null>(null)
  const from = useStore((s) => onServer(s.snap?.play ?? null)?.name ?? null)
  const busy = useStore((s) => !!s.snap?.play && !s.snap.play.can_switch)

  useEffect(() => {
    let live = true
    recentAddresses()
      .then((all) => live && setRecent(all))
      .catch(() => {})
    return () => {
      live = false
    }
  }, [])

  const starting = (name: string) => t(from ? "servers.switching" : "servers.joining", { name })
  const look = async (typed: string) => {
    if (!typed.trim() || looking || busy) return
    setText(typed)
    setError(null)
    setLooking(true)
    try {
      const found = await lookAtAddress(typed)
      if (found.kind === "server" && found.question) return setAsked(found)
      // The other questions of a join (what is recorded, other mods) come as dialogs of their own.
      close()
      if (found.kind === "listed") await joinServer(found.id, starting(t("servers.direct.server")))
      else await joinAddress(found.address, null, starting(found.name))
    } catch (failed) {
      setError(String(failed))
    } finally {
      setLooking(false)
    }
  }
  const forget = async (address: string) => {
    setRecent((all) => all.filter((known) => known.address !== address))
    await forgetAddress(address).catch(() => {})
  }

  if (asked) {
    return (
      <TrustDialog
        server={asked}
        close={close}
        agree={(fingerprint) => {
          close()
          void joinAddress(asked.address, fingerprint, starting(asked.name))
        }}
      />
    )
  }
  return (
    <Dialog open onOpenChange={(open) => !open && close()} title={t("servers.direct.title")} description={t("servers.direct.text")}>
      <form
        className="flex gap-2"
        onSubmit={(event) => {
          event.preventDefault()
          void look(text)
        }}
      >
        <label htmlFor={FIELD} className="sr-only">
          {t("servers.direct.field")}
        </label>
        <Input
          id={FIELD}
          className="flex-1 font-mono"
          placeholder="192.168.1.20:46060"
          value={text}
          onChange={(event) => {
            setText(event.target.value)
            setError(null)
          }}
          maxLength={TEXT_MAX_LENGTH}
          autoComplete="off"
          aria-invalid={error !== null}
        />
        <Button type="submit" variant="primary" className="min-w-[88px]" disabled={!text.trim() || looking || busy}>
          {looking ? <Spinner className="size-3.5 text-white" /> : t(from ? "servers.switch" : "servers.join")}
        </Button>
      </form>
      <p role="status" className={error ? "mt-3 text-secondary text-warn" : "mt-3 text-secondary text-fg-3"}>
        {error ?? (looking ? t("servers.direct.looking") : from ? t("servers.direct.leaves", { from }) : t("servers.direct.port"))}
      </p>
      {recent.length > 0 && (
        <section className="mt-5 pb-3" aria-labelledby="direct-recent">
          <h3 id="direct-recent" className="mb-1 text-caption text-fg-3">
            {t("servers.direct.recent")}
          </h3>
          <ul className="-mx-2">
            {recent.map((known) => (
              <li key={known.address} className="flex items-center rounded-md transition-colors duration-150 hover:bg-fill-2">
                <button type="button" className="flex min-w-0 flex-1 cursor-pointer items-baseline gap-3 px-2 py-2 text-left" onClick={() => void look(known.address)} disabled={looking || busy}>
                  <span className="min-w-0 truncate text-body text-fg">{known.name}</span>
                  <code className="shrink-0 font-mono text-caption text-fg-3">{known.address}</code>
                </button>
                <button type="button" className="grid size-8 shrink-0 cursor-pointer place-items-center text-fg-4 hover:text-fg" aria-label={t("servers.direct.forget", { address: known.address })} onClick={() => void forget(known.address)}>
                  <X className="size-3.5" />
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </Dialog>
  )
}

/** Nobody can say whose server this is, or it is not the one it was: joined only after a yes. */
export function TrustDialog({ server, close, agree }: { server: Server; close(): void; agree(fingerprint: string): void }) {
  const t = useT()
  const question = server.question
  if (!question) return null
  const changed = question.why === "changed"
  // The same key again: what changed is that the server no longer names its page on the portal.
  const sameKey = changed && question.before === question.fingerprint
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && close()}
      title={t(changed ? "servers.direct.changed.title" : "servers.direct.unknown.title")}
      description={t(sameKey ? "servers.direct.changed.noPortal" : changed ? "servers.direct.changed.text" : "servers.direct.unknown.text")}
      footer={
        <>
          <Button variant="primary" onClick={close}>
            {t("common.cancel")}
          </Button>
          <Button variant="ghost" onClick={() => agree(question.fingerprint)}>
            {t("servers.direct.joinAnyway")}
          </Button>
        </>
      }
    >
      <div className="flex items-center gap-4 rounded-lg bg-fill-1 px-4 py-3">
        <ShieldQuestion className="size-5 shrink-0 text-warn" strokeWidth={1.75} aria-hidden />
        <div className="min-w-0 flex-1">
          <p className="truncate text-lead font-semibold text-fg">{server.name}</p>
          <code className="mt-0.5 block truncate font-mono text-caption text-fg-3">{server.address}</code>
        </div>
        <span className="flex shrink-0 items-center gap-1.5 text-secondary text-fg-2 tabular-nums">
          <Users className="size-3.5 text-fg-3" />
          {t("servers.players", { players: String(server.players), max: String(server.capacity) })}
        </span>
      </div>
      <dl className="mt-4 grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1.5 text-secondary" data-selectable>
        {question.why === "changed" && !sameKey && (
          <>
            <dt className="text-fg-3">{t("servers.direct.before")}</dt>
            <dd className="font-mono text-fg-3">{question.before}</dd>
          </>
        )}
        <dt className="text-fg-3">{t(changed && !sameKey ? "servers.direct.now" : "servers.direct.fingerprint")}</dt>
        <dd className="font-mono text-fg">{question.fingerprint}</dd>
      </dl>
      <p className="mt-3 text-caption text-fg-3">{t("servers.direct.compare")}</p>
    </Dialog>
  )
}
