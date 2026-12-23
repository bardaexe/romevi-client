// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { onServer } from "@/lib/play"
import { setDeveloper } from "@/api/developer"
import { askTelemetryNotice } from "@/features/shared/telemetry-notice"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/**
 * Turns Developer mode off. On a server that starts the recording Developer mode leaves out, so a
 * player who never accepted the notice on it is asked first; Developer mode stays on if they do
 * not accept. Elsewhere the next join asks.
 */
export async function leaveDeveloperMode() {
  const snap = useStore.getState().snap
  if (snap && onServer(snap.play) && !snap.settings.telemetry_notice_accepted && !(await askTelemetryNotice())) return
  await run(setDeveloper({ developer_mode: false }))
}
