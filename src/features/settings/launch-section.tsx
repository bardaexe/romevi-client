// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { setSettings } from "@/api/settings"
import { QuitHotkeyRow } from "@/features/overlay/quit-hotkey-row"
import { IngameBarRow } from "@/features/overlay/settings-row"
import { Group, Row } from "@/components/ui/group"
import { Input, Textarea } from "@/components/ui/input"
import { Switch } from "@/components/ui/switch"
import { OverlayKeyRows } from "./overlay-key"
import { run } from "@/state/refresh"
import { useSettings } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { useT } from "@/i18n"

/** Settings › Launch: what happens around a start, and the extra arguments and switches. */
export function LaunchSection({ args, setArgs, env, setEnv }: { args: string; setArgs(value: string): void; env: string; setEnv(value: string): void }) {
  const t = useT()
  const settings = useSettings()
  const platform = useStore((x) => x.snap!.brand.platform)
  return (
    <Group>
      <Row label={t("settings.shaders.playOnOpen")} hint={t("settings.shaders.playOnOpenHint")}>
        <Switch checked={settings.play_on_open} onCheckedChange={(v) => void run(setSettings({ play_on_open: v }))} aria-label={t("settings.shaders.playOnOpen")} />
      </Row>
      <IngameBarRow />
      <QuitHotkeyRow />
      <OverlayKeyRows />
      {platform === "windows" && (
        <Row label={t("settings.shaders.strictHandles")} hint={t("settings.shaders.strictHandlesHint")}>
          <Switch checked={settings.pages_strict_handles} onCheckedChange={(v) => void run(setSettings({ pages_strict_handles: v }))} aria-label={t("settings.shaders.strictHandles")} />
        </Row>
      )}
      {/* The launcher's own warm-up acts on VIctory builds a developer runs; a ROME VI build prepares its shaders in its Game settings. */}
      {settings.developer.on && (
        <>
          <Row label={t("settings.shaders.warm")} hint={t("settings.shaders.warmHint")}>
            <Switch checked={settings.warm_before_play} onCheckedChange={(v) => void run(setSettings({ warm_before_play: v }))} aria-label={t("settings.shaders.warm")} />
          </Row>
          <Row label={t("settings.shaders.pipelines")} hint={t("settings.shaders.pipelinesHint")}>
            <Switch checked={settings.warm_pipelines} onCheckedChange={(v) => void run(setSettings({ warm_pipelines: v }))} aria-label={t("settings.shaders.pipelines")} />
          </Row>
        </>
      )}
      <Row stacked label={t("settings.shaders.args")} hint={t("settings.shaders.argsHint")}>
        <Input
          dir="ltr"
          value={args}
          onChange={(e) => setArgs(e.target.value)}
          // i18n-ignore: an example command line
          placeholder="--strict -- -title-argument"
          className="font-mono text-secondary"
          aria-label={t("settings.shaders.args")}
        />
      </Row>
      <Row stacked label={t("settings.shaders.switches")} hint={t("settings.shaders.switchesHint")}>
        <Textarea
          dir="ltr"
          value={env}
          onChange={(e) => setEnv(e.target.value)}
          // i18n-ignore: an environment variable, as it is written
          placeholder="VICTORY_NAME=value"
          rows={3}
          className="font-mono text-secondary"
          aria-label={t("settings.shaders.switches")}
        />
      </Row>
    </Group>
  )
}
