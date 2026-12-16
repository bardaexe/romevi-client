// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Check, Ellipsis, Gamepad2, LogIn, Play, Search, UserMinus, UserPlus, Users, X } from "lucide-react"
import { useRef, useState, type ReactNode } from "react"
import { toast } from "sonner"
import { friendsAccept, friendsRemove, friendsRequest } from "@/api/friends"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@/components/ui/menu"
import { Avatar, ServerIcon } from "@/components/ui/picture"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { Friend, FriendPerson, Friends } from "@/lib/types"
import { cn } from "@/lib/utils"
import { joinServer } from "@/features/servers/connect-link"
import { useOpenServer } from "@/features/servers/open-server"
import { useAccount } from "@/state/account"
import { useFriends } from "./friends-store"

/*
 * The friends list, as the portal's (romevi-portal web/src/components/friends/friends-panel.tsx):
 * the rows are the sidebar's project row (avatar, name, a quiet line under it), one per friend.
 * The line is the server they play on, when they play on one; Join starts the game there. Friends
 * playing come first. Requests to the player sit on top; the ones they sent below.
 */

const iconButton =
  "grid size-7 shrink-0 cursor-pointer place-items-center rounded-md text-fg-3 transition-colors duration-150 hover:bg-fill-3 hover:text-fg active:translate-y-px disabled:pointer-events-none disabled:opacity-45 [&_svg]:size-3.5"

const labelClass = "text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase"

function Label({ children, count }: { children: ReactNode; count?: number }) {
  return (
    <div className={cn("flex items-baseline gap-1.5 pt-5 pb-1.5 ps-[22px]", labelClass)}>
      {children}
      {count !== undefined && <span className="tracking-normal tabular-nums">{count}</span>}
    </div>
  )
}

