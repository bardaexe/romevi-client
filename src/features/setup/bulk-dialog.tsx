// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { X } from "lucide-react"
import { useState } from "react"
import { startBulk } from "@/api/install"
import { trustProject } from "@/api/library"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { source, TrustPoints } from "@/features/shared/trust"
import { useT } from "@/i18n"
import type { BulkKind } from "@/lib/types"
import { isChannel } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useAlias, useProjects, useSettings } from "@/state/snapshot"
import { useStore } from "@/state/store"

/**
 * Confirms a bulk action: every project it is about, each of which can be taken off the list,
 * with Back and Confirm. Before installing projects never installed, it asks whether the player
 * trusts their authors, as a single install does (trust-dialog.tsx).
 */
export function BulkDialog({ action, repos, onClose }: { action: BulkKind; repos: string[]; onClose(): void }) {
  const t = useT()
  const alias = useAlias()
  const projects = useProjects()
  const trusted = useSettings().trusted
  const screenshot = useStore((s) => s.screenshot)
  const clearPicks = useStore((s) => s.clearPicks)
  const [chosen, setChosen] = useState(repos)
  const [agreed, setAgreed] = useState(false)
  const [busy, setBusy] = useState(false)
  const rows = projects.filter((p) => chosen.includes(p.repo))
  const untrusted = action === "install" ? rows.filter((p) => !p.custom && !isChannel(p.repo) && !trusted.includes(p.repo)) : []

  const go = async () => {
    setBusy(true)
    // run() reports a failure as undefined (and shows the error): only saved trust goes on.
    for (const project of untrusted) {
      if ((await run(trustProject(project.repo))) === undefined) {
        setBusy(false)
        return
      }
    }
    onClose()
    clearPicks()
    await run(startBulk(action, rows.map((p) => p.repo)))
  }

  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t(`dialogs.bulk.title.${action}`)}
      description={t(`dialogs.bulk.description.${action}`)}
      footer={
        <>
          <Button
            variant={action === "uninstall" ? "danger" : "primary"}
            disabled={rows.length === 0 || busy || (untrusted.length > 0 && !agreed)}
            onClick={() => void go()}
          >
            {t("common.confirm")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("dialogs.bulk.back")}
          </Button>
        </>
      }
    >
      <ul className="max-h-64 space-y-1 overflow-y-auto">
        {rows.map((project) => (
          <li key={project.repo} className="flex min-h-9 items-center gap-2 rounded-md bg-fill-1 py-1 pe-1 ps-3">
            <span className="min-w-0 flex-1">
              <span className="block truncate text-body text-fg">{alias(project).name}</span>
              {untrusted.includes(project) && !screenshot && <span className="block truncate text-caption text-fg-3">{source(project)}</span>}
            </span>
            <Button
              variant="ghost"
              size="icon"
              aria-label={t("dialogs.bulk.remove", { name: alias(project).name })}
              onClick={() => setChosen((list) => list.filter((repo) => repo !== project.repo))}
            >
              <X />
            </Button>
          </li>
        ))}
      </ul>
      {untrusted.length > 0 && (
        <>
          <p className="mt-4 text-body text-fg-2">{t("dialogs.bulk.trust.body")}</p>
          <TrustPoints />
          <label className="mt-5 flex cursor-pointer items-start gap-2.5 text-body text-fg-2">
            <input type="checkbox" checked={agreed} onChange={(e) => setAgreed(e.target.checked)} className="mt-1 size-4" />
            {t("dialogs.bulk.trust.accept")}
          </label>
        </>
      )}
    </Dialog>
  )
}
