// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { openLink } from "@/api/links"
import { setDiscordPresence, setGameplayTelemetry, setUpdateWarning } from "@/api/settings"
import { checkUpdate, updateNow } from "@/api/updater"
import { NeverAskShareRow } from "@/features/bench/never-ask-row"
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

/** Settings › General: language, privacy and the launcher's updates. */
export function GeneralSection() {
  const t = useT()
  const s = useSettings()
  const u = useUpdater()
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
        <Row label={t("settings.privacy.telemetry")} hint={t("settings.privacy.telemetryHint")}>
          <Switch
            checked={s.gameplay_telemetry ?? true}
            onCheckedChange={(value) => void run(setGameplayTelemetry(value))}
            aria-label={t("settings.privacy.telemetry")}
          />
        </Row>
        <Row label={t("settings.privacy.discord")} hint={t("settings.privacy.discordHint")}>
          <Switch
            checked={s.discord_presence ?? true}
            onCheckedChange={(value) => void run(setDiscordPresence(value))}
            aria-label={t("settings.privacy.discord")}
          />
        </Row>
      </Group>
      {screenshot && <p className="text-secondary text-fg-3">{t("settings.privacy.othersHidden")}</p>}
      {/* The version stays in sight beside the title, even while a failed check fills the row's hint. */}
      <Group title={t("settings.updates.title")} description={t("settings.updates.version", { version: version })}>
        <Row
          label={
            u.state === "available"
              ? t("settings.updates.available", { tag: u.tag ?? "" })
              : u.state === "downloaded"
                ? t("settings.updates.ready")
                : u.state === "checking"
                  ? t("settings.updates.checking")
                  : u.state === "downloading"
                    ? t("settings.updates.downloading")
                    : u.state === "failed"
                      ? t("settings.updates.failed")
                      : t("settings.updates.current")
          }
          hint={u.restart_error ?? updateError(u, t)}
        >
          {/* Linux updates from the release's page, which update_now opens there. */}
          {u.state === "available" && <Button size="sm" variant="primary" disabled={busy} onClick={() => void run(updateNow())}>{u.self_update ? t("settings.updates.install") : t("shell.update.page")}</Button>}
          {u.state === "downloaded" && <Button size="sm" variant="primary" disabled={busy} onClick={() => void run(updateNow())}>{t("settings.updates.restart")}</Button>}
          {(u.state === "checking" || u.state === "downloading") && <Spinner />}
          {!["available", "downloaded", "checking", "downloading"].includes(u.state) && <Button size="sm" onClick={() => void run(checkUpdate())}>{t("settings.updates.check")}</Button>}
          {/* While GitHub limits the check, the releases page is the way to the update. */}
          {u.limited_until ? (
            <Button size="sm" variant="primary" onClick={() => openLink(u.releases)}>{t("shell.update.page")}</Button>
          ) : (
            <Button size="sm" variant="ghost" onClick={() => openLink(u.releases)}>{t("settings.updates.notes")}</Button>
          )}
        </Row>
        <Row label={t("settings.updates.warn")} hint={t("settings.updates.warnHint")}>
          <Switch
            checked={!s.skip_update_warning}
            onCheckedChange={(v) => void run(setUpdateWarning(v))}
            aria-label={t("settings.updates.warn")}
          />
        </Row>
      </Group>
    </>
  )
}
