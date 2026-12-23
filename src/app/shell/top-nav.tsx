// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { useStore, type View } from "@/state/store"

const ITEMS = [
  { view: "library", key: "shell.nav.builds" },
  { view: "servers", key: "shell.nav.servers" },
  { view: "mods", key: "shell.nav.mods" },
  { view: "support", key: "shell.nav.support" },
  { view: "settings", key: "shell.nav.settings" },
] as const satisfies readonly { view: View; key: string }[]

/** PLAY (the Builds page) · SERVERS · MODS · SUPPORT · SETTINGS (MODS in Developer mode only), top right over every page; the current one is underlined in VIPortLive pink. */
export function TopNav({ onArt }: { onArt: boolean }) {
  const t = useT()
  const view = useStore((s) => s.view)
  const setView = useStore((s) => s.setView)
  // Mods is a developer page.
  const developer = useStore((s) => !!s.snap?.settings.developer.on)
  return (
    <nav aria-label={t("shell.nav.label")} className="flex items-center gap-[42px]">
      {ITEMS.filter((item) => developer || item.view !== "mods").map((item) => {
        const current = view === item.view
        return (
          <button
            key={item.view}
            type="button"
            onClick={() => setView(item.view)}
            aria-current={current ? "page" : undefined}
            className={cn(
              "no-drag relative -me-[0.1em] cursor-pointer rounded-[2px] font-display text-[16px] leading-[28px] font-bold tracking-[0.1em] uppercase transition-colors duration-150 [text-shadow:0_1px_10px_rgb(20_10_40/0.45)]",
              // Over the art the words stay white; on the other pages they follow the theme.
              // No underline: the current page is told by brightness alone.
              onArt ? (current ? "text-white" : "text-white/55 hover:text-white/85") : current ? "text-fg" : "text-fg-3 hover:text-fg-2",
              !onArt && "[text-shadow:none]",
            )}
          >
            {t(item.key)}
          </button>
        )
      })}
    </nav>
  )
}
