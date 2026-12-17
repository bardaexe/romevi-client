// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { LifeBuoy, MessageSquare, Users } from "lucide-react"
import { Avatar } from "@/components/ui/picture"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { ChatConversation, Inbox, SupportTicket } from "@/lib/types"
import { cn } from "@/lib/utils"
import { conversationTitle, formatWhen, others } from "./inbox-format"
import { EmailNotice, Label } from "./inbox-parts"
import { myId, useInbox } from "./inbox-store"

const rowClass = "group/row relative flex w-full cursor-pointer items-center gap-3 py-2 ps-4 pe-[14px] text-start"
const rowHover = "absolute inset-y-[2px] start-[10px] end-[10px] rounded-lg transition-colors duration-150 group-focus-visible/row:bg-fill-1 group-hover/row:bg-fill-1"

/** A count of unread messages, as the portal's rows draw it. */
function Unread({ count }: { count: number }) {
  const t = useT()
  if (!count) return null
  return (
    <span className="tabular-nums relative grid h-[18px] min-w-[18px] place-items-center rounded-full bg-accent px-1.5 text-[11px] font-semibold text-white" aria-label={t("inbox.unread", { count })}>
      {count}
    </span>
  )
}

function ConversationRow({ conversation }: { conversation: ChatConversation }) {
  const t = useT()
  const show = useInbox((s) => s.show)
  const me = myId()
  const title = conversationTitle(conversation, me, { group: t("inbox.group"), conversation: t("inbox.conversation") })
  const last = conversation.last
  const who = last && last.user.id === me ? t("inbox.you") : last?.user.name
  const face = others(conversation.members, me)[0]
  return (
    <li>
      <button className={rowClass} onClick={() => show({ kind: "conversation", id: conversation.id })}>
        <span aria-hidden className={rowHover} />
        <span className="relative ms-[2px] shrink-0">
          {conversation.kind === "group" ? (
            <span className="grid size-8 place-items-center rounded-md bg-fill-3 text-fg-2">
              <Users className="size-4" aria-hidden />
            </span>
          ) : (
            <Avatar name={face?.name ?? title} url={face?.image ?? null} />
          )}
        </span>
        <span className="relative min-w-0 flex-1">
          <span className={cn("block truncate text-body font-semibold", conversation.unread ? "text-fg" : "text-fg-2")}>{title}</span>
          <span className="block truncate text-[12px] leading-[16px] text-fg-3">{last ? `${group(conversation) ? `${who}: ` : ""}${last.text}` : t("inbox.noMessages")}</span>
        </span>
        <span className="relative flex shrink-0 flex-col items-end gap-1">
          <span className="text-[11px] text-fg-4">{formatWhen(conversation.at)}</span>
          <Unread count={conversation.unread} />
        </span>
      </button>
    </li>
  )
}

const group = (conversation: ChatConversation) => conversation.kind === "group"

function TicketRow({ ticket }: { ticket: SupportTicket }) {
  const t = useT()
  const show = useInbox((s) => s.show)
  const answered = ticket.status === "answered"
  return (
    <li>
      <button className={rowClass} onClick={() => show({ kind: "ticket", id: ticket.id })}>
        <span aria-hidden className={rowHover} />
        <span className="relative ms-[2px] grid size-8 shrink-0 place-items-center rounded-md bg-fill-3 text-fg-2">
          <LifeBuoy className="size-4" aria-hidden />
        </span>
        <span className="relative min-w-0 flex-1">
          <span className={cn("block truncate text-body font-semibold", answered ? "text-fg" : "text-fg-2")}>{ticket.subject}</span>
          <span className={cn("block truncate text-[12px] leading-[16px]", answered ? "text-accent-fg" : "text-fg-3")}>
            {t("inbox.ticket.number", { number: ticket.number })} · {t(`inbox.ticket.${ticket.status}`)}
          </span>
        </span>
        <span className="relative text-[11px] text-fg-4">{formatWhen(ticket.updated_at)}</span>
      </button>
    </li>
  )
}

function Empty() {
  const t = useT()
  return (
    <div className="flex flex-col items-start gap-1 px-[22px] pt-5">
      <MessageSquare className="mb-2 size-6 text-fg-4" strokeWidth={1.5} aria-hidden />
      <p className="text-body font-medium text-fg">{t("inbox.none.title")}</p>
      <p className="text-secondary text-fg-3">{t("inbox.none.body")}</p>
    </div>
  )
}

/** The sheet's list: the email notice, the conversations, then the support tickets. */
export function InboxList({ data, error }: { data: Inbox | null; error: string | null }) {
  const t = useT()
  if (!data) {
    return error ? (
      <p className="px-[22px] pt-5 text-secondary text-bad">{error}</p>
    ) : (
      <div className="grid place-items-center pt-10 text-fg-3" aria-label={t("inbox.loading")}>
        <Spinner className="size-5" />
      </div>
    )
  }
  const unreadMessages = data.conversations.reduce((total, conversation) => total + conversation.unread, 0)
  const answered = data.tickets.filter((ticket) => ticket.status === "answered").length
  return (
    <>
      <EmailNotice />
      {error && <p className="px-[22px] pt-3 text-caption text-bad">{error}</p>}
      {data.conversations.length === 0 && data.tickets.length === 0 && <Empty />}
      {!data.chat && <p className="px-[22px] pt-4 text-caption text-fg-4">{t("inbox.noChat")}</p>}
      {data.conversations.length > 0 && (
        <section aria-label={t("inbox.conversations")}>
          <Label count={unreadMessages}>{t("inbox.conversations")}</Label>
          <ul>
            {data.conversations.map((conversation) => (
              <ConversationRow key={conversation.id} conversation={conversation} />
            ))}
          </ul>
        </section>
      )}
      {data.tickets.length > 0 && (
        <section aria-label={t("inbox.support")}>
          <Label count={answered}>{t("inbox.support")}</Label>
          <ul>
            {data.tickets.map((ticket) => (
              <TicketRow key={ticket.id} ticket={ticket} />
            ))}
          </ul>
        </section>
      )}
    </>
  )
}
