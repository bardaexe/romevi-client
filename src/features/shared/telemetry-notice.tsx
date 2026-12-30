// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { create } from "zustand"
import { openLink } from "@/api/links"
import { acceptTelemetryNotice } from "@/api/settings"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Row } from "@/components/ui/group"
import { Trans, useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/**
 * The notice's points, in order (the `servers.records` messages). A change of what is recorded,
 * what for, for how long or who sees it raises TELEMETRY_NOTICE_VERSION
 * (src-tauri/src/settings/saved.rs), so that every player reads it again.
 */
const POINTS = ["what", "notPart", "pcCheck", "pcRecognised", "why", "how", "kept", "who", "decline"] as const

type Shown = {
  /** A join waits for the player's answer: told whether they accepted. */
  answer: ((accepted: boolean) => void) | null
  /** Opened from Settings, only to read. */
  reading: boolean
}

export const useTelemetryNotice = create<Shown>(() => ({ answer: null, reading: false }))

/** Shows the notice before a join and waits: whether the player accepted it. */
export function askTelemetryNotice(): Promise<boolean> {
  // A join already waiting is answered no: only the newest goes on.
  useTelemetryNotice.getState().answer?.(false)
  return new Promise((resolve) => useTelemetryNotice.setState({ answer: resolve, reading: false }))
}

function close(accepted: boolean) {
  const { answer } = useTelemetryNotice.getState()
  useTelemetryNotice.setState({ answer: null, reading: false })
  answer?.(accepted)
}

/** Accepts the notice; a launcher that could not keep that says why, and the notice stays. */
export async function accept() {
  if ((await run(acceptTelemetryNotice())) !== undefined) close(true)
}

/**
 * What ROME VI records while the player is on servers. It is shown before the first join, and
 * again when it changed: they accept it, or do not play on servers.
 */
export function TelemetryNotice() {
  const { answer, reading } = useTelemetryNotice()
  return answer || reading ? <NoticeDialog asking={!!answer} /> : null
}

/** The notice's dialog: `asking` for the player's answer, else only to read. */
export function NoticeDialog({ asking }: { asking: boolean }) {
  const t = useT()
  const portal = useStore((s) => s.snap?.brand.portal ?? "")
  const developer = useStore((s) => !!s.snap?.settings.developer.on)
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && close(false)}
      title={t("servers.records.title")}
      description={t("servers.records.summary")}
      className="w-[min(600px,calc(100vw-48px))] [&_footer]:flex-wrap"
      footer={
        <>
          {asking ? (
            <>
              <Button variant="primary" onClick={() => void accept()}>{t("servers.records.accept")}</Button>
              <Button variant="ghost" onClick={() => close(false)}>{t("servers.records.notNow")}</Button>
            </>
          ) : (
            <Button variant="primary" onClick={() => close(false)}>{t("common.close")}</Button>
          )}
          {portal && <Button variant="ghost" className="me-auto" onClick={() => openLink(`${portal}/privacy`)}>{t("servers.records.privacyPage")}</Button>}
        </>
      }
    >
      <ul className="space-y-3 pb-2" data-selectable>
        {POINTS.map((id) => (
          <li key={id} className="text-body text-fg-2">
            <Trans k={`servers.records.points.${id}`} tags={{ b: (s) => <span className="font-semibold text-fg">{s}</span> }} />
          </li>
        ))}
      </ul>
      {developer && <p className="pb-2 text-secondary text-fg-3">{t("servers.records.developer")}</p>}
    </Dialog>
  )
}

/** Settings › General › Privacy: the notice to read again. */
export function TelemetryRow() {
  const t = useT()
  const developer = useStore((s) => !!s.snap?.settings.developer.on)
  return (
    <Row label={t("settings.privacy.records")} hint={t(developer ? "settings.privacy.recordsDeveloper" : "settings.privacy.recordsHint")}>
      <Button size="sm" onClick={() => useTelemetryNotice.setState({ reading: true })}>{t("settings.privacy.recordsRead")}</Button>
    </Row>
  )
}
