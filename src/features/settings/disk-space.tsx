// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { clearCache, scanStorage } from "@/api/fix"
import { clearPrevious } from "@/api/install"
import { useCallback, useEffect, useState } from "react"
import { RefreshCw } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Spinner } from "@/components/ui/spinner"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"
import { formatBytes, useT } from "@/i18n"
import type { StorageView } from "@/lib/types"

/** What ROME VI takes on disk, largest first, and the parts that are safe to clear.
 *  Projects with nothing on disk are left out. Saves are counted but never offered. */
export function DiskSpace() {
  const t = useT()
  const busy = useStore((s) => s.snap!.job.running || s.snap!.active_builds > 0)
  const [view, setView] = useState<StorageView | null>(null)
  const [scanning, setScanning] = useState(false)
  // The button waiting for its second click, as "cache:<slug>" or "previous:<slug>".
  const [armed, setArmed] = useState<string | null>(null)

  const scan = useCallback(async () => {
    setScanning(true)
    const next = await run(scanStorage())
    if (next) setView(next)
    setScanning(false)
  }, [])

  useEffect(() => {
    void scan()
  }, [scan])

  const clear = async (kind: "cache" | "previous", repo: string, key: string) => {
    if (armed !== key) {
      setArmed(key)
      return
    }
    setArmed(null)
    await run(
      kind === "cache" ? clearCache(repo) : clearPrevious(repo),
      kind === "cache" ? t("settings.disk.cacheCleared") : t("settings.disk.previousCleared"),
    )
    await scan()
  }

  const rows = (view?.projects ?? [])
    .map((p) => ({ ...p, total: p.sources + p.builds + p.previous + p.cache + p.saves }))
    .filter((p) => p.total > 0)
    .sort((a, b) => b.total - a.total)
  const freeable = rows.reduce((sum, p) => sum + p.previous + p.cache, 0)

  return (
    <Group title={t("settings.disk.title")} description={t("settings.disk.description")}>
      <Row
        label={view ? t("settings.disk.total", { size: formatBytes(view.total_bytes) }) : t("settings.disk.measuring")}
        hint={
          view && (
            <>
              {view.free_bytes != null && t("settings.disk.free", { free: formatBytes(view.free_bytes) })}{" "}
              {freeable > 0 ? t("settings.disk.freeable", { size: formatBytes(freeable) }) : t("settings.disk.nothingToFree")}
            </>
          )
        }
      >
        <Button size="sm" variant="ghost" disabled={scanning} onClick={() => void scan()}>
          {scanning ? <Spinner /> : <RefreshCw />} {t("common.refresh")}
        </Button>
      </Row>
      {view && rows.length === 0 && <p className="py-4 text-secondary text-fg-3">{t("settings.disk.empty")}</p>}
      {rows.map((row) => {
        const cacheKey = `cache:${row.slug}`
        const previousKey = `previous:${row.slug}`
        const parts = [
          row.builds > 0 && t("settings.disk.build", { size: formatBytes(row.builds) }),
          row.sources > 0 && t("settings.disk.sources", { size: formatBytes(row.sources) }),
          row.previous > 0 && t("settings.disk.previous", { size: formatBytes(row.previous) }),
          row.cache > 0 && t("settings.disk.cache", { size: formatBytes(row.cache) }),
          row.saves > 0 && t("settings.disk.saves", { size: formatBytes(row.saves) }),
        ].filter(Boolean)
        return (
          <div key={row.slug} className="py-4">
            <div className="flex items-baseline justify-between gap-4">
              <span className="min-w-0 truncate text-lead text-fg">{row.label}</span>
              <span className="shrink-0 text-body font-medium tabular-nums text-fg">{formatBytes(row.total)}</span>
            </div>
            <p className="mt-0.5 text-secondary text-fg-3">{parts.join(" · ")}</p>
            {(row.previous > 0 || row.cache > 0) && (
              <div className="mt-2 flex flex-wrap gap-2">
                {row.previous > 0 && (
                  <Button size="sm" variant="ghost" disabled={busy || scanning} onClick={() => void clear("previous", row.repo, previousKey)}>
                    {armed === previousKey ? t("common.confirm") : t("settings.disk.clearPrevious", { size: formatBytes(row.previous) })}
                  </Button>
                )}
                {row.cache > 0 && (
                  <Button size="sm" variant="ghost" disabled={busy || scanning} onClick={() => void clear("cache", row.repo, cacheKey)}>
                    {armed === cacheKey ? t("common.confirm") : t("settings.disk.clearCache", { size: formatBytes(row.cache) })}
                  </Button>
                )}
              </div>
            )}
          </div>
        )
      })}
      {view && view.other_bytes > 0 && (
        <div className="flex items-baseline justify-between gap-4 py-4">
          <span className="text-body text-fg-2">{t("settings.disk.elsewhere")}</span>
          <span className="shrink-0 text-body tabular-nums text-fg-2">{formatBytes(view.other_bytes)}</span>
        </div>
      )}
    </Group>
  )
}
