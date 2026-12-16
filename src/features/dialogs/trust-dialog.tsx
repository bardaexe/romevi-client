// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { ExternalLink, ShieldAlert } from "lucide-react"
import { useEffect, useState } from "react"
import { installProject } from "@/api/install"
import { trustProject } from "@/api/library"
import { openLink } from "@/api/links"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import type { Project } from "@/lib/types"
import { isChannel } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useAlias, useProject } from "@/state/snapshot"
import { useStore } from "@/state/store"

/**
 * Starts an install, asking first whether the player trusts the project when it is a git
 * project they have not installed or trusted before. Imported projects went through the
 * import warning already, and ROME VI's own channels are never asked about. (Safety feedback from GTA SIX Whispers.)
 */
export function requestInstall(p: Project) {
  const snap = useStore.getState().snap
  const trusted = snap?.settings.trusted.includes(p.repo) ?? false
  if (p.installed || p.custom || p.kind !== "git" || isChannel(p.repo) || trusted) void run(installProject(p.repo))
  else useStore.getState().open({ kind: "trust", repo: p.repo })
}

/** Where the code comes from, as people see it in a link: "github.com/owner/name". */
export function source(p: Project): string {
  return p.web_url ? p.web_url.replace(/^https?:\/\//, "").replace(/\/+$/, "") : p.repo
}

const POINTS = ["check", "changes", "fixes", "unsure"] as const

/** What to keep in mind before installing a project: also in the bulk install's confirmation. */
export function TrustPoints() {
  const t = useT()
  return (
    <div className="mt-4 rounded-lg border border-warn/20 bg-warn/8 px-3.5 py-3">
      <p className="flex items-center gap-2 text-secondary font-medium text-fg">
        <ShieldAlert className="size-4 shrink-0 text-warn" /> {t("dialogs.trust.before")}
      </p>
      <ul className="mt-2 list-disc space-y-1 ps-5 text-secondary text-fg-2">
        {POINTS.map((point) => (
          <li key={point}>{t(`dialogs.trust.points.${point}`)}</li>
        ))}
      </ul>
    </div>
  )
}

/** "Do you trust this project?": once per project, before its first install. */
export function TrustDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const running = useStore((s) => s.snap!.job.running)
  const alias = useAlias()
  const screenshot = useStore((s) => s.screenshot)
  const [agreed, setAgreed] = useState(false)
  const [busy, setBusy] = useState(false)
  const p = useProject(repo)
  useEffect(() => setAgreed(false), [repo])
  if (!p) return null

  const install = async () => {
    setBusy(true)
    // run() reports a failure as undefined (and shows the error), so only a saved trust goes on.
    const saved = await run(trustProject(p.repo))
    setBusy(false)
    if (saved === undefined) return
    onClose()
    void run(installProject(p.repo))
  }

  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={alias(p).name}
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
      <p className="text-body text-fg-2">{t("dialogs.trust.body", { source: source(p) })}</p>
      {p.web_url && !screenshot && (
        <Button
          variant="secondary"
          size="sm"
          className="mt-3"
          onClick={() => openLink(p.web_url!)}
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
