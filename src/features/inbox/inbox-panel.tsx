// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ArrowLeft, X } from "lucide-react"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { ConversationView } from "./conversation-view"
import { InboxList } from "./inbox-list"
import { iconButton, labelClass, SignIn } from "./inbox-parts"
import { useInbox } from "./inbox-store"
import { TicketView } from "./ticket-view"

/*
 * The Messages sheet, as the portal's friends rail shows conversations and its Support page shows
 * tickets: the list first; a conversation or ticket opens in its place, with Back to the list.
 */

export function InboxPanel({ className, onClose }: { className?: string; onClose: () => void }) {
  const t = useT()
  const { data, signedIn, error, selected, show } = useInbox()
  return (
    <div className={cn("flex min-h-0 flex-col", className)}>
      <div className="flex min-h-[50px] shrink-0 items-center gap-1 ps-[14px] pe-[14px] pt-[18px]">
        {selected ? (
          <button className={iconButton} aria-label={t("inbox.back")} title={t("inbox.back")} onClick={() => show(null)}>
            <ArrowLeft className="rtl:rotate-180" />
          </button>
        ) : (
          <h2 className={cn(labelClass, "ps-2")}>{t("inbox.title")}</h2>
        )}
        <span className="flex-1" />
        <button className={iconButton} aria-label={t("inbox.close")} onClick={onClose}>
          <X />
        </button>
      </div>
      {signedIn === false ? (
        <SignIn />
      ) : selected?.kind === "conversation" ? (
        <ConversationView key={selected.id} id={selected.id} />
      ) : selected?.kind === "ticket" ? (
        <TicketView key={selected.id} id={selected.id} />
      ) : (
        <div className="min-h-0 flex-1 overflow-y-auto pb-4">
          <InboxList data={data} error={error} />
        </div>
      )}
    </div>
  )
}
