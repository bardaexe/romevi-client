// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { prepareShaders, setProjectShaders } from "@/api/play"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import type { Project } from "@/lib/types"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/**
 * A ROME VI build's Shaders sub-section: its package prepares the game's shaders ahead
 * (bin\prepare-shaders.ps1, through the launcher's job), now or before each Play, with or
 * without their pipelines. Shown only for a package that says it can (features.json).
 */
export function ShadersSettings({ project, playing }: { project: Project; playing: boolean }) {
  const t = useT()
  const busy = useStore((s) => !!s.snap?.job.running)
  const { prepare_shaders: beforePlay, prepare_pipelines: pipelines } = project.launch
  const save = (next: { before_play: boolean; pipelines: boolean }) => void run(setProjectShaders(project.repo, next.before_play, next.pipelines))
  const why = playing ? t("larp.shaders.running") : busy ? t("larp.shaders.busy") : null
  return (
    <>
      <p className="text-body text-fg-2">{t("larp.shaders.intro")}</p>
      <Group>
        <Row label={t("larp.shaders.now.label")} hint={why ?? t("larp.shaders.now.hint")}>
          <Button variant="secondary" size="sm" disabled={!!why} onClick={() => void run(prepareShaders(project.repo))}>
            {t("larp.shaders.prepare")}
          </Button>
        </Row>
        <Row label={t("larp.shaders.beforePlay.label")} hint={t("larp.shaders.beforePlay.hint")}>
          <Switch checked={beforePlay} onCheckedChange={(value) => save({ before_play: value, pipelines })} aria-label={t("larp.shaders.beforePlay.label")} />
        </Row>
        <Row label={t("larp.shaders.pipelines.label")} hint={t("larp.shaders.pipelines.hint")}>
          <Switch checked={pipelines} onCheckedChange={(value) => save({ before_play: beforePlay, pipelines: value })} aria-label={t("larp.shaders.pipelines.label")} />
        </Row>
      </Group>
    </>
  )
}
