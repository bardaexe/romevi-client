// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Gamepad2, LogIn, Play, Users } from "lucide-react"
import { useState, type ReactNode } from "react"
import { Button } from "@/components/ui/button"
import { Avatar, ServerIcon } from "@/components/ui/picture"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { Friend, FriendPerson } from "@/lib/types"
import { cn } from "@/lib/utils"
import { joinServer } from "@/features/servers/connect-link"
import { useOpenServer } from "@/features/servers/open-server"
import { useAccount } from "@/state/account"

export const iconButton =
  "grid size-7 shrink-0 cursor-pointer place-items-center rounded-md text-fg-3 transition-colors duration-150 hover:bg-fill-3 hover:text-fg active:translate-y-px disabled:pointer-events-none disabled:opacity-45 [&_svg]:size-3.5"

export const labelClass = "text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase"

export function Label({ children, count }: { children: ReactNode; count?: number }) {
  return (
    <div className={cn("flex items-baseline gap-1.5 pt-5 pb-1.5 ps-[22px]", labelClass)}>
      {children}
      {count !== undefined && <span className="tracking-normal tabular-nums">{count}</span>}
    </div>
  )
}

/** One person: the sidebar's row, with actions at its end. */
export function Row({ person, below, actions, dim, online }: { person: FriendPerson; below?: ReactNode; actions?: ReactNode; dim?: boolean; online?: boolean }) {
  const t = useT()
  return (
    <li className="group/row relative flex h-[52px] items-center gap-3 ps-4 pe-[14px]">
      <span aria-hidden className="absolute inset-y-[4px] start-[10px] end-[10px] rounded-lg transition-colors duration-150 group-focus-within/row:bg-fill-1 group-hover/row:bg-fill-1" />
      <span className="relative ms-[2px] shrink-0">
        <Avatar name={person.nickname} url={person.avatar_url} className={cn(dim && "opacity-60")} />
        {online && <span role="img" aria-label={t("friends.online")} className="absolute -end-[3px] -bottom-[3px] size-[11px] rounded-full bg-ok ring-[2.5px] ring-page" />}
      </span>
      <span className="relative min-w-0 flex-1">
        <span className={cn("block truncate text-body font-semibold", dim ? "text-fg-2" : "text-fg")}>{person.nickname}</span>
        <span className="block truncate text-[12px] leading-[16px] text-fg-3">{below ?? `@${person.username}`}</span>
      </span>
      {actions && <span className="relative flex shrink-0 items-center gap-0.5">{actions}</span>}
    </li>
  )
}

/** Where a friend plays: the server's icon and name, opening its page. */
export function Where({ friend }: { friend: Friend }) {
  const t = useT()
  const show = useOpenServer((s) => s.show)
  if (friend.server) {
    const server = friend.server
    return (
      <button onClick={() => show(server.id)} className="inline-flex max-w-full cursor-pointer items-center gap-1.5 text-fg-2 hover:text-fg">
        <ServerIcon name={server.name} url={server.icon_url} size="xs" />
        <span className="truncate">{server.name}</span>
      </button>
    )
  }
  if (friend.playing) {
    return (
      <span className="inline-flex items-center gap-1.5 text-fg-2">
        <Gamepad2 className="size-3.5 text-ok" aria-hidden /> {t("friends.privateServer")}
      </span>
    )
  }
  return null
}

/** Whether a person matches the search: their nickname or username contains it. */
export function matching<T extends FriendPerson>(people: T[], query: string): T[] {
  const needle = query.trim().replace(/^@/, "").toLowerCase()
  if (!needle) return people
  return people.filter((p) => p.nickname.toLowerCase().includes(needle) || p.username.toLowerCase().includes(needle))
}

/** Join the server a friend plays on, with the build the player is on. */
export function JoinFriend({ server }: { server: { id: string; name: string } }) {
  const t = useT()
  const [joining, setJoining] = useState(false)
  const label = t("friends.join", { server: server.name })
  return (
    <button
      className={cn(iconButton, "text-accent-fg hover:text-accent-fg")}
      aria-label={label}
      title={label}
      disabled={joining}
      onClick={async () => {
        setJoining(true)
        await joinServer(server.id, t("servers.joining"))
        setJoining(false)
      }}
    >
      {joining ? <Spinner className="size-3.5" /> : <Play className="fill-current" />}
    </button>
  )
}

/** Signed out: what the list would show, and the way to sign in. */
export function SignIn() {
  const t = useT()
  const { signingIn, error, signIn } = useAccount()
  return (
    <div className="flex flex-col items-start gap-1 px-[22px] pt-5">
      <Users className="mb-2 size-6 text-fg-4" strokeWidth={1.5} aria-hidden />
      <p className="text-body font-medium text-fg">{t("friends.signedOut.title")}</p>
      <p className="text-secondary text-fg-3">{signingIn ? t("friends.signedOut.waiting") : t("friends.signedOut.body")}</p>
      <Button size="sm" variant="primary" className="mt-3" disabled={signingIn} onClick={() => void signIn()}>
        {signingIn ? <Spinner className="size-3.5 text-white" /> : <LogIn />} {t("friends.signedOut.signIn")}
      </Button>
      {error && <p className="pt-2 text-secondary text-bad">{error}</p>}
    </div>
  )
}
