// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { forgetSite } from "@/api/settings"
import type { ServerSites } from "@/api/types/snapshot"
import { Button } from "@/components/ui/button"
import { Row } from "@/components/ui/group"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"
import { useT } from "@/i18n"

/** One site of a server, allowed or refused, with its Forget. */
function SiteLine({ server, site, allowed }: { server: string; site: string; allowed: boolean }) {
  const t = useT()
  return (
    <li className="flex items-center justify-between gap-3 py-1">
      <span className="min-w-0 truncate font-mono text-secondary text-fg-2" title={site}>{site}</span>
      <span className="flex shrink-0 items-center gap-2">
        <span className="text-secondary text-fg-3">{allowed ? t("settings.privacy.sitesAllowed") : t("settings.privacy.sitesRefused")}</span>
        <Button size="sm" variant="ghost" onClick={() => void run(forgetSite(server, site))}>{t("settings.privacy.sitesForget")}</Button>
      </span>
    </li>
  )
}

/** One server's answers. */
function ServerBlock({ entry }: { entry: ServerSites }) {
  const t = useT()
  return (
    <div className="w-full">
      <div className="flex items-center justify-between gap-3">
        <span className="min-w-0 truncate font-semibold text-fg">{entry.name}</span>
        <Button size="sm" variant="ghost" onClick={() => void run(forgetSite(entry.server, null))}>{t("settings.privacy.sitesForgetAll")}</Button>
      </div>
      <ul>
        {entry.allowed.map((site) => <SiteLine key={`a:${site}`} server={entry.server} site={site} allowed />)}
        {entry.refused.map((site) => <SiteLine key={`r:${site}`} server={entry.server} site={site} allowed={false} />)}
      </ul>
    </div>
  )
}

/** Settings › General › Privacy: the sites on the web the player allowed or refused for each server's pages, from the game's prompt (src-tauri/src/online/sites.rs), each with Forget. */
export function SiteConsentRow() {
  const t = useT()
  const servers = useStore((x) => x.snap!.site_consent ?? [])
  return (
    <Row label={t("settings.privacy.sites")} hint={t("settings.privacy.sitesHint")} stacked={servers.length > 0}>
      {servers.length === 0 ? (
        <span className="text-secondary text-fg-3">{t("settings.privacy.sitesNone")}</span>
      ) : (
        <div className="w-full space-y-3">
          {servers.map((entry) => <ServerBlock key={entry.server} entry={entry} />)}
        </div>
      )}
    </Row>
  )
}
