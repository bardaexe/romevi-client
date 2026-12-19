// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { SendHorizontal } from "lucide-react"
import { useLayoutEffect, useRef, useState } from "react"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"

/** The tallest the message box grows as you type, in pixels; past it, it scrolls (the portal's). */
const MAX_HEIGHT_PX = 180
/** The most characters in one message (the portal's limit). */
const MESSAGE_MAX_CHARS = 2000
/** Within this many characters of the limit, the count of those left shows. */
const COUNT_SHOWN_WITHIN = 200

/**
 * The box a message is written in, as the portal's composer: one line that grows, Enter sends,
 * Shift+Enter starts a new line. `onSend` resolves true once sent (the box then empties).
 */
export function Composer({ onSend, placeholder, error }: { onSend: (text: string) => Promise<boolean>; placeholder: string; error: string | null }) {
  const t = useT()
  const [text, setText] = useState("")
  const [sending, setSending] = useState(false)
  const box = useRef<HTMLTextAreaElement>(null)
  useLayoutEffect(() => {
    const element = box.current
    if (!element) return
    element.style.height = "auto"
    element.style.height = `${Math.min(element.scrollHeight, MAX_HEIGHT_PX)}px`
  }, [text])
  const submit = async () => {
    const trimmed = text.trim()
    if (!trimmed || sending || trimmed.length > MESSAGE_MAX_CHARS) return
    setSending(true)
    const sent = await onSend(trimmed)
    setSending(false)
    if (sent) setText("")
    box.current?.focus()
  }
  return (
    <form
      className="shrink-0 border-t border-line p-2"
      onSubmit={(event) => {
        event.preventDefault()
        void submit()
      }}
    >
      <div className="flex items-end gap-2 rounded-lg border border-line bg-fill-1 py-1.5 ps-3 pe-1.5 focus-within:border-accent/60 focus-within:ring-2 focus-within:ring-accent/25">
        <textarea
          ref={box}
          rows={1}
          value={text}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
              event.preventDefault()
              void submit()
            }
          }}
          placeholder={placeholder}
          aria-label={placeholder}
          maxLength={MESSAGE_MAX_CHARS}
          className="max-h-[180px] min-h-8 flex-1 resize-none bg-transparent py-1.5 text-body text-fg placeholder:text-fg-4 focus:outline-none"
        />
        <Button type="submit" size="icon-sm" variant="primary" aria-label={t("inbox.send")} title={t("inbox.send")} disabled={!text.trim() || sending}>
          {sending ? <Spinner className="size-4 text-white" /> : <SendHorizontal className="rtl:rotate-180" />}
        </Button>
      </div>
      {text.length > MESSAGE_MAX_CHARS - COUNT_SHOWN_WITHIN && <p className="ps-1 pt-1 text-caption text-fg-4">{t("inbox.charactersLeft", { count: MESSAGE_MAX_CHARS - text.length })}</p>}
      {error && <p className="ps-1 pt-1 text-caption text-bad">{error}</p>}
    </form>
  )
}
