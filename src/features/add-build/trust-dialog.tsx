// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { ExternalLink } from "lucide-react"
import { useEffect, useState } from "react"
import { installProject } from "@/api/install"
import { trustProject } from "@/api/library"
import { openLink } from "@/api/links"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { source, TrustPoints } from "@/features/shared/trust"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useAlias, useProject } from "@/state/snapshot"
import { useStore } from "@/state/store"

/** "Do you trust this project?": once per project, before its first install. */
export function TrustDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const running = useStore((s) => s.snap!.job.running)
  const alias = useAlias()
  const screenshot = useStore((s) => s.screenshot)
  const [agreed, setAgreed] = useState(false)
  const [busy, setBusy] = useState(false)
  const project = useProject(repo)
  useEffect(() => setAgreed(false), [repo])
  if (!project) return null

  const install = async () => {
    setBusy(true)
    // run() reports a failure as undefined (and shows the error), so only a saved trust goes on.
    const saved = await run(trustProject(project.repo))
    setBusy(false)
    if (saved === undefined) return
    onClose()
    void run(installProject(project.repo))
  }

  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={alias(project).name}
      title={t("dialogs.trust.title")}
      footer={
        <>
          <Button variant="primary" disabled={!agreed || busy || running} onClick={() => void install()}>
            {t("common.install")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <p className="text-body text-fg-2">{t("dialogs.trust.body", { source: source(project) })}</p>
      {project.web_url && !screenshot && (
        <Button
          variant="secondary"
          size="sm"
          className="mt-3"
          onClick={() => openLink(project.web_url!)}
        >
          <ExternalLink /> {t("dialogs.trust.openSource")}
        </Button>
      )}
      <TrustPoints />
      <label className="mt-5 flex cursor-pointer items-start gap-2.5 text-body text-fg-2">
        <input type="checkbox" checked={agreed} onChange={(e) => setAgreed(e.target.checked)} className="mt-1 size-4" />
        {t("dialogs.trust.accept")}
      </label>
    </Dialog>
  )
}
