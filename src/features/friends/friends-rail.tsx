// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Users } from "lucide-react"
import { Dialog as D } from "radix-ui"
import { useState } from "react"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { FriendsPanel } from "./friends-panel"
import { useIncomingCount } from "./friends-store"

/** The rail's width, as the portal's (romevi-portal web/src/layouts/app-shell.tsx). */
export const RAIL_WIDTH = "w-[clamp(248px,20vw,288px)]"

/**
 * Wide windows: the friends list down the right edge, the sidebar's mirror. It starts under the
 * window's controls, its title level with the page nav.
 */
export function FriendsRail() {
  const t = useT()
  return (
    <aside aria-label={t("friends.title")} className={cn("hidden shrink-0 flex-col border-s border-line bg-page/55 backdrop-blur-lg xl:flex", RAIL_WIDTH)}>
      <FriendsPanel className="h-full" />
    </aside>
  )
}

/** Narrower windows: a button in the nav row that opens the friends list from the right, with a dot for requests. */
export function FriendsButton({ onArt, className }: { onArt: boolean; className?: string }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const incoming = useIncomingCount()
  const label = incoming ? t("friends.openWithRequests", { count: incoming }) : t("friends.open")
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
          <Users className="size-[18px]" strokeWidth={1.75} />
          {incoming > 0 && <span aria-hidden className="absolute top-1.5 end-1.5 size-2 rounded-full bg-accent" />}
        </button>
      </D.Trigger>
      <D.Portal>
        <D.Overlay className="fixed inset-0 z-40 bg-black/45 backdrop-blur-[2px] animate-[fade-in_180ms_ease-out]" />
        <D.Content
          aria-describedby={undefined}
          className={cn("fixed inset-y-0 end-0 z-50 flex flex-col border-s border-line bg-page pt-[28px] outline-none", RAIL_WIDTH)}
        >
          <D.Title className="sr-only">{t("friends.title")}</D.Title>
          <FriendsPanel className="h-full" onClose={() => setOpen(false)} />
        </D.Content>
      </D.Portal>
    </D.Root>
  )
}
