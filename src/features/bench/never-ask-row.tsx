// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { setShareSessions } from "@/api/bench"
import { Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/**
 * Settings › Privacy: whether each session of a ROME VI build goes to the portal's benchmark
 * when it ends (src-tauri/src/play/record.rs `keep_and_share`). On by default, unless the player
 * had asked never to be asked about sharing. It took the place of that row, and its name.
 */
export function NeverAskShareRow() {
  const t = useT()
  const on = useStore((s) => s.snap?.settings.share_sessions ?? true)
  return (
    <Row label={t("bench.settings.share")} hint={t("bench.settings.shareHint")}>
      <Switch checked={on} onCheckedChange={(value) => void run(setShareSessions(value))} aria-label={t("bench.settings.share")} />
    </Row>
  )
}
