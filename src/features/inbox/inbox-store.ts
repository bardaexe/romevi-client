// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect } from "react"
import { toast } from "sonner"
import { create } from "zustand"
import { messagesInbox } from "@/api/inbox"
import { t } from "@/i18n"
import type { Inbox } from "@/lib/types"
import { useAccount } from "@/state/account"
import { arrivals, unreadCount, type Arrival } from "./inbox-format"

/**
 * The inbox is read again this often while the window shows, and when it comes forward. The
 * portal has a live channel only for its own pages (Stream's browser token), so the launcher
 * asks; each look asks Stream through the portal, hence a minute rather than the friends' 30 s.
 */
const INBOX_POLL_MS = 60_000

/** What the Messages sheet shows: the list, or one conversation or ticket. */
export type Selection = { kind: "conversation" | "ticket"; id: string } | null

/**
 * The player's messages on the portal (online/messages.rs), read here for the button's count, the
 * sheet and the toasts. `signedIn` false: no ROME VI sign-in, and the sheet asks for one.
 */
interface InboxState {
  data: Inbox | null
  /** Known after the first answer. */
  signedIn: boolean | null
  error: string | null
  /** The sheet is open. */
  open: boolean
  selected: Selection
  load(): Promise<void>
  setOpen(open: boolean): void
  /** Opens the sheet on one conversation or ticket (null: the list). */
  show(selection: Selection): void
}

let loading: Promise<void> | null = null

/** The player's portal id, to tell their own messages: "" until known. */
export function myId(): string {
  return useAccount.getState().account?.id ?? ""
}

export const useInbox = create<InboxState>((set, get) => ({
  data: null,
  signedIn: null,
  error: null,
  open: false,
  selected: null,
  load: () => {
    // One request at a time: a poll and a focus at once ask once.
    loading ??= messagesInbox()
      .then((data) => {
        const before = get().data
        set({ data, signedIn: data !== null, error: null })
        if (data) notify(arrivals(before, data, myId()))
      })
      .catch((error) => set({ error: typeof error === "string" ? error : String(error) }))
      .finally(() => {
        loading = null
      })
    return loading
  },
  setOpen: (open) => set(open ? { open } : { open, selected: null }),
  show: (selected) => set({ open: true, selected }),
}))

/** A toast for each arrival, with Open; none for what the sheet shows already. */
function notify(found: Arrival[]) {
  const { open, selected, show } = useInbox.getState()
  for (const arrival of found) {
    if (open && selected?.id === arrival.id) continue
    const kind = arrival.kind === "message" ? "conversation" : "ticket"
    const title = arrival.kind === "message" ? t("inbox.notify.message", { name: arrival.name }) : t("inbox.notify.answered", { subject: arrival.subject })
    toast(title, { action: { label: t("inbox.notify.show"), onClick: () => show({ kind, id: arrival.id }) } })
  }
}

/** Keeps the inbox current while the launcher is open: every minute while visible, on focus, and on sign-in or out. */
export function useInboxPolling() {
  const load = useInbox((s) => s.load)
  const account = useAccount((s) => s.account)
  useEffect(() => {
    void load()
  }, [load, account])
  useEffect(() => {
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible") void load()
    }, INBOX_POLL_MS)
    const focus = () => void load()
    window.addEventListener("focus", focus)
    return () => {
      window.clearInterval(timer)
      window.removeEventListener("focus", focus)
    }
  }, [load])
}

/** The Messages button's count. */
export function useUnreadCount() {
  return useInbox((s) => unreadCount(s.data))
}
