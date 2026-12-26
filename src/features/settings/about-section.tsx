// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { openLink } from "@/api/links"
import { ExternalLink } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { useStore } from "@/state/store"
import { useAntiCheat } from "@/features/shared/anti-cheat"
import { PcCheckRow } from "@/features/shared/pc-check"
import { useT } from "@/i18n"

/** Settings › About: support, who makes it, the licences and the legal notice. */
export function AboutSection() {
  const t = useT()
  const brand = useStore((x) => x.snap!.brand)
  const antiCheat = useAntiCheat()
  return (
    <Group>
      {brand.support && (
        <Row label={t("settings.about.support")} hint={t("settings.about.supportHint")}>
          <Button size="sm" variant="ghost" onClick={() => openLink(brand.support)}><ExternalLink /> {brand.support_label}</Button>
        </Row>
      )}
      <Row label={t("settings.about.by", { name: brand.name, team: brand.team })} hint={t("settings.about.madeBy")}>
        <Button size="sm" variant="ghost" onClick={() => openLink(brand.site)}><ExternalLink /> {brand.site_label}</Button>
      </Row>
      <Row label={t("settings.about.launcherOrigin")} hint={t("settings.about.launcherLicense")} />
      {antiCheat.state !== "none" && <Row label={t("servers.antiCheat.title")} hint={antiCheat.text} />}
      <PcCheckRow />
      <Row label={t("settings.about.licenses")} hint={t("settings.about.licensesHint")}>
        <Button size="sm" variant="ghost" onClick={() => useStore.getState().open({ kind: "licenses" })}>{t("common.read")}</Button>
      </Row>
      <Row label={t("settings.about.legal")} hint={t("settings.about.legalNote")}>
        <Button size="sm" variant="ghost" onClick={() => useStore.getState().open({ kind: "notice" })}>{t("common.read")}</Button>
      </Row>
    </Group>
  )
}
