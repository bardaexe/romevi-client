// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { HardDrive } from "lucide-react"
import { Button } from "@/components/ui/button"
import { useSettingsSection } from "@/features/settings/sections"
import { formatList, useT } from "@/i18n"
import type { OfflineFolder } from "@/lib/types"
import { useStore } from "@/state/store"

/**
 * A chosen folder is on a drive that is not connected (an unplugged external SSD). Every folder
 * on it is named, not only the game's: installs, updates, Play, the cache and the saves there
 * all stop working until the drive is back or the folder is changed. Plain strip at the foot of
 * the page; it goes away by itself when the drive comes back.
 */
export function OfflineStrip() {
  const t = useT()
  const offline = useStore((s) => s.snap?.offline) ?? []
  const setView = useStore((s) => s.setView)
  const setSection = useSettingsSection((s) => s.setActive)
  if (!offline.length) return null
  const drives = [...new Set(offline.map((f) => f.drive))]
  const what = (folder: OfflineFolder) => t(`shell.offline.folders.${folder.what}`)
  const onlyGame = offline.every((f) => f.what === "game")
  const open = () => {
    setView("settings")
    setSection(onlyGame ? "game" : "storage")
  }
  return (
    <div role="status" className="absolute inset-x-0 bottom-0 z-30 flex items-center gap-3 border-t border-line bg-page/95 px-6 py-3">
      <HardDrive className="size-4 shrink-0 text-warn" aria-hidden />
      <p className="min-w-0 flex-1 text-secondary text-fg-2">
        <span className="font-medium text-fg">{t("shell.offline.title", { drives: formatList(drives) })}</span>{" "}
        {t("shell.offline.body", { folders: formatList(offline.map(what)) })}
      </p>
      <Button size="sm" variant="ghost" onClick={open}>
        {t("shell.offline.change")}
      </Button>
    </div>
  )
}
