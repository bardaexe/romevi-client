import { useEffect, useState } from "react"
import { toast } from "sonner"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { intlLocale, useT } from "@/i18n"
import { openUrl } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { Snapshot } from "@/lib/types"

/** The release the player put off with "Later". Only that release is hidden; the next one shows. */
const LATER = "vilauncher.launcher-update-later"
/** The release announced with a notice, so the notice shows once per release. */
const ANNOUNCED = "vilauncher.launcher-update-announced"

/**
 * A new release of VILauncher itself: a card in the sidebar while it is available, downloading or
 * ready, and one notice when it first appears. Nothing installs until the player presses Update.
 */
export function LauncherUpdate() {
  const t = useT()
  const u = useStore((s) => s.snap?.updater)
  const [, rerender] = useState(0)

  useEffect(() => {
    if (!u || u.state !== "available" || !u.tag) return
    if (localStorage.getItem(ANNOUNCED) === u.tag) return
    localStorage.setItem(ANNOUNCED, u.tag)
    toast(t("shell.update.out", { tag: u.tag }), {
      description: t("shell.update.outHint"),
      duration: 12000,
      action: { label: t("common.update"), onClick: () => void run({ type: "update_now" }) },
    })
  }, [u?.state, u?.tag])

  if (!u || !u.tag) return null
  const tag = u.tag
  if (u.state === "available") {
    if (localStorage.getItem(LATER) === tag) return null
    return (
      <Card>
        <p className="text-caption text-fg-2">{t("shell.update.out", { tag })}</p>
        <div className="mt-2 flex flex-wrap gap-1.5">
          <Button size="sm" variant="primary" onClick={() => void run({ type: "update_now" })}>{t("common.update")}</Button>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => {
              localStorage.setItem(LATER, tag)
              rerender((n) => n + 1)
            }}
          >
            {t("common.later")}
          </Button>
          <Button size="sm" variant="ghost" onClick={() => void openUrl(u.releases)}>{t("shell.update.notes")}</Button>
        </div>
      </Card>
    )
  }
  if (u.state === "downloading") {
    return (
      <Card>
        <p className="flex items-center gap-2 text-caption text-fg-2"><Spinner className="size-3" /> {t("shell.update.downloading", { tag })}</p>
      </Card>
    )
  }
  if (u.state === "downloaded") {
    return (
      <Card>
        <p className="text-caption text-fg-2">{t("shell.update.ready", { tag })}</p>
        {u.restart_error && <p className="mt-1 text-caption text-fg-3">{u.restart_error}</p>}
        <div className="mt-2">
          <Button size="sm" variant="primary" onClick={() => void run({ type: "update_now" })}>{t("shell.update.restart")}</Button>
        </div>
      </Card>
    )
  }
  // A download that failed says why, and can be tried again or fetched from the Releases page.
  if (u.state === "failed") {
    return (
      <Card>
        <p className="text-caption text-fg-2">{t("shell.update.failed", { tag })}</p>
        {updateError(u, t) && <p className="mt-1 text-caption text-fg-3">{updateError(u, t)}</p>}
        <div className="mt-2 flex flex-wrap gap-1.5">
          <Button size="sm" variant="primary" onClick={() => void run({ type: "update_now" })}>{t("common.retry")}</Button>
          <Button size="sm" variant="ghost" onClick={() => void openUrl(u.releases)}>{t("shell.update.page")}</Button>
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
export function updateError(u: Snapshot["updater"], t: ReturnType<typeof useT>): string | null {
  if (u.state === "failed" && u.limited_until && u.limited_until > Date.now()) {
    const time = new Intl.DateTimeFormat(intlLocale(), { hour: "2-digit", minute: "2-digit" }).format(new Date(u.limited_until))
    return t("shell.update.limited", { time })
  }
  return u.error
}

function Card({ children }: { children: React.ReactNode }) {
  return <div className="rounded-lg border border-line bg-fill-2 px-3 py-2.5">{children}</div>
}
