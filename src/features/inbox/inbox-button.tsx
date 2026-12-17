// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { MessageSquare } from "lucide-react"
import { Dialog as D } from "radix-ui"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { InboxPanel } from "./inbox-panel"
import { useInbox, useUnreadCount } from "./inbox-store"

/** The sheet's width: wider than the friends list, for messages to read. */
const SHEET_WIDTH = "w-[min(380px,100vw)]"
/** Above this the count shows as "9+". */
const COUNT_SHOWN_MAX = 9

/**
 * The top bar's Messages button, on every width: the count of unread messages and answered
 * tickets, and the sheet with them from the right (as the friends list on narrower windows).
 */
export function InboxButton({ onArt, className }: { onArt: boolean; className?: string }) {
  const t = useT()
  const open = useInbox((s) => s.open)
  const setOpen = useInbox((s) => s.setOpen)
  const count = useUnreadCount()
  const label = count ? t("inbox.openWithUnread", { count }) : t("inbox.open")
  return (
    <D.Root open={open} onOpenChange={setOpen}>
      <D.Trigger asChild>
        <button
          aria-label={label}
          title={label}
          className={cn(
            "no-drag relative grid size-9 cursor-pointer place-items-center rounded-md transition-colors duration-150",
            onArt ? "text-white/70 hover:bg-white/10 hover:text-white" : "text-fg-3 hover:bg-fill-2 hover:text-fg",
            className,
          )}
        >
          <MessageSquare className="size-[18px]" strokeWidth={1.75} />
          {count > 0 && (
            <span aria-hidden className="tabular-nums absolute -top-0.5 -end-0.5 grid h-[16px] min-w-[16px] place-items-center rounded-full bg-accent px-1 text-[10px] font-semibold text-white">
              {count > COUNT_SHOWN_MAX ? `${COUNT_SHOWN_MAX}+` : count}
            </span>
          )}
        </button>
      </D.Trigger>
      <D.Portal>
        <D.Overlay className="fixed inset-0 z-40 bg-black/45 backdrop-blur-[2px] animate-[fade-in_180ms_ease-out]" />
        <D.Content aria-describedby={undefined} className={cn("fixed inset-y-0 end-0 z-50 flex flex-col border-s border-line bg-page pt-[28px] outline-none", SHEET_WIDTH)}>
          <D.Title className="sr-only">{t("inbox.title")}</D.Title>
          <InboxPanel className="h-full" onClose={() => setOpen(false)} />
        </D.Content>
      </D.Portal>
    </D.Root>
  )
}
