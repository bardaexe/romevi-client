// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useChat } from "@romevi/social"
import { useEffect } from "react"
import { toast } from "sonner"
import { useT } from "@/i18n"

/** A live event of a conversation, as much of it as a notice says. */
interface Heard {
  type: string
  channel_id?: string
  message?: { type?: string; text?: string; user?: { id?: string; name?: string } }
}

/**
 * While the overlay is closed: a new message, or an answer from support, shows for a moment over
 * the game. Open, the friends list and Support show it.
 */
export function Notices({ shown }: { shown: boolean }) {
  const t = useT()
  const { subscribe, me } = useChat()
  useEffect(() => {
    if (shown) return void toast.dismiss()
    return subscribe((event: Heard) => {
      if (event.type === "ticket_updated") return void toast(t("club.ticket"))
      const { message } = event
      const arrived = event.type === "message.new" || event.type === "notification.message_new"
      if (!arrived || !message?.user || message.type === "system" || message.user.id === me) return
      toast(t("club.message", { name: message.user.name ?? "" }), { description: message.text })
    })
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `subscribe` is made anew with every change of the chat, and does the same.
  }, [shown, me, t])
  return null
}
