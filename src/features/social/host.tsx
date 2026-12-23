// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { createQueryClient, SocialProvider, type Friend, type Place, type SocialApi, type SocialHost, type Text } from "@romevi/social"
import { useEffect, useMemo, type ReactNode } from "react"
import { openLink } from "@/api/links"
import { liveChat } from "@/api/live-chat"
import { socialApi, SocialError } from "@/api/social"
import { joinServer } from "@/features/servers/connect-link"
import { useOpenServer } from "@/features/servers/open-server"
import { intlLocale, t, useLocale, type Key } from "@/i18n"
import { useAccount } from "@/state/account"
import { useStore } from "@/state/store"
import { isOverlay } from "@/lib/shell"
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

// Another account, or none: what the last one saw is not kept.
useAccount.subscribe((now, before) => {
  if (now.account?.id !== before.account?.id) queryClient.clear()
})

/** A call the portal refuses for a sign-in that ended: the window looks again who is signed in. */
function endedSignIn(error: unknown): never {
  if (error instanceof SocialError && error.status === UNAUTHORIZED && useAccount.getState().account) void useAccount.getState().load()
  throw error
}

const calls = Object.fromEntries(
  Object.entries(socialApi).map(([name, call]) => [name, (...values: never[]) => (call as (...values: never[]) => Promise<unknown>)(...values).catch(endedSignIn)]),
) as unknown as typeof socialApi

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
  const live = useMemo(() => liveChat(id), [id])
  const host = useMemo<SocialHost>(
    () => ({
      me: { id, username, staff: false },
      api: id ? { ...calls, chatToken: () => live.chatToken().catch(endedSignIn) } : signedOutCalls,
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
      {children}
    </SocialProvider>
  )
}
