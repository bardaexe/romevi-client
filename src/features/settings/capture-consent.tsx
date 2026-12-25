// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { forgetCapture } from "@/api/settings"
import type { ServerCaptures } from "@/api/types/snapshot"
import { Button } from "@/components/ui/button"
import { Row } from "@/components/ui/group"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"
import { intlLocale, useT } from "@/i18n"

/** The words for each kind the launcher keeps an answer about. */
const KIND_LABEL = {
  screenshots: "settings.privacy.capturesScreenshots",
  microphone: "settings.privacy.capturesMicrophone",
} as const
type Kind = keyof typeof KIND_LABEL

const MS_PER_SECOND = 1000

/** `at` (Unix seconds) as the player's language writes a date and a time. */
function when(at: number): string {
  return new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(at * MS_PER_SECOND))
}

/** One kind of a server, allowed or refused, with its Forget. */
function KindLine({ entry, kind }: { entry: ServerCaptures; kind: Kind }) {
  const t = useT()
  const state = entry.allowed.includes(kind)
    ? t("settings.privacy.capturesAllowed")
    : entry.never_ask.includes(kind)
      ? t("settings.privacy.capturesNeverAsk")
      : t("settings.privacy.capturesRefused")
  return (
    <li className="flex items-center justify-between gap-3 py-1">
      <span className="min-w-0 truncate text-secondary text-fg-2">{t(KIND_LABEL[kind])}</span>
      <span className="flex shrink-0 items-center gap-2">
        <span className="text-secondary text-fg-3">{state}</span>
        <Button size="sm" variant="ghost" onClick={() => void run(forgetCapture(entry.server, kind))}>{t("settings.privacy.capturesForget")}</Button>
      </span>
    </li>
  )
}

/** One server's answers. */
function ServerBlock({ entry }: { entry: ServerCaptures }) {
  const t = useT()
  const kinds = [...entry.allowed, ...entry.refused].filter((kind): kind is Kind => kind in KIND_LABEL)
  return (
    <div className="w-full">
      <div className="flex items-center justify-between gap-3">
        <span className="min-w-0 truncate font-semibold text-fg">{entry.name}</span>
        <Button size="sm" variant="ghost" onClick={() => void run(forgetCapture(entry.server, null))}>{t("settings.privacy.capturesForgetAll")}</Button>
      </div>
      <ul>
        {kinds.map((kind) => <KindLine key={kind} entry={entry} kind={kind} />)}
      </ul>
      {entry.last_screenshot !== null && (
        <p className="text-secondary text-fg-3">{t("settings.privacy.capturesLast", { when: when(entry.last_screenshot) })}</p>
      )}
    </div>
  )
}

/** Settings › General › Privacy: the screenshots and voice recordings the player allowed or refused for each server, from the game's prompt (src-tauri/src/online/captures.rs), each with Forget. */
export function CaptureConsentRow() {
  const t = useT()
  const servers = useStore((x) => x.snap!.capture_consent ?? [])
  return (
    <Row label={t("settings.privacy.captures")} hint={t("settings.privacy.capturesHint")} stacked={servers.length > 0}>
      {servers.length === 0 ? (
        <span className="text-secondary text-fg-3">{t("settings.privacy.capturesNone")}</span>
      ) : (
        <div className="w-full space-y-3">
          {servers.map((entry) => <ServerBlock key={entry.server} entry={entry} />)}
        </div>
      )}
    </Row>
  )
}
