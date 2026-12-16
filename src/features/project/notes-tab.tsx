// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { setProjectNotes } from "@/api/library"
import { Textarea } from "@/components/ui/input"
import { useT } from "@/i18n"
import { useDraft } from "@/lib/hooks"
import type { Project } from "@/lib/types"
import { run } from "@/state/refresh"

export function NotesTab({ project }: { project: Project }) {
  const t = useT()
  const [notes, setNotes] = useDraft(project.launch.notes, (v) => void run(setProjectNotes(project.repo, v)))
  return (
    <div>
      <p className="mb-3 text-secondary text-fg-3">{t("library.notes.hint")}</p>
      <Textarea value={notes} onChange={(e) => setNotes(e.target.value)} rows={12} placeholder={t("library.notes.placeholder")} aria-label={t("library.tabs.notes")} className="min-h-64 text-body" dir="auto" />
    </div>
  )
}
