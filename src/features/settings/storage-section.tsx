// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { pickFolder } from "@/api/dialogs"
import { chooseCacheDir, chooseInstallDir, chooseSavesDir, resetCacheDir, resetInstallDir, resetSavesDir, setSaveProtection } from "@/api/settings"
import { openFolder } from "@/api/system"
import { FolderOpen } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { run } from "@/state/refresh"
import { useSettings } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { useT } from "@/i18n"
import { DiskSpace } from "./disk-space"
import { offerFound } from "./offer-found"

/** Settings › Storage: the install, cache and saves folders, and what takes space. */
export function StorageSection() {
  const t = useT()
  const s = useSettings()
  const busy = useStore((x) => x.snap!.job.running || x.snap!.active_builds > 0)
  return (
    <>
      <Group>
        <Row label={t("settings.storage.installFolder")} hint={<span className="font-mono break-all" data-selectable>{s.workspace}</span>}>
          <Button size="sm" disabled={busy} onClick={async () => { const d = await pickFolder(t("settings.storage.pickTitle")); if (d) void run(chooseInstallDir(d)).then(() => offerFound(d)) }}>{t("common.change")}</Button>
          {s.install_dir_custom && <Button size="sm" variant="ghost" disabled={busy} onClick={() => void run(resetInstallDir())}>{t("settings.storage.useDefault")}</Button>}
        </Row>
        <Row label={t("settings.storage.cacheFolder")} hint={<><span className="font-mono break-all" data-selectable>{s.cache_dir}</span><br />{t("settings.storage.cacheHint")}</>}>
          <Button size="sm" variant="ghost" onClick={() => void run(openFolder("cache"))} aria-label={t("common.openFolder")}><FolderOpen /></Button>
          <Button size="sm" disabled={busy} onClick={async () => { const d = await pickFolder(t("settings.storage.cachePickTitle")); if (d) void run(chooseCacheDir(d)) }}>{t("common.change")}</Button>
          {s.cache_dir_custom && <Button size="sm" variant="ghost" disabled={busy} onClick={() => void run(resetCacheDir())}>{t("settings.storage.useDefault")}</Button>}
        </Row>
        <Row label={t("settings.storage.savesFolder")} hint={<><span className="font-mono break-all" data-selectable>{s.saves_dir}</span><br />{s.saves_shared ? t("settings.storage.savesSharedHint") : t("settings.storage.savesOwnHint")}</>}>
          <Button size="sm" variant="ghost" onClick={() => void run(openFolder("saves"))} aria-label={t("common.openFolder")}><FolderOpen /></Button>
          <Button size="sm" disabled={busy} onClick={async () => { const d = await pickFolder(t("settings.storage.savesPickTitle")); if (d) void run(chooseSavesDir(d)) }}>{t("common.change")}</Button>
          {s.saves_shared && <Button size="sm" variant="ghost" disabled={busy} onClick={() => void run(resetSavesDir())}>{t("settings.storage.savesOwn")}</Button>}
        </Row>
        <Row label={t("settings.storage.saveProtection")} hint={t("settings.storage.saveProtectionHint")}>
          <Switch checked={s.save_protection} onCheckedChange={(enabled) => void run(setSaveProtection(enabled))} aria-label={t("settings.storage.saveProtection")} />
        </Row>
        <Row label={t("settings.storage.backgrounds")} hint={t("settings.storage.backgroundsHint")}>
          <Button size="sm" onClick={() => void run(openFolder("backgrounds"))}><FolderOpen /> {t("common.openFolder")}</Button>
        </Row>
      </Group>
      <DiskSpace />
    </>
  )
}
