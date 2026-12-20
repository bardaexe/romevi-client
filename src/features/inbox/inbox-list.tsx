// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { LifeBuoy, MessageSquare, Users } from "lucide-react"
import { Avatar } from "@/components/ui/picture"
import { useT } from "@/i18n"
import type { ChatConversation, Inbox, SupportTicket } from "@/lib/types"
import { cn } from "@/lib/utils"
import { ago, conversationTitle, others } from "./inbox-format"
import { EmailNotice, Label, TicketStatus } from "./inbox-parts"
import { myId, useInbox } from "./inbox-store"

/** The portal's friends-list row: 52 px, its hover a rounded fill inset from the sheet's edges. */
const rowClass = "group/row relative flex h-[52px] w-full cursor-pointer items-center gap-3 ps-4 pe-[14px] text-start focus-visible:outline-none"
const rowHover = "absolute inset-y-[4px] start-[10px] end-[10px] rounded-lg transition-colors duration-150 group-focus-visible/row:bg-fill-1 group-hover/row:bg-fill-1"
/** Above this the unread count shows as "99+" (the portal's). */
const UNREAD_SHOWN_MAX = 99
/** The ticket categories the portal names, by the API's code, to their message's key; any other shows as it comes. */
const CATEGORY_KEYS: Record<string, "server" | "asset" | "account" | "billing" | "bug" | "somethingElse" | undefined> = { server: "server", asset: "asset", account: "account", billing: "billing", bug: "bug", other: "somethingElse" }

/** The placeholder rows while the list loads (the portal's three). */
const SKELETON_ROWS = [0, 1, 2]

/** A count of unread messages, as the portal's rows draw it. */
function Unread({ count }: { count: number }) {
  const t = useT()
  if (!count) return null
  return (
    <span className="tabular-nums relative grid h-[18px] min-w-[18px] shrink-0 place-items-center rounded-full bg-accent px-1.5 text-[11px] font-semibold text-white" aria-label={t("inbox.unread", { count })}>
      {count > UNREAD_SHOWN_MAX ? `${UNREAD_SHOWN_MAX}+` : count}
    </span>
  )
}

/** A conversation: the other person's picture or the group's tile, its title, the last message, the unread count. */
function ConversationRow({ conversation }: { conversation: ChatConversation }) {
  const t = useT()
  const show = useInbox((s) => s.show)
  const me = myId()
  const title = conversationTitle(conversation, me, { group: t("inbox.group"), conversation: t("inbox.conversation") })
  const last = conversation.last
  const group = conversation.kind === "group"
  const who = last && last.user.id === me ? t("inbox.you") : last?.user.name
  const below = last ? `${group ? `${who}: ` : ""}${last.text}` : group ? t("inbox.people", { count: conversation.members.length }) : t("inbox.noMessages")
  const face = others(conversation.members, me)[0]
  return (
    <li>
      <button className={rowClass} onClick={() => show({ kind: "conversation", id: conversation.id })}>
        <span aria-hidden className={rowHover} />
        {group ? (
          <span className="relative ms-[2px] grid size-8 shrink-0 place-items-center rounded-md bg-accent-soft text-accent-fg">
            <Users className="size-4" aria-hidden />
          </span>
        ) : (
          <span className="relative ms-[2px] shrink-0">
            <Avatar name={face?.name ?? title} url={face?.image ?? null} />
          </span>
        )}
        <span className="relative min-w-0 flex-1">
          <span className={cn("block truncate text-body font-semibold", conversation.unread ? "text-fg" : "text-fg-2")}>{title}</span>
          <span className="block truncate text-[12px] leading-[16px] text-fg-3">{below}</span>
        </span>
        <Unread count={conversation.unread} />
      </button>
    </li>
  )
}

/** A ticket, as the portal's Support list: the subject, "#12 · A bug · updated 2 hours ago", its status. */
function TicketRow({ ticket }: { ticket: SupportTicket }) {
  const t = useT()
  const show = useInbox((s) => s.show)
  const categoryKey = CATEGORY_KEYS[ticket.category]
  const category = categoryKey ? t(`inbox.ticket.category.${categoryKey}`) : ticket.category
  return (
    <li>
      <button className={rowClass} onClick={() => show({ kind: "ticket", id: ticket.id })}>
        <span aria-hidden className={rowHover} />
        <span className="relative ms-[2px] grid size-8 shrink-0 place-items-center rounded-md bg-fill-3 text-fg-2">
          <LifeBuoy className="size-4" aria-hidden />
        </span>
        <span className="relative min-w-0 flex-1">
          <span className={cn("block truncate text-body font-semibold", ticket.status === "answered" ? "text-fg" : "text-fg-2")}>{ticket.subject}</span>
          <span className="block truncate text-[12px] leading-[16px] text-fg-3">
            <span className="font-mono text-fg-4">{t("inbox.ticket.number", { number: ticket.number })}</span> · {category} · {t("inbox.ticket.updated", { ago: ago(ticket.updated_at) })}
          </span>
        </span>
        <span className="relative">
          <TicketStatus status={ticket.status} />
        </span>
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
      <div className="flex flex-col gap-1 px-[14px] pt-5" aria-busy="true" aria-label={t("inbox.loading")}>
        {SKELETON_ROWS.map((row) => (
          <div key={row} className="flex h-[44px] items-center gap-3 px-1">
            <div className="size-8 animate-pulse rounded-md bg-fill-2 motion-reduce:animate-none" />
            <div className="h-3 w-24 animate-pulse rounded bg-fill-2 motion-reduce:animate-none" />
          </div>
        ))}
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
