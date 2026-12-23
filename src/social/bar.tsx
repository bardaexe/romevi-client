// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useIncomingCount, useUnreadMessages } from "@romevi/social"
import { Avatar } from "@romevi/social/ui/avatar"
import { X } from "lucide-react"
import { closeOverlay } from "@/api/social-link"
import { useOpenProfile } from "@/features/social/open-profile"
import { useSettingsTab } from "./settings-tab"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { useAccount } from "@/state/account"
import { useStore, type View } from "@/state/store"

const TABS = [
  { view: "friends", key: "club.tabs.friends" },
  { view: "servers", key: "club.tabs.servers" },
  { view: "library", key: "club.tabs.game" },
  { view: "settings", key: "club.tabs.settings" },
  { view: "support", key: "club.tabs.support" },
] as const satisfies readonly { view: View; key: string }[]

/** The overlay's top bar: the mark, the tabs, who is signed in, and the way back to the game. */
export function Bar() {
  const t = useT()
  const view = useStore((s) => s.view)
  const setView = useStore((s) => s.setView)
  const account = useAccount((s) => s.account)
  const showProfile = useOpenProfile((s) => s.show)
  const showSettings = useSettingsTab((s) => s.show)
  const go = (to: View) => {
    showProfile(null)
    setView(to)
  }
  return (
    <header className="relative z-30 flex h-16 shrink-0 items-center gap-8 border-b border-line bg-page ps-5 pe-3">
      <span className="flex items-center gap-3">
        <img src="/logo.png" alt="" className="h-9 w-auto" draggable={false} />
        <span className="font-display text-[20px] font-bold tracking-[-0.01em] whitespace-nowrap text-fg">ROME VI</span>
      </span>
      <nav aria-label={t("club.tabs.label")} className="flex items-center gap-8">
        {TABS.map((tab) => (
          <button
            key={tab.view}
            type="button"
            aria-current={view === tab.view ? "page" : undefined}
            onClick={() => go(tab.view)}
            className={cn(
              "relative cursor-pointer rounded-[2px] font-display text-[16px] leading-[28px] font-bold tracking-[0.1em] uppercase transition-colors duration-150",
              view === tab.view ? "text-fg" : "text-fg-3 hover:text-fg-2",
            )}
          >
            {t(tab.key)}
            {tab.view === "friends" && account && <Waiting />}
          </button>
        ))}
      </nav>
      <span className="flex-1" />
      {account && (
        <button
          type="button"
          aria-label={t("club.account")}
          title={account.nickname}
          onClick={() => {
            showSettings("account")
            go("settings")
          }}
          className="flex cursor-pointer items-center gap-3 rounded-md px-2 py-1 hover:bg-fill-2"
        >
          <span className="max-w-[180px] truncate text-body font-medium text-fg-2">{account.nickname}</span>
          <Avatar name={account.nickname} url={account.avatar_url ?? null} />
        </button>
      )}
      <button type="button" aria-label={t("club.close")} title={t("club.close")} onClick={() => void closeOverlay()} className="grid size-10 cursor-pointer place-items-center rounded-md text-fg-3 hover:bg-fill-2 hover:text-fg">
        <X className="size-5" />
      </button>
    </header>
  )
}

/** The Friends tab's dot: requests and unread messages wait. */
function Waiting() {
  const t = useT()
  const count = useIncomingCount() + useUnreadMessages()
  if (!count) return null
  return <span role="img" aria-label={t("club.friendsWaiting", { count })} className="absolute -end-3 top-1 size-2 rounded-full bg-accent" />
}