/** One person: the sidebar's row, with actions at its end. */
function Row({ person, below, actions, dim, online }: { person: FriendPerson; below?: ReactNode; actions?: ReactNode; dim?: boolean; online?: boolean }) {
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
function Where({ friend }: { friend: Friend }) {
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
function matching<T extends FriendPerson>(people: T[], query: string): T[] {
  const q = query.trim().replace(/^@/, "").toLowerCase()
  if (!q) return people
  return people.filter((p) => p.nickname.toLowerCase().includes(q) || p.username.toLowerCase().includes(q))
}

/** The friends list. In a sheet, `onClose` adds a close button beside the title. */
export function FriendsPanel({ className, onClose }: { className?: string; onClose?: () => void }) {
  const t = useT()
  const { data: all, signedIn, error, load } = useFriends()
  const [adding, setAdding] = useState(false)
  const [username, setUsername] = useState("")
  const [addError, setAddError] = useState<string | null>(null)
  const [sending, setSending] = useState(false)
  const [busy, setBusy] = useState<string | null>(null)
  const [removing, setRemoving] = useState<FriendPerson | null>(null)
  const [query, setQuery] = useState("")
  const input = useRef<HTMLInputElement>(null)

  const add = async (name: string) => {
    setSending(true)
    try {
      const status = await friendsRequest(name)
      const who = name.replace(/^@/, "")
      toast.success(status === "friends" ? t("friends.nowFriends", { username: who }) : t("friends.sent", { username: who }))
      setUsername("")
      setAdding(false)
      void load()
    } catch (e) {
      setAddError(typeof e === "string" ? e : t("friends.failed"))
    } finally {
      setSending(false)
    }
  }
  /** Accept, decline, cancel or remove: `key` marks the button working meanwhile. */
  const act = async (key: string, work: () => Promise<void>) => {
    setBusy(key)
    try {
      await work()
      setRemoving(null)
      await load()
    } catch (e) {
      toast.error(typeof e === "string" ? e : t("friends.failed"))
    } finally {
      setBusy(null)
    }
  }

  const searching = query.trim().replace(/^@/, "") !== ""
  // The search narrows every section.
  const data: Friends | null = all && {
    friends: matching(all.friends, query),
    incoming: matching(all.incoming, query),
    outgoing: matching(all.outgoing, query),
  }
  const everyone = all ? all.friends.length + all.incoming.length + all.outgoing.length : 0
  const found = data ? data.friends.length + data.incoming.length + data.outgoing.length : 0
  const playing = data?.friends.filter((f) => f.playing) ?? []
  // Online first; the portal's order (by name) within each.
  const resting = (data?.friends.filter((f) => !f.playing) ?? []).sort((a, b) => Number(b.online) - Number(a.online))

  const friendMenu = (f: Friend) => (
    <Menu>
      <MenuTrigger asChild>
        <button
          className={cn(iconButton, "opacity-0 group-focus-within/row:opacity-100 group-hover/row:opacity-100 focus-visible:opacity-100 data-[state=open]:opacity-100")}
          aria-label={t("friends.actions", { name: f.nickname })}
        >
          <Ellipsis />
        </button>
      </MenuTrigger>
      <MenuContent align="end" className="min-w-44">
        <MenuItem onSelect={() => setRemoving(f)}>
          <UserMinus /> {t("friends.remove")}
        </MenuItem>
      </MenuContent>
    </Menu>
  )

  return (
    <div className={cn("flex min-h-0 flex-col", className)}>
      <div className="flex min-h-[50px] shrink-0 items-center justify-between gap-1 ps-[22px] pe-[14px] pt-[18px]">
        <h2 className={labelClass}>{t("friends.title")}</h2>
        <span className="flex-1" />
        {signedIn && (
          <button
            className={cn(iconButton, "size-8 [&_svg]:size-4", adding && "bg-fill-2 text-fg")}
            aria-label={t("friends.add")}
            title={t("friends.add")}
            aria-expanded={adding}
            onClick={() => {
              setAdding((a) => !a)
              setAddError(null)
              requestAnimationFrame(() => input.current?.focus())
            }}
          >
            <UserPlus />
          </button>
        )}
        {onClose && (
          <button className={cn(iconButton, "size-8 [&_svg]:size-4")} aria-label={t("friends.close")} onClick={onClose}>
            <X />
          </button>
        )}
      </div>

      {signedIn === false ? (
        <SignIn />
      ) : (
        <>
          {everyone > 0 && (
            <div className="px-[14px] pt-3">
              <div className="relative">
                <Search className="pointer-events-none absolute start-2.5 top-1/2 size-3.5 -translate-y-1/2 text-fg-4" aria-hidden />
                <input
                  type="search"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Escape" && query) {
                      e.stopPropagation()
                      setQuery("")
                    }
                  }}
                  placeholder={t("friends.search")}
                  aria-label={t("friends.search")}
                  autoComplete="off"
                  spellCheck={false}
                  className="h-8 w-full rounded-md border border-transparent bg-fill-1 ps-8 pe-2.5 text-secondary text-fg transition-colors duration-150 placeholder:text-fg-4 hover:bg-fill-2 focus-visible:border-accent/60 focus-visible:bg-fill-2 focus-visible:ring-2 focus-visible:ring-accent/25 focus-visible:outline-none [&::-webkit-search-cancel-button]:hidden"
                />
              </div>
            </div>
          )}

          {adding && (
            <form
              className="px-[14px] pt-3"
              onSubmit={(e) => {
                e.preventDefault()
                const name = username.trim()
                if (name) void add(name)
              }}
            >
              <div className="flex items-center gap-1 rounded-md border border-line bg-fill-1 py-0.5 ps-2.5 pe-0.5 focus-within:border-accent/60 focus-within:ring-2 focus-within:ring-accent/25">
                <span className="text-body text-fg-4">@</span>
                <input
                  ref={input}
                  value={username}
                  onChange={(e) => {
                    setUsername(e.target.value)
                    setAddError(null)
                  }}
                  onKeyDown={(e) => {
                    if (e.key === "Escape") setAdding(false)
                  }}
                  placeholder={t("friends.username")}
                  aria-label={t("friends.usernameLabel")}
                  aria-invalid={addError ? true : undefined}
                  maxLength={21}
                  autoComplete="off"
                  spellCheck={false}
                  className="h-8 min-w-0 flex-1 bg-transparent text-body text-fg placeholder:text-fg-4 focus:outline-none"
                />
                <button type="submit" className={cn(iconButton, "text-accent-fg")} disabled={!username.trim() || sending} aria-label={t("friends.send")}>
                  {sending ? <Spinner className="size-3.5" /> : <UserPlus />}
                </button>
              </div>
              <p className={cn("ps-0.5 pt-1.5 text-caption", addError ? "text-bad" : "text-fg-4")}>{addError ?? t("friends.usernameHint")}</p>
            </form>
          )}

          <div className="min-h-0 flex-1 overflow-y-auto pb-4">
            {!all && !error ? (
              <div className="flex flex-col gap-1 px-[14px] pt-5" aria-busy="true" aria-label={t("friends.loading")}>
                {[0, 1, 2].map((i) => (
                  <div key={i} className="flex h-[44px] items-center gap-3 px-1">
                    <div className="size-8 animate-pulse rounded-md bg-fill-2 motion-reduce:animate-none" />
                    <div className="h-3 w-24 animate-pulse rounded bg-fill-2 motion-reduce:animate-none" />
                  </div>
                ))}
              </div>
            ) : !data ? (
              <p className="px-[22px] pt-5 text-secondary text-fg-3">{error ?? t("friends.loadFailed")}</p>
            ) : (
              <>
                {data.incoming.length > 0 && (
                  <section aria-label={t("friends.requestsLabel")}>
                    <Label count={data.incoming.length}>{t("friends.requests")}</Label>
                    <ul>
                      {data.incoming.map((p) => (
                        <Row
                          key={p.id}
                          person={p}
                          below={t("friends.wantsToBeFriends")}
                          actions={
                            <>
                              <button
                                className={cn(iconButton, "text-ok hover:text-ok")}
                                aria-label={t("friends.accept", { name: p.nickname })}
                                title={t("friends.accept", { name: p.nickname })}
                                disabled={busy !== null}
                                onClick={() => void act(`accept-${p.id}`, () => friendsAccept(p.id))}
                              >
                                {busy === `accept-${p.id}` ? <Spinner className="size-3.5" /> : <Check />}
                              </button>
                              <button
                                className={iconButton}
                                aria-label={t("friends.decline", { name: p.nickname })}
                                title={t("friends.decline", { name: p.nickname })}
                                disabled={busy !== null}
                                onClick={() => void act(`remove-${p.id}`, () => friendsRemove(p.id))}
                              >
                                {busy === `remove-${p.id}` ? <Spinner className="size-3.5" /> : <X />}
                              </button>
                            </>
                          }
                        />
                      ))}
                    </ul>
                  </section>
                )}

                {playing.length > 0 && (
                  <section aria-label={t("friends.playingLabel")}>
                    <Label count={playing.length}>{t("friends.playing")}</Label>
                    <ul>
                      {playing.map((f) => (
                        <Row
                          key={f.id}
                          person={f}
                          online
                          below={<Where friend={f} />}
                          actions={
                            <>
                              {f.server && <JoinFriend server={f.server} />}
                              {friendMenu(f)}
                            </>
                          }
                        />
                      ))}
                    </ul>
                  </section>
                )}

                {resting.length > 0 && (
                  <section aria-label={t("friends.title")}>
                    <Label count={resting.length}>{playing.length ? t("friends.notPlaying") : t("friends.title")}</Label>
                    <ul>
                      {resting.map((f) => (
                        <Row key={f.id} person={f} online={f.online} dim={!f.online} below={f.online ? t("friends.online") : undefined} actions={friendMenu(f)} />
                      ))}
                    </ul>
                  </section>
                )}

                {searching && found === 0 && <p className="px-[22px] pt-5 text-secondary text-fg-3">{t("friends.noMatch", { query: query.trim() })}</p>}

                {!searching && data.friends.length === 0 && data.incoming.length === 0 && (
                  <div className="flex flex-col items-start gap-1 px-[22px] pt-5">
                    <Users className="mb-2 size-6 text-fg-4" strokeWidth={1.5} aria-hidden />
                    <p className="text-body font-medium text-fg">{t("friends.none.title")}</p>
                    <p className="text-secondary text-fg-3">{t("friends.none.body")}</p>
                  </div>
                )}

                {data.outgoing.length > 0 && (
                  <section aria-label={t("friends.sentRequests")}>
                    <Label count={data.outgoing.length}>{t("friends.sentLabel")}</Label>
                    <ul>
                      {data.outgoing.map((p) => (
                        <Row
                          key={p.id}
                          person={p}
                          dim
                          below={t("friends.requestSent")}
                          actions={
                            <button
                              className={iconButton}
                              aria-label={t("friends.cancel", { name: p.nickname })}
                              title={t("friends.cancel", { name: p.nickname })}
                              disabled={busy !== null}
                              onClick={() => void act(`remove-${p.id}`, () => friendsRemove(p.id))}
                            >
                              {busy === `remove-${p.id}` ? <Spinner className="size-3.5" /> : <X />}
                            </button>
                          }
                        />
                      ))}
                    </ul>
                  </section>
                )}
              </>
            )}
          </div>
        </>
      )}

      <Dialog
        open={removing !== null}
        onOpenChange={(o) => !o && setRemoving(null)}
        title={t("friends.removeTitle", { name: removing?.nickname ?? "" })}
        description={t("friends.removeBody")}
        footer={
          <>
            <Button
              variant="danger-solid"
              disabled={busy !== null}
              onClick={() => removing && void act(`remove-${removing.id}`, () => friendsRemove(removing.id))}
            >
              {busy !== null && <Spinner className="size-3.5 text-white" />}
              {t("friends.remove")}
            </Button>
            <Button variant="ghost" onClick={() => setRemoving(null)}>
              {t("common.cancel")}
            </Button>
          </>
        }
      />
    </div>
  )
}

/** Join the server a friend plays on, with the build the player is on. */
function JoinFriend({ server }: { server: { id: string; name: string } }) {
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
function SignIn() {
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
