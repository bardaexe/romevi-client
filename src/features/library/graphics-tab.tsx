import { Group, Row } from "@/components/ui/group"
import { Segmented } from "@/components/ui/segmented"
import { Select } from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { useMemo } from "react"
import { useT } from "@/i18n"
import { withSpec } from "@/lib/compat"
import {
  graphicsMode,
  MEMORY_SAVERS,
  memoryLabel,
  MODES,
  modeDetail,
  modeLabel,
  OUTPUTS,
  outputLabel,
  recommendedMode,
  withMode,
} from "@/lib/format"
import { run, useStore } from "@/lib/store"
import type { Graphics, Project } from "@/lib/types"

/** The console profiles: product names, the same in every language. */
const CONSOLES = [
  { value: "x", label: "Series X" }, // i18n-ignore: product name
  { value: "s", label: "Series S" }, // i18n-ignore: product name
] as const

export function GraphicsTab({ project: p }: { project: Project }) {
  const t = useT()
  if (p.standalone) {
    return <p className="text-body text-fg-3">{t("library.graphics.standalone")}</p>
  }
  const g = p.launch.graphics
  const set = (graphics: Graphics) => void run({ type: "set_project_graphics", repo: p.repo, graphics })
  return (
    <div className="max-w-[760px] space-y-8">
      <Group>
        <Row label={t("library.graphics.useDefaults")} hint={p.launch.graphics_override ? t("library.graphics.ownSettings") : t("library.graphics.defaultsHint")}>
          <Switch
            checked={!p.launch.graphics_override}
            onCheckedChange={(on) => void run({ type: "set_project_graphics", repo: p.repo, graphics: on ? null : g })}
            aria-label={t("library.graphics.useDefaults")}
          />
        </Row>
        <Row label={t("library.graphics.keepGame")} hint={t("library.graphics.keepGameHint")}>
          <Switch
            checked={p.launch.keep_game_settings}
            onCheckedChange={(value) => void run({ type: "set_project_keep_game_settings", repo: p.repo, value })}
            aria-label={t("library.graphics.keepGame")}
          />
        </Row>
      </Group>
      <GraphicsGroups graphics={g} onChange={set} />
    </div>
  )
}

/** The graphics controls, shared by a project and the defaults in Settings. */
export function GraphicsGroups({ graphics: g, onChange }: { graphics: Graphics; onChange(g: Graphics): void }) {
  const t = useT()
  const mode = graphicsMode(g)
  const detected = useStore((s) => s.snap?.system ?? null)
  const spec = useStore((s) => s.snap?.settings)
  const recommended = useMemo(() => recommendedMode(withSpec(detected, spec)), [detected, spec])
  const presetHint = [
    mode ? modeDetail(mode) : t("library.graphics.renderScale", { percent: Math.round(g.render_scale * 100) }),
    mode === recommended ? t("library.graphics.recommendedHere") : t("library.graphics.recommended", { preset: modeLabel(recommended) }),
  ].join(" ")
  return (
    <>
      <Group title={t("library.graphics.quality")} description={t("library.graphics.qualityHint")}>
        <Row label={t("library.graphics.preset")} hint={presetHint}>
          <Segmented
            label={t("library.graphics.presetLabel")}
            value={mode}
            options={MODES.map((m) => ({ value: m.id, label: modeLabel(m.id) }))}
            onChange={(id) => onChange(withMode(g, id))}
          />
        </Row>
        <Row label={t("library.graphics.console")} hint={t("library.graphics.consoleHint")}>
          <Select label={t("library.graphics.console")} value={g.series_s ? "s" : "x"} options={CONSOLES} onChange={(v) => onChange({ ...g, series_s: v === "s" })} />
        </Row>
        <Row label={t("library.graphics.output")} hint={g.series_s ? t("library.graphics.outputSeriesS") : t("library.graphics.outputHint")}>
          <Select
            label={t("library.graphics.output")}
            value={g.output}
            options={OUTPUTS.map((id) => ({ value: id, label: outputLabel(id) }))}
            onChange={(output) => onChange({ ...g, output })}
          />
        </Row>
        <Row label={t("library.graphics.memory")} hint={t("library.graphics.memoryHint")}>
          <Select
            label={t("library.graphics.memory")}
            value={g.memory}
            options={MEMORY_SAVERS.map((id) => ({ value: id, label: memoryLabel(id) }))}
            onChange={(memory) => onChange({ ...g, memory })}
          />
        </Row>
      </Group>
      <Group title={t("library.graphics.fixes")}>
        <Row label={t("library.graphics.fix8gb")} hint={t("library.graphics.fix8gbHint")}>
          <Switch checked={g.fix_8gb} onCheckedChange={(fix_8gb) => onChange({ ...g, fix_8gb })} aria-label={t("library.graphics.fix8gb")} />
        </Row>
        <Row label={t("library.graphics.brightShadows")} hint={t("library.graphics.brightShadowsHint")}>
          <Switch checked={g.bright_shadows} onCheckedChange={(bright_shadows) => onChange({ ...g, bright_shadows })} aria-label={t("library.graphics.brightShadows")} />
        </Row>
        <Row label={t("library.graphics.fullscreen")} hint={t("library.graphics.fullscreenHint")}>
          <Switch checked={g.fullscreen} onCheckedChange={(fullscreen) => onChange({ ...g, fullscreen })} aria-label={t("library.graphics.fullscreen")} />
        </Row>
      </Group>
    </>
  )
}
