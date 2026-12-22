// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { Languages } from "lucide-react"
import { inTauri } from "@/api/backend"
import { acceptNotice } from "@/api/settings"
import { appWindow } from "@/api/window"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { LanguageSelect } from "@/features/shared/language-select"
import { Trans, useLocale, useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/**
 * The notice's numbered points, in order: the notice in legal.ts, in the player's language from the `legal.notice` messages. The English one governs.
 */
const POINTS = ["game", "buildsLicense", "devCode", "asIs", "affiliation", "licenses", "takedowns", "yourDataRecorded"] as const

function Point({ pointNumber, id }: { pointNumber: number; id: (typeof POINTS)[number] }) {
  // "<b>You must provide the game.</b> Rest…": the lead sentence carries the point.
  return (
    <li className="flex gap-3">
      <span className="w-4 shrink-0 text-body font-semibold text-fg-3 tabular-nums">{pointNumber}</span>
      <p className="text-body text-fg-2">
        <Trans k={`legal.notice.points.${id}`} tags={{ b: (s) => <span className="font-semibold text-fg">{s}</span> }} />
      </p>
    </li>
  )
}

/** The window's language, as in Settings, so the notice can be read in it before agreeing. */
function LanguagePicker() {
  return (
    <div className="me-auto flex min-w-0 max-w-full items-center gap-2">
      <Languages aria-hidden className="size-4 shrink-0 text-fg-3" />
      <LanguageSelect className="min-w-0 max-w-full" />
    </div>
  )
}

/**
 * The legal notice. On the first start it must be agreed to before the
 * library opens (no way around it but Quit); from Settings it is only read.
 */
export function NoticeDialog() {
  const t = useT()
  const locale = useLocale()
  const accepted = useStore((s) => s.snap?.notice_accepted ?? true)
  const dialog = useStore((s) => s.dialog)
  const open = useStore((s) => s.open)
  const reading = dialog?.kind === "notice"
  if (accepted && !reading) return null
  return (
    <Dialog
      open
      dismissable={accepted}
      onOpenChange={(o) => !o && accepted && open(null)}
      title={t("legal.notice.title")}
      description={t("legal.notice.summary")}
      className="w-[min(600px,calc(100vw-48px))] [&_footer]:flex-wrap"
      footer={
        accepted ? (
          <>
            <Button variant="primary" onClick={() => open(null)}>{t("common.close")}</Button>
            <LanguagePicker />
          </>
        ) : (
          <>
            <Button variant="primary" className="h-auto min-h-9 max-w-full whitespace-normal py-2" onClick={() => void run(acceptNotice())}>{t("legal.notice.agree")}</Button>
            <Button
              variant="ghost"
              onClick={async () => {
                if (!inTauri) return
                await (await appWindow()).close()
              }}
            >
              {t("legal.notice.quit")}
            </Button>
            <LanguagePicker />
          </>
        )
      }
    >
      <ol className="space-y-4" data-selectable>
        {POINTS.map((id, i) => (
          <Point key={id} pointNumber={i + 1} id={id} />
        ))}
      </ol>
      <p className="mt-5 text-secondary text-fg-3">{t("legal.notice.closing")}</p>
      {locale !== "en" && <p className="mt-2 text-secondary text-fg-3">{t("legal.notice.translationNote")}</p>}
    </Dialog>
  )
}
