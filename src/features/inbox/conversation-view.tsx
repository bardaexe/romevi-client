// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { SendHorizontal } from "lucide-react"
import { useCallback, useEffect, useRef, useState } from "react"
import { messagesRead, messagesSend, messagesThread } from "@/api/inbox"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { ChatLine, ChatThread } from "@/lib/types"
import { cn } from "@/lib/utils"
import { conversationTitle, formatWhen } from "./inbox-format"
import { iconButton } from "./inbox-parts"
import { myId, useInbox } from "./inbox-store"

/** An open conversation is read again this often while the window shows, for new messages. */
const THREAD_POLL_MS = 10_000
/** The most characters in one message (the portal's limit). */
const MESSAGE_MAX_CHARS = 2000

const errorText = (error: unknown) => (typeof error === "string" ? error : String(error))

/** Reads the conversation now and every few seconds; marks it read whenever unread messages show. */
function useThread(id: string) {
  const [thread, setThread] = useState<ChatThread | null>(null)
  const [error, setError] = useState<string | null>(null)
  const reloadInbox = useInbox((s) => s.load)
  const load = useCallback(async () => {
    try {
      const next = await messagesThread(id)
      setThread(next)
      setError(null)
      if (next.unread > 0) await messagesRead(id).then(reloadInbox, () => undefined)
    } catch (caught) {
      setError(errorText(caught))
    }
  }, [id, reloadInbox])
  useEffect(() => {
    void load()
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible") void load()
    }, THREAD_POLL_MS)
    return () => window.clearInterval(timer)
  }, [load])
  return { thread, error, load }
}

function Message({ line, mine }: { line: ChatLine; mine: boolean }) {
  return (
    <li className={cn("flex flex-col gap-0.5", mine ? "items-end" : "items-start")}>
      {!mine && <span className="px-1 text-[11px] font-medium text-fg-3">{line.user.name}</span>}
      <p className={cn("max-w-[85%] rounded-lg px-3 py-1.5 text-secondary break-words whitespace-pre-wrap", mine ? "bg-accent text-white" : "bg-fill-2 text-fg")}>{line.text}</p>
      <span className="px-1 text-[10px] text-fg-4">{formatWhen(line.created_at)}</span>
    </li>
  )
}

function Composer({ id, thread, onSent }: { id: string; thread: ChatThread; onSent: () => Promise<void> }) {
  const t = useT()
  const [text, setText] = useState("")
  const [sending, setSending] = useState(false)
  const [error, setError] = useState<string | null>(null)
  if (!thread.can_send) {
    const reason = thread.reason === "not_friends" ? t("inbox.cannotSend.not_friends") : t("inbox.cannotSend.cannot_message")
    return <p className="border-t border-line px-[18px] py-3 text-caption text-fg-3">{reason}</p>
  }
  const send = async () => {
    if (!text.trim() || sending) return
    setSending(true)
    try {
      await messagesSend(id, text)
      setText("")
      setError(null)
      await onSent()
    } catch (caught) {
      setError(errorText(caught) || t("inbox.sendFailed"))
    } finally {
      setSending(false)
    }
  }
  return (
    <form
      className="border-t border-line px-[14px] py-3"
      onSubmit={(event) => {
        event.preventDefault()
        void send()
      }}
    >
      <div className="flex items-end gap-1 rounded-md border border-line bg-fill-1 py-1 ps-2.5 pe-1 focus-within:border-accent/60 focus-within:ring-2 focus-within:ring-accent/25">
        <textarea
          value={text}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault()
              void send()
            }
          }}
          rows={2}
          maxLength={MESSAGE_MAX_CHARS}
          placeholder={t("inbox.write")}
          aria-label={t("inbox.write")}
          className="max-h-32 min-w-0 flex-1 resize-none bg-transparent py-1 text-secondary text-fg placeholder:text-fg-4 focus:outline-none"
        />
        <button type="submit" className={cn(iconButton, "text-accent-fg")} disabled={!text.trim() || sending} aria-label={t("inbox.send")} title={t("inbox.send")}>
          {sending ? <Spinner className="size-3.5" /> : <SendHorizontal className="rtl:rotate-180" />}
        </button>
      </div>
      {error && <p className="ps-0.5 pt-1.5 text-caption text-bad">{error}</p>}
    </form>
  )
}

/** One conversation: its messages, newest at the bottom, and the reply box. */
export function ConversationView({ id }: { id: string }) {
  const t = useT()
  const { thread, error, load } = useThread(id)
  const list = useRef<HTMLDivElement>(null)
  const me = myId()
  const count = thread?.messages.length ?? 0
  useEffect(() => {
    list.current?.scrollTo({ top: list.current.scrollHeight })
  }, [count])
  if (!thread) {
    return error ? (
      <p className="px-[22px] pt-5 text-secondary text-bad">{error}</p>
    ) : (
      <div className="grid place-items-center pt-10 text-fg-3" aria-label={t("inbox.loading")}>
        <Spinner className="size-5" />
      </div>
    )
  }
  const members = thread.members.map((person) => ({ id: person.id, name: person.nickname, image: person.avatar_url }))
  const title = conversationTitle({ kind: thread.kind, name: thread.name, members }, me, { group: t("inbox.group"), conversation: t("inbox.conversation") })
  return (
    <>
      <h3 className="truncate px-[22px] pb-2 text-body font-semibold text-fg">{title}</h3>
      <div ref={list} className="min-h-0 flex-1 overflow-y-auto border-t border-line px-[14px] py-3">
        {thread.messages.length === 0 ? (
          <p className="pt-2 text-center text-caption text-fg-4">{t("inbox.noMessages")}</p>
        ) : (
          <ul className="flex flex-col gap-2.5">
            {thread.messages.map((line) => (
              <Message key={line.id} line={line} mine={line.user.id === me} />
            ))}
          </ul>
        )}
        {error && <p className="pt-2 text-caption text-bad">{error}</p>}
      </div>
      <Composer id={id} thread={thread} onSent={load} />
    </>
  )
}
