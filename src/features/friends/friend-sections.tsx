// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Check, Ellipsis, UserMinus, Users, X } from "lucide-react"
import { friendsAccept, friendsRemove } from "@/api/friends"
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@/components/ui/menu"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { Friend, FriendPerson, Friends } from "@/lib/types"
import { cn } from "@/lib/utils"
import { iconButton, JoinFriend, Label, matching, Row, Where } from "./friends-parts"

/**
 * The friends list's sections, narrowed by the search: requests to the player, friends playing,
 * the rest (online first), then the requests they sent. `act` runs a button's work, marking it
 * busy by its key.
 */
export function FriendSections({ all, error, query, busy, act, onRemove }: {
  all: Friends | null
  error: string | null
  query: string
  busy: string | null
  act(key: string, work: () => Promise<void>): Promise<void>
  onRemove(person: FriendPerson): void
}) {
  const t = useT()
  const searching = query.trim().replace(/^@/, "") !== ""
  // The search narrows every section.
  const data: Friends | null = all && {
    friends: matching(all.friends, query),
    incoming: matching(all.incoming, query),
    outgoing: matching(all.outgoing, query),
  }
  const found = data ? data.friends.length + data.incoming.length + data.outgoing.length : 0
  const playing = data?.friends.filter((f) => f.playing) ?? []
  // Online first; the portal's order (by name) within each.
  const resting = (data?.friends.filter((f) => !f.playing) ?? []).sort((a, b) => Number(b.online) - Number(a.online))

  const friendMenu = (friend: Friend) => (
    <Menu>
      <MenuTrigger asChild>
        <button
          className={cn(iconButton, "opacity-0 group-focus-within/row:opacity-100 group-hover/row:opacity-100 focus-visible:opacity-100 data-[state=open]:opacity-100")}
          aria-label={t("friends.actions", { name: friend.nickname })}
        >
          <Ellipsis />
        </button>
      </MenuTrigger>
      <MenuContent align="end" className="min-w-44">
        <MenuItem onSelect={() => onRemove(friend)}>
          <UserMinus /> {t("friends.remove")}
        </MenuItem>
      </MenuContent>
    </Menu>
  )

  return !all && !error ? (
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
            {data.incoming.map((person) => (
              <Row
                key={person.id}
                person={person}
                below={t("friends.wantsToBeFriends")}
                actions={
                  <>
                    <button
                      className={cn(iconButton, "text-ok hover:text-ok")}
                      aria-label={t("friends.accept", { name: person.nickname })}
                      title={t("friends.accept", { name: person.nickname })}
                      disabled={busy !== null}
                      onClick={() => void act(`accept-${person.id}`, () => friendsAccept(person.id))}
                    >
                      {busy === `accept-${person.id}` ? <Spinner className="size-3.5" /> : <Check />}
                    </button>
                    <button
                      className={iconButton}
                      aria-label={t("friends.decline", { name: person.nickname })}
                      title={t("friends.decline", { name: person.nickname })}
                      disabled={busy !== null}
                      onClick={() => void act(`remove-${person.id}`, () => friendsRemove(person.id))}
                    >
                      {busy === `remove-${person.id}` ? <Spinner className="size-3.5" /> : <X />}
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
            {playing.map((friend) => (
              <Row
                key={friend.id}
                person={friend}
                online
                below={<Where friend={friend} />}
                actions={
                  <>
                    {friend.server && <JoinFriend server={friend.server} />}
                    {friendMenu(friend)}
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
            {resting.map((friend) => (
              <Row key={friend.id} person={friend} online={friend.online} dim={!friend.online} below={friend.online ? t("friends.online") : undefined} actions={friendMenu(friend)} />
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
            {data.outgoing.map((person) => (
              <Row
                key={person.id}
                person={person}
                dim
                below={t("friends.requestSent")}
                actions={
                  <button
                    className={iconButton}
                    aria-label={t("friends.cancel", { name: person.nickname })}
                    title={t("friends.cancel", { name: person.nickname })}
                    disabled={busy !== null}
                    onClick={() => void act(`remove-${person.id}`, () => friendsRemove(person.id))}
                  >
                    {busy === `remove-${person.id}` ? <Spinner className="size-3.5" /> : <X />}
                  </button>
                }
              />
            ))}
          </ul>
        </section>
      )}
    </>
  )
}
