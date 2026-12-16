// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { confirmMove } from "@/api/settings"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

export function MoveDialog() {
  const t = useT()
  const pending = useStore((s) => s.snap!.pending_move)
  if (!pending) return null
  const answer = (choice: "move" | "keep" | "cancel") => void run(confirmMove(choice))
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && answer("cancel")}
      title={t("dialogs.move.title")}
      description={t("dialogs.move.description")}
      footer={
        <>
          <Button variant="primary" onClick={() => answer("move")}>{t("dialogs.move.move")}</Button>
          <Button onClick={() => answer("keep")}>{t("dialogs.move.keep")}</Button>
          <Button variant="ghost" onClick={() => answer("cancel")}>{t("common.cancel")}</Button>
        </>
      }
    >
      <dl className="space-y-2 rounded-lg border border-line bg-fill-1 p-3 font-mono text-caption">
        <div className="flex gap-3"><dt className="w-10 text-fg-3">{t("dialogs.move.from")}</dt><dd className="break-all text-fg-2">{pending[0]}</dd></div>
        <div className="flex gap-3"><dt className="w-10 text-fg-3">{t("dialogs.move.to")}</dt><dd className="break-all text-fg">{pending[1]}</dd></div>
      </dl>
    </Dialog>
  )
}
