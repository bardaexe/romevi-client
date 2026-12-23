// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useState } from "react"
import { rollbackProject } from "@/api/install"
import { checkRepo } from "@/api/library"
import { openLink } from "@/api/links"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { isRtl, useLocale, useT } from "@/i18n"
import type { Project } from "@/lib/types"
import { githubVersionLinks } from "@/lib/version-links"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/** What is installed and what is newer. `readOnly`: nothing to press, as the overlay in the game shows it. */
export function ChangesTab({ project, readOnly = false }: { project: Project; readOnly?: boolean }) {
  const t = useT()
  const rtl = isRtl(useLocale())
  const mono = (hasValue: boolean) => (hasValue || !rtl ? "break-all font-mono" : "break-all")
  const busy = useStore((s) => !!s.snap?.job.running || (s.snap?.active_builds ?? 0) > 0)
  const [confirm, setConfirm] = useState(false)
  const links = project.kind === "git" && !project.listing.nuked ? githubVersionLinks(project.web_url, project.built, project.update) : null
  const value = (sha: string | null) => sha || t("library.details.versionUnknown")
  const browse = (url: string) => openLink(url)
  return (
    <section className="space-y-4">
      <h2 className="font-semibold">{t("library.tabs.changes")}</h2>
      <dl className="space-y-3 rounded-xl border border-line p-4 text-body">
        <div><dt className="text-fg-3">{t("library.changes.installed")}</dt><dd className={mono(!!project.built)}>{value(project.built)}</dd></div>
        <div><dt className="text-fg-3">{t("library.changes.available")}</dt><dd className={mono(!!project.update)}>{project.update ? value(project.update) : t("library.changes.noUpdate")}</dd></div>
        <div><dt className="text-fg-3">{t("library.changes.previous")}</dt><dd className={mono(project.previous_build !== null)}>{project.previous_build === null ? "—" : value(project.previous_build)}</dd></div>
      </dl>
      {!readOnly && <div className="flex flex-wrap gap-2">
        {project.kind === "git" && !project.listing.nuked && <Button disabled={project.checking || busy} onClick={() => void run(checkRepo(project.repo))}>{t("library.menu.checkUpdates")}</Button>}
        {links?.compare && <Button onClick={() => browse(links.compare!)}>{t("library.changes.compare")}</Button>}
        {links && <Button variant="ghost" onClick={() => browse(links.releases)}>{t("library.changes.releases")}</Button>}
        {project.kind === "git" && project.previous_build !== null && <Button variant="ghost" disabled={busy} onClick={() => setConfirm(true)}>{t("library.note.restore")}</Button>}
      </div>}
      {!readOnly && <p className="text-caption text-fg-3">{t("library.changes.hint")}</p>}
      <Dialog open={confirm} onOpenChange={setConfirm} title={t("library.changes.confirm")} description={t("library.changes.restoreHint")} footer={
        <>
          <Button variant="primary" disabled={busy} onClick={() => { setConfirm(false); void run(rollbackProject(project.repo)) }}>{t("common.confirm")}</Button>
          <Button variant="ghost" onClick={() => setConfirm(false)}>{t("common.cancel")}</Button>
        </>
      } />
    </section>
  )
}
