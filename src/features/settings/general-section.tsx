// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { openLink } from "@/api/links"
import { setDiscordPresence, setDiscordServer, setUpdateWarning } from "@/api/settings"
import { checkUpdate, updateNow } from "@/api/updater"
import { NeverAskShareRow } from "@/features/bench/never-ask-row"
import { TelemetryRow } from "@/features/shared/telemetry-notice"
import { updateError } from "@/features/shared/launcher-update"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { run } from "@/state/refresh"
import { useSettings, useUpdater } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { useT } from "@/i18n"
import { LanguageRow } from "./language-row"
import { AssetConsentRow } from "./asset-consent"
import { CaptureConsentRow } from "./capture-consent"
import { SiteConsentRow } from "./site-consent"

/** Settings › General: language, privacy and the launcher's updates. */
export function GeneralSection() {
  const t = useT()
  const settings = useSettings()
  const updater = useUpdater()
  const version = useStore((x) => x.snap!.version)
  const busy = useStore((x) => x.snap!.job.running || x.snap!.active_builds > 0)
  const screenshot = useStore((s) => s.screenshot)
  const setScreenshot = useStore((s) => s.setScreenshot)
  return (
    <>
      <Group>
        <LanguageRow />
      </Group>
      <Group title={t("settings.privacy.title")}>
        <Row label={t("settings.privacy.screenshot")} hint={t("settings.privacy.screenshotHint")}>
          <Switch checked={screenshot} onCheckedChange={setScreenshot} aria-label={t("settings.privacy.screenshot")} />
        </Row>
        <NeverAskShareRow />
        <TelemetryRow />
        <SiteConsentRow />
        <AssetConsentRow />
        <CaptureConsentRow />
        <DiscordRows />
      </Group>
      {screenshot && <p className="text-secondary text-fg-3">{t("settings.privacy.othersHidden")}</p>}
      {/* The version stays in sight beside the title, even while a failed check fills the row's hint. */}
      <Group title={t("settings.updates.title")} description={t("settings.updates.version", { version })}>
        <Row
          label={
            updater.state === "available"
              ? t("settings.updates.available", { tag: updater.tag ?? "" })
              : updater.state === "downloaded"
                ? t("settings.updates.ready")
                : updater.state === "checking"
                  ? t("settings.updates.checking")
                  : updater.state === "downloading"
                    ? t("settings.updates.downloading")
                    : updater.state === "failed"
                      ? t("settings.updates.failed")
                      : t("settings.updates.current")
          }
          hint={updater.restart_error ?? updateError(updater, t)}
        >
          {/* Linux updates from the release's page, which update_now opens there. */}
          {updater.state === "available" && <Button size="sm" variant="primary" disabled={busy} onClick={() => void run(updateNow())}>{updater.self_update ? t("settings.updates.install") : t("shell.update.page")}</Button>}
          {updater.state === "downloaded" && <Button size="sm" variant="primary" disabled={busy} onClick={() => void run(updateNow())}>{t("settings.updates.restart")}</Button>}
          {(updater.state === "checking" || updater.state === "downloading") && <Spinner />}
          {!["available", "downloaded", "checking", "downloading"].includes(updater.state) && <Button size="sm" onClick={() => void run(checkUpdate())}>{t("settings.updates.check")}</Button>}
          {/* While GitHub limits the check, the releases page is the way to the update. */}
          {updater.limited_until ? (
            <Button size="sm" variant="primary" onClick={() => openLink(updater.releases)}>{t("shell.update.page")}</Button>
          ) : (
            <Button size="sm" variant="ghost" onClick={() => openLink(updater.releases)}>{t("settings.updates.notes")}</Button>
          )}
        </Row>
        <Row label={t("settings.updates.warn")} hint={t("settings.updates.warnHint")}>
          <Switch
            checked={!settings.skip_update_warning}
            onCheckedChange={(v) => void run(setUpdateWarning(v))}
            aria-label={t("settings.updates.warn")}
          />
        </Row>
      </Group>
    </>
  )
}

/** What Discord shows while the player plays. */
export function DiscordRows() {
  const t = useT()
  const settings = useSettings()
  return (
    <>
      <Row label={t("settings.privacy.discord")} hint={t("settings.privacy.discordHint")}>
        <Switch
          checked={settings.discord_presence ?? true}
          onCheckedChange={(value) => void run(setDiscordPresence(value))}
          aria-label={t("settings.privacy.discord")}
        />
      </Row>
      <Row label={t("settings.privacy.discordServer")} hint={t("settings.privacy.discordServerHint")}>
        <Switch
          checked={(settings.discord_presence ?? true) && (settings.discord_server ?? true)}
          disabled={!(settings.discord_presence ?? true)}
          onCheckedChange={(value) => void run(setDiscordServer(value))}
          aria-label={t("settings.privacy.discordServer")}
        />
      </Row>
    </>
  )
}
