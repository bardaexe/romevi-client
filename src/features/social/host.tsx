// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { createQueryClient, SocialProvider, useChat, type Friend, type Place, type SocialApi, type SocialHost, type Text } from "@romevi/social"
import { useEffect, useMemo, useRef, type ReactNode } from "react"
import { flushSync } from "react-dom"
import { openLink } from "@/api/links"
import { liveChat } from "@/api/live-chat"
import { hideWhileClosed } from "@/api/overlay-visibility"
import { chatCalls, socialApi, SocialError } from "@/api/social"
import { joinServer } from "@/features/servers/connect-link"
import { useOpenServer } from "@/features/servers/open-server"
import { intlLocale, t, useLocale, type Key } from "@/i18n"
import { socialKeys } from "@romevi/social/queries"
import { useAccount } from "@/state/account"
import { keepOnlyOf, rememberedOf } from "@/state/remembered"
import { useStore } from "@/state/store"
import { isOverlay } from "@/lib/shell"
import { friendsOf, useStatesForgotten } from "./friends-age"
import { useOpenProfile } from "./open-profile"
import { useOpenTicket } from "./open-ticket"

/*
 * The launcher as a host of the portal's friends, messages and support (`@romevi/social`): the
 * same components the portal draws, with the launcher's calls, language and views.
 */

/** HTTP status: the portal no longer takes the sign-in. */
const UNAUTHORIZED = 401
/** HTTP status: what the portal answers where messages are turned off. */
const UNAVAILABLE = 503

/** The package's words, from the window's messages under `social`. */
const words: Text = (key, values) => (t as (key: Key, values?: object) => string)(`social.${key}` as Key, values)

const queryClient = createQueryClient(words)

// Closed, the overlay is a hidden page: nothing polls, and what is old is asked for when it opens.
if (isOverlay) hideWhileClosed(document)

/** The lists start with what the launcher remembers of the account, each as old as it is: they are read again at once. */
function startWith(id: string) {
  const last = rememberedOf(id)
  if (!last) return
  const { account, friends, tickets, profile } = last
  if (friends) queryClient.setQueryData(socialKeys.friends, friendsOf(friends), { updatedAt: friends.at })
  if (tickets) queryClient.setQueryData(socialKeys.tickets, tickets.value, { updatedAt: tickets.at })
  if (profile && account) for (const user of [account.id, account.username]) queryClient.setQueryData(socialKeys.profile(user), profile.value, { updatedAt: profile.at })
}

// Another account, or none: what the last one saw is not kept.
useAccount.subscribe((now, before) => {
  const id = now.account?.id
  if (id === before.account?.id) return
  queryClient.clear()
  keepOnlyOf(id)
  if (id) startWith(id)
})

/** A call the portal refuses for a sign-in that ended: the window looks again who is signed in. */
function endedSignIn(error: unknown): never {
  if (error instanceof SocialError && error.status === UNAUTHORIZED && useAccount.getState().account) void useAccount.getState().load()
  throw error
}

/** `api`, each of its calls watched for a sign-in that ended. */
function watched<Calls extends object>(api: Calls): Calls {
  const entries = Object.entries(api) as [string, (...values: never[]) => Promise<unknown>][]
  return Object.fromEntries(entries.map(([name, call]) => [name, (...values: never[]) => call(...values).catch(endedSignIn)])) as Calls
}

const calls = watched(socialApi)

/** Draws a conversation anew (`ConversationRenewed`). */
let drawAnew: ((id: string) => void) | null = null

const connection = (id: string) =>
  liveChat(id, watched(chatCalls), {
    last: rememberedOf(id)?.conversations?.value.conversations,
    renewed: (talk) => drawAnew?.(talk),
    otherAccount: () => void useAccount.getState().load(),
  })

/** Signed out, the provider stays where it is (nothing under it is made anew) and messages are off. */
const signedOutCalls: SocialApi = {
  ...calls,
  chatToken: () => Promise.reject(new SocialError({ status: UNAVAILABLE, code: "signed_out", message: "" })),
}

function open(place: Place) {
  useOpenProfile.getState().show(isOverlay && place.kind === "profile" ? place.user : null)
  switch (place.kind) {
    case "server":
      return useOpenServer.getState().show(place.id)
    case "ticket":
      return useOpenTicket.getState().show(place.id)
    case "tickets":
      return useOpenTicket.getState().show(null)
    case "profile": {
      // In the window, the portal's page of them; the game is not left for a browser.
      if (isOverlay) return
      const portal = useStore.getState().snap?.brand.portal
      if (portal) openLink(`${portal}/u/${encodeURIComponent(place.user)}`)
    }
  }
}

async function joinFriend({ server }: Friend) {
  if (server) await joinServer(server.id, t("servers.joining"))
}

/** Around the window: friends, messages and support anywhere in it share one connection. */
export function LauncherSocial({ children }: { children: ReactNode }) {
  const locale = useLocale()
  const id = useAccount((s) => s.account?.id ?? "")
  const username = useAccount((s) => s.account?.username ?? "")
  const load = useAccount((s) => s.load)
  useEffect(() => void load(), [load])
  const switching = useStore((s) => s.snap?.play?.can_switch === false)
  const live = useMemo(() => connection(id), [id])
  useStatesForgotten(queryClient)
  const host = useMemo<SocialHost>(
    () => ({
      me: { id, username, staff: false },
      api: id ? { ...calls, chatToken: live.chatToken } : signedOutCalls,
      chatClient: live.chatClient,
      open,
      // One switch at a time.
      joinFriend: switching ? undefined : joinFriend,
      // A new function per language: what shows the words draws them again.
      text: (key, values) => words(key, values),
      locale: intlLocale(),
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `locale` is what `t` and `intlLocale` read.
    [id, username, locale, live, switching],
  )
  return (
    <SocialProvider host={host} queryClient={queryClient}>
      <ConversationRenewed />
      {children}
    </SocialProvider>
  )
}

/**
 * The conversation on screen. The package only ever adds messages to it, so one that was shown as
 * remembered and lost a message since is closed and opened again; and what came while the overlay
 * was closed is read once it is seen.
 */
function ConversationRenewed() {
  const chat = useChat()
  const now = useRef(chat)
  now.current = chat
  useEffect(() => {
    drawAnew = (id) => {
      const { shown, show } = now.current
      if (shown !== id) return
      flushSync(() => show(null))
      show(id)
    }
    let unseen: string | null = null
    const off = now.current.subscribe((event: { type: string; channel_id?: string }) => {
      if (event.type === "message.new" && document.visibilityState !== "visible") unseen = event.channel_id ?? null
    })
    const seen = () => {
      if (document.visibilityState !== "visible") return
      const { shown, markRead } = now.current
      if (shown && shown === unseen) markRead(shown)
      unseen = null
    }
    document.addEventListener("visibilitychange", seen)
    return () => {
      off()
      drawAnew = null
      document.removeEventListener("visibilitychange", seen)
    }
  }, [])
  return null
}
