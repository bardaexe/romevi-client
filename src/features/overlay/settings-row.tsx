// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { setSettings } from "@/api/settings"
import { Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/** Settings › Shaders and launch: the in-game bar over the game (src-tauri/src/ingame_bar.rs). Off by default; Windows only. */
export function IngameBarRow() {
  const t = useT()
  const on = useStore((s) => s.snap?.settings.ingame_bar ?? false)
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  if (!windows) return null
  return (
    <Row label={t("overlay.settings.label")} hint={t("overlay.settings.hint")}>
      <Switch checked={on} onCheckedChange={(v) => void run(setSettings({ ingame_bar: v }))} aria-label={t("overlay.settings.label")} />
    </Row>
  )
}
