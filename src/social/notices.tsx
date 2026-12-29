// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useChat } from "@romevi/social"
import { useEffect, useRef } from "react"
import { toast, useSonner } from "sonner"
import { useT } from "@/i18n"
import { withoutClock, type Notice } from "./endings"

/** A live event of a conversation, as much of it as a notice says. */
interface Heard {
  type: string
  channel_id?: string
  message?: { type?: string; text?: string; user?: { id?: string; name?: string } }
}

/**
 * Ends the notices of the closed overlay. sonner's own clock stands still in a page that counts as
 * hidden, which the closed overlay's does (api/overlay-visibility.ts): each would stay over the game.
 */
function useEndings(shown: boolean) {
  const { toasts } = useSonner()
  const clocks = useRef(new Map<Notice["id"], ReturnType<typeof setTimeout>>())
  useEffect(() => {
    const running = clocks.current
    if (shown) {
      running.forEach(clearTimeout)
      return running.clear()
    }
    for (const { id, after } of withoutClock(toasts, running)) {
      const end = () => {
        running.delete(id)
        toast.dismiss(id)
      }
      running.set(id, setTimeout(end, after))
    }
  }, [shown, toasts])
}

/**
 * While the overlay is closed: a new message shows for a moment over the game. Open, the friends
 * list shows it. What was said before it opened or closed ends with that.
 */
export function Notices({ shown }: { shown: boolean }) {
  const t = useT()
  const { subscribe, me } = useChat()
  useEndings(shown)
  useEffect(() => {
    toast.dismiss()
    if (shown) return
    return subscribe((event: Heard) => {
      const { message } = event
      const arrived = event.type === "message.new" || event.type === "notification.message_new"
      if (!arrived || !message?.user || message.type === "system" || message.user.id === me) return
      toast(t("club.message", { name: message.user.name ?? "" }), { description: message.text })
    })
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `subscribe` is made anew with every change of the chat, and does the same.
  }, [shown, me, t])
  return null
}
