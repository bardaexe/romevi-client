// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect } from "react"
import { create } from "zustand"
import { friendsList } from "@/api/friends"
import type { Friends } from "@/lib/types"
import { useAccount } from "@/state/account"

/** The list is read again this often while the launcher is open, and when its window comes forward. */
const POLL_MS = 30_000

/**
 * The player's friends on the portal (romevi/friends.rs), read once and kept here for the rail and
 * the sheet. `signedIn` false: the launcher has no ROME VI sign-in, and the rail asks for one.
 */
interface FriendsState {
  data: Friends | null
  /** Known after the first answer. */
  signedIn: boolean | null
  error: string | null
  load(): Promise<void>
}

let loading: Promise<void> | null = null

export const useFriends = create<FriendsState>((set) => ({
  data: null,
  signedIn: null,
  error: null,
  load: () => {
    // One request at a time: a poll and a focus at once ask once.
    loading ??= friendsList()
      .then((data) => set({ data, signedIn: data !== null, error: null }))
      .catch((error) => set({ error: typeof error === "string" ? error : String(error) }))
      .finally(() => {
        loading = null
      })
    return loading
  },
}))

/** Keeps the list current while the launcher is open: every 30 seconds, on focus, and on sign-in or out. */
export function useFriendsPolling() {
  const load = useFriends((s) => s.load)
  const account = useAccount((s) => s.account)
  useEffect(() => {
    void load()
  }, [load, account])
  useEffect(() => {
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible") void load()
    }, POLL_MS)
    const focus = () => void load()
    window.addEventListener("focus", focus)
    return () => {
      window.clearInterval(timer)
      window.removeEventListener("focus", focus)
    }
  }, [load])
}

/** How many requests wait for an answer: for the friends button's dot. */
export function useIncomingCount() {
  return useFriends((s) => s.data?.incoming.length ?? 0)
}
