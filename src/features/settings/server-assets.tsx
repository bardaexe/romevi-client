// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, useState } from "react"
import { setSettings } from "@/api/settings"
import type { ServerAssetsChoice } from "@/api/types/snapshot"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Input } from "@/components/ui/input"
import { Segmented } from "@/components/ui/segmented"
import { run } from "@/state/refresh"
import { useSettings } from "@/state/snapshot"
import { useT } from "@/i18n"

/** A whole number from 1 up, or null. */
function wholeNumber(text: string): number | null {
  const value = Number(text.trim())
  return Number.isInteger(value) && value >= 1 ? value : null
}

/** Settings › Storage: whether a server's streamed assets are downloaded before Play (ask, always or never), and the most their cache keeps. */
export function ServerAssetsGroup() {
  const t = useT()
  const settings = useSettings()
  const assets = settings.server_assets
  const [cache, setCache] = useState(String(assets.cache_gb))
  useEffect(() => setCache(String(assets.cache_gb)), [assets.cache_gb])
  const cacheValue = wholeNumber(cache)
  const choices: { value: ServerAssetsChoice; label: string }[] = [
    { value: "ask", label: t("settings.serverAssets.ask") },
    { value: "always", label: t("settings.serverAssets.always") },
    { value: "never", label: t("settings.serverAssets.never") },
  ]
  return (
    <Group title={t("settings.serverAssets.title")} description={t("settings.serverAssets.description")}>
      <Row label={t("settings.serverAssets.choice")} hint={t("settings.serverAssets.choiceHint")}>
        <Segmented size="sm" label={t("settings.serverAssets.choice")} value={assets.choice} options={choices} onChange={(choice) => void run(setSettings({ server_assets: choice }))} />
      </Row>
      <Row label={t("settings.serverAssets.cache")} hint={t("settings.serverAssets.cacheHint")}>
        <Input dir="ltr" inputMode="numeric" value={cache} onChange={(e) => setCache(e.target.value)} className="w-24 font-mono text-secondary" aria-label={t("settings.serverAssets.cache")} />
        <Button size="sm" disabled={cacheValue === null || cacheValue === assets.cache_gb} onClick={() => cacheValue !== null && void run(setSettings({ asset_cache_gb: cacheValue }))}>{t("settings.network.save")}</Button>
      </Row>
    </Group>
  )
}
