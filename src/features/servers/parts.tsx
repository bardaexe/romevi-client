// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Check, Copy, Globe } from "lucide-react"
import { useEffect, useState, type ReactNode } from "react"
import { toast } from "sonner"
import { copyText } from "@/api/clipboard"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { PlayState } from "@/lib/types"
import { cn } from "@/lib/utils"
import { useStore } from "@/state/store"
import { joinLan, joinLocal, joinServer } from "./connect-link"

/** How long a copy button shows it copied, in milliseconds. */
const COPIED_MS = 1600
/** Set once the player chose "Don't ask again" before a switch of servers. */
const SWITCH_ASK_OFF = "romevi.switch-ask-off"

// The pieces Servers' list and a server's page share.

/** Whether the game plays on this server now: by its portal id, its address on the home network,
 * or (`id` null without `lan`) the server on this PC. */
export function playingHere(play: PlayState | null, id: string | null, lan?: string): boolean {
  if (!play) return false
  if (lan) return play.address === lan
  return id === null ? play.local : play.server_id === id
}

/** Join: starts the build the player is on into the server (api/actions/play.rs join_channel);
 * `id` null: the server on this PC (join_local), or with `lan` the one on the home network there.
 * While the game plays on a server it reads Playing there and Switch on every other
 * (api/actions/switch.rs), asking once before it leaves. */
export function JoinButton({ id, full, lan, name, size = "sm", className }: { id: string | null; full: boolean; lan?: string; name: string; size?: "sm" | "lg"; className?: string }) {
  const t = useT()
  const play = useStore((s) => s.snap?.play ?? null)
  const [joining, setJoining] = useState(false)
  const [asking, setAsking] = useState(false)
  const here = playingHere(play, id, lan)
  const switching = !!play && !here
  const go = async () => {
    setJoining(true)
    const starting = t(switching ? "servers.switching" : "servers.joining", { name })
    await (lan ? joinLan(lan, starting) : id === null ? joinLocal(starting) : joinServer(id, starting))
    setJoining(false)
  }
  const label = here ? t("servers.playing") : full ? t("servers.full") : switching ? t("servers.switch") : t("servers.join")
  return (
    <>
      <Button
        size={size}
        variant="primary"
        className={cn("relative z-10", size === "sm" && "min-w-[72px]", className)}
        disabled={joining || full || here || (switching && !play.can_switch)}
        onClick={() => (switching && !localStorage.getItem(SWITCH_ASK_OFF) ? setAsking(true) : void go())}
      >
        {joining ? <Spinner className="size-3.5 text-white" /> : label}
      </Button>
      {play && (
        <SwitchDialog
          open={asking}
          from={play.name}
          to={name}
          close={() => setAsking(false)}
          confirm={(dontAsk) => {
            if (dontAsk) localStorage.setItem(SWITCH_ASK_OFF, "1")
            setAsking(false)
            void go()
          }}
        />
      )}
    </>
  )
}

/** "Leave {old} and join {new}?", asked before the first switch (until "Don't ask again"). */
function SwitchDialog({ open, from, to, close, confirm }: { open: boolean; from: string; to: string; close(): void; confirm(dontAsk: boolean): void }) {
  const t = useT()
  const [dontAsk, setDontAsk] = useState(false)
  return (
    <Dialog
      open={open}
      onOpenChange={(shown) => !shown && close()}
      title={t("servers.switchAsk.title", { from, to })}
      description={t("servers.switchAsk.body")}
      footer={
        <>
          <Button variant="primary" onClick={() => confirm(dontAsk)}>
            {t("servers.switch")}
          </Button>
          <Button variant="ghost" onClick={close}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <label className="flex cursor-pointer items-center gap-2.5 pb-2 text-body text-fg-2">
        <input type="checkbox" checked={dontAsk} onChange={(e) => setDontAsk(e.target.checked)} className="size-4" />
        {t("servers.switchAsk.dontAsk")}
      </label>
    </Dialog>
  )
}

/** Copies a value; its icon turns to a tick for a moment, as the portal's copy buttons do. */
export function CopyButton({ value, label, className }: { value: string; label: string; className?: string }) {
  const t = useT()
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const timer = setTimeout(() => setCopied(false), COPIED_MS)
    return () => clearTimeout(timer)
  }, [copied])
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className={cn("grid size-8 shrink-0 cursor-pointer place-items-center rounded-md text-fg-3 transition-colors duration-150 hover:bg-fill-2 hover:text-fg active:translate-y-px", className)}
      onClick={async () => {
        try {
          await copyText(value)
          setCopied(true)
        } catch {
          toast.error(t("servers.copyFailed"))
        }
      }}
    >
      <CopyIcon copied={copied} />
    </button>
  )
}

/** Cross-fade with a slight blur: the two icons never look like they overlap. */
export function CopyIcon({ copied, icon: Icon = Copy }: { copied: boolean; icon?: typeof Copy }) {
  return (
    <span className="relative size-4">
      <Icon className={cn("absolute inset-0 size-4 transition-[opacity,filter,scale] duration-200 ease-out", copied && "scale-75 opacity-0 blur-[2px]")} />
      <Check className={cn("absolute inset-0 size-4 text-ok transition-[opacity,filter,scale] duration-200 ease-out", !copied && "scale-75 opacity-0 blur-[2px]")} />
    </span>
  )
}

/** Empty and error states: one quiet icon, a title, a line, at most a button. */
export function Empty({ title, body, children }: { title: string; body: string; children?: ReactNode }) {
  return (
    <div className="mx-auto flex max-w-[440px] flex-col items-center px-6 py-14 text-center">
      <Globe className="mb-4 size-8 text-fg-4" strokeWidth={1.5} aria-hidden />
      <h3 className="font-display text-section font-semibold text-fg">{title}</h3>
      <p className="mt-1 text-body text-fg-3">{body}</p>
      {children && <div className="mt-5 flex gap-2">{children}</div>}
    </div>
  )
}
