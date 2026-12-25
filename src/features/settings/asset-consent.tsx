// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { forgetAssets } from "@/api/settings"
import type { AssetConsent } from "@/api/types/snapshot"
import { Button } from "@/components/ui/button"
import { Row } from "@/components/ui/group"
import { run } from "@/state/refresh"
import { useSettings } from "@/state/snapshot"
import { formatBytes, useT } from "@/i18n"

/** One server's kept answer, with its Forget. */
function ServerLine({ entry }: { entry: AssetConsent }) {
  const t = useT()
  return (
    <li className="flex items-center justify-between gap-3 py-1">
      <span className="min-w-0 truncate font-semibold text-fg" title={entry.name}>{entry.name}</span>
      <span className="flex shrink-0 items-center gap-2">
        <span className="text-secondary text-fg-3">{entry.allow ? t("settings.privacy.assetsAllowed", { size: formatBytes(entry.approved_bytes) }) : t("settings.privacy.assetsRefused")}</span>
        <Button size="sm" variant="ghost" onClick={() => void run(forgetAssets(entry.server))}>{t("settings.privacy.assetsForget")}</Button>
      </span>
    </li>
  )
}

/** Settings › General › Privacy: the servers whose files the player answered for ("Allow for this server"), from the question before a join (src-tauri/src/online/asset_consent.rs), each with Forget. */
export function AssetConsentRow() {
  const t = useT()
  const servers = useSettings().server_assets.kept
  return (
    <Row label={t("settings.privacy.assets")} hint={t("settings.privacy.assetsHint")} stacked={servers.length > 0}>
      {servers.length === 0 ? (
        <span className="text-secondary text-fg-3">{t("settings.privacy.assetsNone")}</span>
      ) : (
        <ul className="w-full">
          {servers.map((entry) => <ServerLine key={entry.server} entry={entry} />)}
        </ul>
      )}
    </Row>
  )
}
