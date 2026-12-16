// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { openLink } from "@/api/links"
import { updateNow } from "@/api/updater"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { intlLocale, useT } from "@/i18n"
import type { Snapshot } from "@/lib/types"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/**
 * A new release of ROME VI itself: a card in the sidebar while it is available, downloading or
 * ready. The update is required: it installs on its own once no game or job runs
 * (forced-update.ts), so the card shows while one does, or on Linux, which updates from the page.
 */
export function LauncherUpdate() {
  const t = useT()
  const updater = useStore((s) => s.snap?.updater)

  if (!updater || !updater.tag) return null
  const tag = updater.tag
  if (updater.state === "available") {
    return (
      <Card>
        <p className="text-caption text-fg-2">{t("shell.update.out", { tag })}</p>
        <div className="mt-2 flex flex-wrap gap-1.5">
          <Button size="sm" variant="primary" onClick={() => void run(updateNow())}>{t("common.update")}</Button>
          <Button size="sm" variant="ghost" onClick={() => openLink(updater.releases)}>{t("shell.update.notes")}</Button>
        </div>
      </Card>
    )
  }
  if (updater.state === "downloading") {
    return (
      <Card>
        <p className="flex items-center gap-2 text-caption text-fg-2"><Spinner className="size-3" /> {t("shell.update.downloading", { tag })}</p>
      </Card>
    )
  }
  if (updater.state === "downloaded") {
    return (
      <Card>
        <p className="text-caption text-fg-2">{t("shell.update.ready", { tag })}</p>
        {updater.restart_error && <p className="mt-1 text-caption text-fg-3">{updater.restart_error}</p>}
        <div className="mt-2">
          <Button size="sm" variant="primary" onClick={() => void run(updateNow())}>{t("shell.update.restart")}</Button>
        </div>
      </Card>
    )
  }
  // A download that failed says why, and can be tried again or fetched from the Releases page.
  if (updater.state === "failed") {
    return (
      <Card>
        <p className="text-caption text-fg-2">{t("shell.update.failed", { tag })}</p>
        {updateError(updater, t) && <p className="mt-1 text-caption text-fg-3">{updateError(updater, t)}</p>}
        <div className="mt-2 flex flex-wrap gap-1.5">
          <Button size="sm" variant="primary" onClick={() => void run(updateNow())}>{t("common.retry")}</Button>
          <Button size="sm" variant="ghost" onClick={() => openLink(updater.releases)}>{t("shell.update.page")}</Button>
        </div>
      </Card>
    )
  }
  return null
}

/**
 * Why the update or its check failed. While GitHub limits requests from the player's network, the
 * time it stops, in the player's clock; otherwise the launcher's own words.
 */
export function updateError(updater: Snapshot["updater"], t: ReturnType<typeof useT>): string | null {
  if (updater.state === "failed" && updater.limited_until && updater.limited_until > Date.now()) {
    const time = new Intl.DateTimeFormat(intlLocale(), { hour: "2-digit", minute: "2-digit" }).format(new Date(updater.limited_until))
    return t("shell.update.limited", { time })
  }
  return updater.error
}

function Card({ children }: { children: React.ReactNode }) {
  return <div className="rounded-lg border border-line bg-fill-2 px-3 py-2.5">{children}</div>
}
