// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { setSettings } from "@/api/settings"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Input } from "@/components/ui/input"
import { run } from "@/state/refresh"
import { useSettings } from "@/state/snapshot"
import { useT } from "@/i18n"
import { validProxy } from "@/lib/proxy"

/** Settings › Network: the proxy. */
export function NetworkSection({ proxy, setProxy }: { proxy: string; setProxy(value: string): void }) {
  const t = useT()
  const settings = useSettings()
  const proxyValid = !proxy.trim() || validProxy(proxy)
  return (
    <Group>
      <Row stacked label={t("settings.network.proxy")} hint={t("settings.network.hint")}>
        <div className="flex w-full gap-2">
          <Input dir="ltr" value={proxy} onChange={(e) => setProxy(e.target.value)} className="font-mono text-secondary" aria-label={t("settings.network.proxy")} />
          <Button size="sm" disabled={!proxyValid || proxy.trim() === settings.proxy_url} onClick={() => void run(setSettings({ proxy_url: proxy.trim() }))}>{t("settings.network.save")}</Button>
        </div>
        {!proxyValid && <p className="text-caption text-bad">{t("settings.network.invalid")}</p>}
      </Row>
    </Group>
  )
}
