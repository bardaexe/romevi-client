// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { ShieldAlert } from "lucide-react"
import { installProject } from "@/api/install"
import { useT } from "@/i18n"
import type { Project } from "@/lib/types"
import { isChannel } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/**
 * Starts an install, asking first whether the player trusts the project when it is a git
 * project they have not installed or trusted before. Imported projects went through the
 * import warning already, and ROME VI's own channels are never asked about. (Safety feedback from GTA SIX Whispers.)
 */
export function requestInstall(project: Project) {
  const snap = useStore.getState().snap
  const trusted = snap?.settings.trusted.includes(project.repo) ?? false
  if (project.installed || project.custom || project.kind !== "git" || isChannel(project.repo) || trusted) void run(installProject(project.repo))
  else useStore.getState().open({ kind: "trust", repo: project.repo })
}

/** Where the code comes from, as people see it in a link: "github.com/owner/name". */
export function source(project: Project): string {
  return project.web_url ? project.web_url.replace(/^https?:\/\//, "").replace(/\/+$/, "") : project.repo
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
