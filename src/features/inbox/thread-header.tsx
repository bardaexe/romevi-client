// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ArrowLeft, X } from "lucide-react"
import type { ReactNode } from "react"
import { Button } from "@/components/ui/button"
import { useT } from "@/i18n"
import { useInbox } from "./inbox-store"

/**
 * The top of an open conversation or ticket, as the portal's thread header: back to the list, who
 * it is with (a picture or a tile), a quiet line under the name, and the sheet's close button.
 */
export function ThreadHeader({ picture, title, below, end, onClose }: { picture?: ReactNode; title: ReactNode; below?: ReactNode; end?: ReactNode; onClose: () => void }) {
  const t = useT()
  const show = useInbox((s) => s.show)
  return (
    <header className="flex h-[56px] shrink-0 items-center gap-2 border-b border-line ps-1.5 pe-2">
      <Button size="icon-sm" variant="ghost" aria-label={t("inbox.back")} title={t("inbox.back")} onClick={() => show(null)}>
        <ArrowLeft className="rtl:rotate-180" />
      </Button>
      {picture}
      <div className="min-w-0 flex-1">
        <div className="truncate text-body font-semibold text-fg">{title}</div>
        {below !== undefined && <div className="truncate text-caption text-fg-3">{below}</div>}
      </div>
      {end}
      <Button size="icon-sm" variant="ghost" aria-label={t("inbox.close")} title={t("inbox.close")} onClick={onClose}>
        <X />
      </Button>
    </header>
  )
}
