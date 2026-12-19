// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Users } from "lucide-react"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { messagesRead, messagesSend, messagesThread } from "@/api/inbox"
import { Avatar } from "@/components/ui/picture"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { ChatThread, FriendPerson, Speaker } from "@/lib/types"
import { Composer } from "./composer"
import { conversationTitle } from "./inbox-format"
import { myId, useInbox } from "./inbox-store"
import { MessageList } from "./message-list"
import { ThreadHeader } from "./thread-header"

/** An open conversation is read again this often while the window shows, for new messages. */
const THREAD_POLL_MS = 10_000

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

/** Sends a message and reads the conversation again; the error of the last try, if it failed. */
function useSend(id: string, load: () => Promise<void>) {
  const t = useT()
  const [error, setError] = useState<string | null>(null)
  const send = async (text: string) => {
    try {
      await messagesSend(id, text)
      setError(null)
      await load()
      return true
    } catch (caught) {
      setError(errorText(caught) || t("inbox.sendFailed"))
      return false
    }
  }
  return { send, error }
}

/** The header's picture and line: the other person and their username, or a group's tile and size. */
function Header({ thread, title, onClose }: { thread: ChatThread; title: string; onClose: () => void }) {
  const t = useT()
  const me = myId()
  const other = thread.kind === "direct" ? (thread.members.find((member) => member.id !== me) ?? thread.members[0]) : undefined
  const picture = other ? (
    <Avatar name={other.nickname} url={other.avatar_url} className="size-8" />
  ) : (
    <span className="grid size-8 shrink-0 place-items-center rounded-md bg-accent-soft text-accent-fg">
      <Users className="size-4" aria-hidden />
    </span>
  )
  const below = other ? `@${other.username}` : t("inbox.people", { count: thread.members.length })
  return <ThreadHeader picture={picture} title={title} below={below} onClose={onClose} />
}

/** One conversation, as the portal's thread: its header, its messages, newest at the bottom, and the reply box. */
export function ConversationView({ id, onClose }: { id: string; onClose: () => void }) {
  const t = useT()
  const { thread, error, load } = useThread(id)
  const sending = useSend(id, load)
  const list = useRef<HTMLDivElement>(null)
  const me = myId()
  const count = thread?.messages.length ?? 0
  useEffect(() => {
    list.current?.scrollTo({ top: list.current.scrollHeight })
  }, [count])
  // The people in it, as the portal knows them: their names and pictures win over the messages'.
  const people = useMemo(() => new Map<string, FriendPerson>((thread?.members ?? []).map((person) => [person.id, person])), [thread])
  if (!thread) {
    return error ? (
      <p className="px-[22px] pt-5 text-secondary text-bad">{error}</p>
    ) : (
      <div className="grid flex-1 place-items-center text-accent" aria-label={t("inbox.loading")}>
        <Spinner className="size-4" />
      </div>
    )
  }
  const nameOf = (user: Speaker) => people.get(user.id)?.nickname ?? user.name
  const pictureOf = (user: Speaker) => {
    const person = people.get(user.id)
    return person ? person.avatar_url : user.image
  }
  const members = thread.members.map((person) => ({ id: person.id, name: person.nickname, image: person.avatar_url }))
  const title = conversationTitle({ kind: thread.kind, name: thread.name, members }, me, { group: t("inbox.group"), conversation: t("inbox.conversation") })
  return (
    <>
      <Header thread={thread} title={title} onClose={onClose} />
      <div ref={list} className="min-h-0 flex-1 overflow-y-auto px-1.5 py-3" aria-live="polite">
        <MessageList messages={thread.messages} nameOf={nameOf} pictureOf={pictureOf} />
        {error && <p className="px-1.5 pt-2 text-caption text-bad">{error}</p>}
      </div>
      {thread.can_send ? (
        <Composer onSend={sending.send} placeholder={t("inbox.write", { name: title })} error={sending.error} />
      ) : (
        <p className="shrink-0 border-t border-line px-4 py-3 text-secondary text-fg-3">
          {thread.reason === "not_friends" ? t("inbox.cannotSend.not_friends", { name: title }) : t("inbox.cannotSend.cannot_message", { name: title })}
        </p>
      )}
    </>
  )
}
