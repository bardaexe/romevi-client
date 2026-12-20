// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Fragment } from "react"
import { Avatar } from "@/components/ui/picture"
import { useT } from "@/i18n"
import type { ChatLine, Speaker } from "@/lib/types"
import { cn } from "@/lib/utils"
import { dayLabel, joinsPrevious, messageClock, sameDay, timeOfDay } from "./inbox-format"

/*
 * A conversation's messages as the portal's thread draws them (romevi-portal web/src/features/
 * chat/components/messages.tsx): rows, not bubbles, a line between days, and messages from one
 * person within minutes under one name and picture, their time showing on hover.
 */

function DayLine({ iso }: { iso: string }) {
  const t = useT()
  return (
    <div className="flex items-center gap-3 py-3 text-caption text-fg-4">
      <span className="h-px flex-1 bg-line" />
      {dayLabel(iso, { today: t("inbox.today"), yesterday: t("inbox.yesterday") })}
      <span className="h-px flex-1 bg-line" />
    </div>
  )
}

function MessageRow({ message, joined, nameOf, pictureOf }: { message: ChatLine; joined: boolean; nameOf: (user: Speaker) => string; pictureOf: (user: Speaker) => string | null }) {
  return (
    <div className={cn("group flex gap-2.5 rounded-md px-1.5 hover:bg-fill-1", joined ? "py-0.5" : "mt-2 pt-1.5 pb-0.5")}>
      {joined ? (
        <span className="w-8 shrink-0 pt-0.5 text-end text-[10px] leading-5 text-fg-4 opacity-0 group-hover:opacity-100">{timeOfDay(message.created_at)}</span>
      ) : (
        <Avatar name={nameOf(message.user)} url={pictureOf(message.user)} className="size-8" />
      )}
      <div className="min-w-0 flex-1">
        {!joined && (
          <div className="flex items-baseline gap-2">
            <span className="text-body font-semibold text-fg">{nameOf(message.user)}</span>
            <span className="text-caption text-fg-4">{messageClock(message.created_at)}</span>
          </div>
        )}
        <p className="text-body break-words whitespace-pre-wrap text-fg-2">{message.text}</p>
      </div>
    </div>
  )
}

/** A conversation's messages, by day, oldest first. */
export function MessageList({ messages, nameOf, pictureOf }: { messages: ChatLine[]; nameOf: (user: Speaker) => string; pictureOf: (user: Speaker) => string | null }) {
  const t = useT()
  if (messages.length === 0) return <p className="pt-10 text-center text-secondary text-fg-3">{t("inbox.sayHello")}</p>
  return (
    <>
      {messages.map((message, i) => {
        const previous = messages[i - 1]
        const newDay = !previous || !sameDay(previous, message)
        return (
          <Fragment key={message.id}>
            {newDay && <DayLine iso={message.created_at} />}
            <MessageRow message={message} joined={joinsPrevious(previous, message)} nameOf={nameOf} pictureOf={pictureOf} />
          </Fragment>
        )
      })}
    </>
  )
}
