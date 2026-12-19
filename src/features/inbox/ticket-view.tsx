// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ExternalLink, LifeBuoy } from "lucide-react"
import { useEffect, useState } from "react"
import { messagesTicket } from "@/api/inbox"
import { openLink } from "@/api/links"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { TicketDetail, TicketMessage } from "@/lib/types"
import { cn } from "@/lib/utils"
import { dateTime } from "./inbox-format"
import { TicketStatus } from "./inbox-parts"
import { ThreadHeader } from "./thread-header"

/** One message on a ticket, as the portal's ticket page: a card, support's framed in accent. */
function TicketCard({ message }: { message: TicketMessage }) {
  const t = useT()
  const author = message.staff ? (message.author ? t("inbox.ticket.staffNamed", { name: message.author }) : t("inbox.ticket.staff")) : message.author ? `@${message.author}` : t("inbox.you")
  return (
    <li className={cn("rounded-lg border border-line bg-fill-1 p-4", message.staff && "border-accent/25 bg-accent/[0.04]")}>
      <div className="mb-2 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-secondary">
        <span className="font-medium text-fg">{author}</span>
        <span className="text-fg-4">{dateTime(message.created_at)}</span>
      </div>
      <p className="text-body leading-relaxed break-words whitespace-pre-wrap text-fg/90">{message.body}</p>
    </li>
  )
}

/**
 * One support ticket: its messages, oldest first, as the portal's ticket page shows them. The
 * player answers on that page (its reply box, attachments and closing live there).
 */
export function TicketView({ id, onClose }: { id: string; onClose: () => void }) {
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
      <div className="grid flex-1 place-items-center text-accent" aria-label={t("inbox.loading")}>
        <Spinner className="size-4" />
      </div>
    )
  }
  const picture = (
    <span className="grid size-8 shrink-0 place-items-center rounded-md bg-fill-3 text-fg-2">
      <LifeBuoy className="size-4" aria-hidden />
    </span>
  )
  const number = <span className="font-mono">{t("inbox.ticket.number", { number: ticket.number })}</span>
  return (
    <>
      <ThreadHeader picture={picture} title={ticket.subject} below={number} end={<TicketStatus status={ticket.status} />} onClose={onClose} />
      <ol className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-[14px] py-3">
        {ticket.messages.map((message) => (
          <TicketCard key={message.id} message={message} />
        ))}
      </ol>
      <div className="shrink-0 border-t border-line p-2">
        <Button size="sm" variant={ticket.status === "answered" ? "primary" : "secondary"} className="w-full" onClick={() => openLink(ticket.url)}>
          <ExternalLink /> {ticket.status === "closed" ? t("inbox.ticket.openOnPortal") : t("inbox.ticket.replyOnPortal")}
        </Button>
      </div>
    </>
  )
}
