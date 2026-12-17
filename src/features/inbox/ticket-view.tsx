// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ExternalLink } from "lucide-react"
import { useEffect, useState } from "react"
import { messagesTicket } from "@/api/inbox"
import { openLink } from "@/api/links"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { TicketDetail } from "@/lib/types"
import { cn } from "@/lib/utils"
import { formatWhen } from "./inbox-format"

/**
 * One support ticket: its messages, oldest first, support's signed "ROME VI Support". The player
 * answers on the ticket's page on the portal (its reply box, attachments and closing live there).
 */
export function TicketView({ id }: { id: string }) {
  const t = useT()
  const [ticket, setTicket] = useState<TicketDetail | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    messagesTicket(id).then(setTicket, (caught) => setError(typeof caught === "string" ? caught : String(caught)))
  }, [id])
  if (!ticket) {
    return error ? (
      <p className="px-[22px] pt-5 text-secondary text-bad">{error}</p>
    ) : (
      <div className="grid place-items-center pt-10 text-fg-3" aria-label={t("inbox.loading")}>
        <Spinner className="size-5" />
      </div>
    )
  }
  return (
    <>
      <div className="px-[22px] pb-2">
        <h3 className="text-body font-semibold text-fg">{ticket.subject}</h3>
        <p className="text-caption text-fg-3">
          {t("inbox.ticket.number", { number: ticket.number })} · {t(`inbox.ticket.${ticket.status}`)}
        </p>
      </div>
      <ul className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto border-t border-line px-[14px] py-3">
        {ticket.messages.map((message) => (
          <li key={message.id} className={cn("rounded-lg px-3 py-2", message.staff ? "border border-accent/30 bg-accent/8" : "bg-fill-1")}>
            <p className="flex items-baseline justify-between gap-2 pb-1 text-[11px]">
              <span className={cn("font-semibold", message.staff ? "text-accent-fg" : "text-fg-2")}>{message.staff ? t("inbox.ticket.staff") : (message.author ?? t("inbox.you"))}</span>
              <span className="text-fg-4">{formatWhen(message.created_at)}</span>
            </p>
            <p className="text-secondary break-words whitespace-pre-wrap text-fg">{message.body}</p>
          </li>
        ))}
      </ul>
      <div className="border-t border-line px-[14px] py-3">
        <Button size="sm" variant={ticket.status === "answered" ? "primary" : "secondary"} className="w-full" onClick={() => openLink(ticket.url)}>
          <ExternalLink /> {ticket.status === "closed" ? t("inbox.ticket.openOnPortal") : t("inbox.ticket.replyOnPortal")}
        </Button>
      </div>
    </>
  )
}
