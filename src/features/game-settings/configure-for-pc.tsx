// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useCallback, useEffect, useState } from "react"
import { toast } from "sonner"
import { applyLarpRecommendation, getLarpRecommendation } from "@/api/game-settings"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { useT } from "@/i18n"
import type { LarpRecommendation, LarpSettingsView, Project } from "@/lib/types"
import { run } from "@/state/refresh"

/**
 * "Configure for my PC" (src-tauri/src/pc_settings.rs): what the launcher would set for this
 * PC's card, memory and processor, each with its reason, behind Review; Apply makes the changes.
 * The launcher also does it by itself at a channel build's first start after the game wrote
 * the file, while every option is still at Default.
 */
export function ConfigureForPc({
  project: project,
  locked,
  valueLabel,
  labelOf,
  onApplied,
}: {
  project: Project
  locked: boolean
  valueLabel(key: string, value: string): string
  labelOf(key: string): string
  onApplied(view: LarpSettingsView): void
}) {
  const t = useT()
  const [rec, setRec] = useState<LarpRecommendation | null>(null)
  const [open, setOpen] = useState(false)
  const load = useCallback(() => {
    void run(getLarpRecommendation(project.repo)).then((found) => found && setRec(found))
  }, [project.repo])
  useEffect(load, [load])
  const consoleName = (seriesS: boolean) => (seriesS ? "Series S" : "Series X") // i18n-ignore: product names
  const nothing = !!rec && rec.changes.length === 0 && !rec.console_change
  const apply = async () => {
    const view = await run(applyLarpRecommendation(project.repo))
    if (view) {
      onApplied(view)
      toast.success(t("larp.configure.applied"))
      load()
    }
  }
  const hintText = !rec ? t("larp.configure.hint") : !rec.exists ? t("larp.configure.afterFirstStart") : nothing ? t("larp.configure.none") : t("larp.configure.hint")
  return (
    <Group>
      <Row label={t("larp.configure.title")} hint={hintText}>
        {rec?.exists && !nothing && (
          <Button size="sm" variant="ghost" onClick={() => setOpen((v) => !v)} aria-expanded={open}>
            {open ? t("larp.configure.hide") : t("larp.configure.review")}
          </Button>
        )}
        {rec?.exists && !nothing && (
          <Button size="sm" disabled={locked} onClick={() => void apply()}>
            {t("larp.configure.apply")}
          </Button>
        )}
      </Row>
      {open && rec && !nothing && (
        <>
          {rec.changes.map((change) => (
            <Row key={change.key} label={labelOf(change.key)} hint={change.why}>
              <span className="text-secondary text-fg-2 tabular-nums">{t("larp.configure.change", { now: valueLabel(change.key, change.now), value: valueLabel(change.key, change.value) })}</span>
            </Row>
          ))}
          {rec.console_change && rec.series_s !== null && (
            <Row label={t("larp.configure.console")} hint={rec.series_s_why ?? undefined}>
              <span className="text-secondary text-fg-2">{t("larp.configure.change", { now: consoleName(rec.series_s_now), value: consoleName(rec.series_s) })}</span>
            </Row>
          )}
          {rec.advice.length > 0 && (
            <Row label={t("larp.configure.advice")} hint={<ul className="list-disc space-y-1 ps-4">{rec.advice.map((a) => <li key={a}>{a}</li>)}</ul>} />
          )}
        </>
      )}
    </Group>
  )
}
