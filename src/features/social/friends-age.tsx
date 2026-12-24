// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Friends } from "@romevi/social"
import { socialKeys, useFriends } from "@romevi/social/queries"
import { useEffect } from "react"
import { Updating } from "@/features/shared/updating"
import type { Kept } from "@/lib/types"

/** Who is online and who plays where is not shown from longer ago than this, not even as old: ten minutes, in milliseconds. */
const STATES_FOR_MS = 600_000
/** How often that is looked at, in milliseconds. */
const LOOK_MS = 30_000

/** The part of a query client this needs. */
interface Queries {
  getQueryState(key: readonly unknown[]): { data?: unknown; dataUpdatedAt: number } | undefined
  setQueryData(key: readonly unknown[], data: unknown, options: { updatedAt: number }): unknown
}

/** The friends as known at `at`: long after, only who they are, not whether they are online. */
export function friendsOf({ at, value }: Kept<Friends>, now = Date.now()): Friends {
  const age = now - at
  const known = age >= 0 && age <= STATES_FOR_MS
  if (known || !value.friends.some((friend) => friend.online || friend.playing)) return value
  return { ...value, friends: value.friends.map((friend) => ({ ...friend, online: false, playing: false, server: null })) }
}

/** Forgets who was online too long ago, in the list a page holds. */
export function forgetOldStates(queries: Queries, now = Date.now()) {
  const held = queries.getQueryState(socialKeys.friends)
  if (!held?.data) return
  const known = held.data as Friends
  const friends = friendsOf({ at: held.dataUpdatedAt, value: known }, now)
  if (friends !== known) queries.setQueryData(socialKeys.friends, friends, { updatedAt: held.dataUpdatedAt })
}

/** Looks for old states while the page is there, and before it is seen again. */
export function useStatesForgotten(queries: Queries) {
  useEffect(() => {
    const look = () => forgetOldStates(queries)
    const timer = setInterval(look, LOOK_MS)
    // Before the list's own listener, which asks for it again.
    document.addEventListener("visibilitychange", look, { capture: true })
    return () => {
      clearInterval(timer)
      document.removeEventListener("visibilitychange", look, { capture: true })
    }
  }, [queries])
}

/** The sign for the friends list: nothing while it is current. */
export function FriendsUpdating({ className }: { className?: string }) {
  const { data, dataUpdatedAt, isFetching } = useFriends()
  return <Updating at={data ? dataUpdatedAt : null} busy={isFetching} className={className} />
}
