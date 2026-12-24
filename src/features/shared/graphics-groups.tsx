// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { setShaderHeap } from "@/api/fix"
import { Button } from "@/components/ui/button"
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
import type { DlssModel } from "@/lib/types"
import type { Graphics, RuntimeControls } from "@/lib/types"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/** Video memory, in GB, from which a card gets the big shader heap. */
const BIG_HEAP_VRAM_GB = 11
/** A whole, in %. */
const PERCENT = 100
/** The shader heaps larp's guide gives, in MB. */
const BIG_HEAP_MB = 2048
const SMALL_HEAP_MB = 1024

/** The console profiles: product names, the same in every language. */
const CONSOLES = [
  { value: "x", label: "Series X" }, // i18n-ignore: product name
  { value: "s", label: "Series S" }, // i18n-ignore: product name
] as const

/** DLSS's model presets offered (src-tauri/src/runtime/profile.rs, DlssModel). */
const DLSS_MODELS: readonly DlssModel[] = ["J", "K", "L", "M"]

/** Frame rates offered besides Default (src-tauri/src/runtime/profile.rs, FRAME_RATES). */
const FRAME_RATES = [30, 40, 60] as const
/** The frame rate a launch profile sets for Default. */
const DEFAULT_FRAME_RATE = 60

/** The controls choices (src-tauri/src/runtime/profile.rs, Controls). */
const CONTROLS: RuntimeControls[] = ["auto", "keyboard", "xbox", "playstation"]

/** The NVIDIA shader heap larp's setup guide gives a card (runtime/profile.rs, shader_heap_mb). */
function shaderHeapMb(vram: number | null): number {
  return vram !== null && vram >= BIG_HEAP_VRAM_GB ? BIG_HEAP_MB : SMALL_HEAP_MB
}

/**
 * A launch profile's options (larp's start), shared by a project and the defaults in Settings.
 * `repo`: an installed project, which also offers the NVIDIA shader heap on Windows.
 */
export function RuntimeGroup({ graphics, onChange, console = false, repo }: { graphics: Graphics; onChange(graphics: Graphics): void; console?: boolean; repo?: string }) {
  const t = useT()
  const runtime = graphics.runtime
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const nvidia = useStore((s) => s.snap?.system?.gpus.find((gpu) => gpu.vendor === "NVIDIA") ?? null)
  const specVram = useStore((s) => s.snap?.settings.spec_vram_gb ?? null)
  const busy = useStore((s) => !!s.snap && (s.snap.job.running || s.snap.active_builds > 0))
  const heapMb = shaderHeapMb(specVram ?? nvidia?.vram_gb ?? null)
  const controlsLabel: Record<RuntimeControls, string> = {
    auto: t("library.graphics.controlsAuto"),
    keyboard: t("library.graphics.controlsKeyboard"),
    xbox: t("library.graphics.controlsXbox"),
    playstation: t("library.graphics.controlsPlayStation"),
  }
  const rates = [
    { value: "default", label: t("library.graphics.frameRateDefault", { fps: DEFAULT_FRAME_RATE }) },
    ...FRAME_RATES.map((fps) => ({ value: String(fps), label: String(fps) })),
  ]
  return (
    <Group title={t("library.graphics.runtime")} description={t("library.graphics.runtimeHint")}>
      {console && (
        <Row label={t("library.graphics.console")} hint={t("library.graphics.consoleHint")}>
          <Select label={t("library.graphics.console")} value={graphics.series_s ? "s" : "x"} options={CONSOLES} onChange={(v) => onChange({ ...graphics, series_s: v === "s" })} />
        </Row>
      )}
      <Row label={t("library.graphics.frameRate")} hint={t("library.graphics.frameRateHint")}>
        <Select
          label={t("library.graphics.frameRate")}
          value={runtime.frame_rate === null ? "default" : String(runtime.frame_rate)}
          options={rates}
          onChange={(v) => onChange({ ...graphics, runtime: { ...runtime, frame_rate: v === "default" ? null : Number(v) } })}
        />
      </Row>
      <Row label={t("runtime.dlssModel")} hint={t("runtime.dlssModelHint")}>
        <Select
          label={t("runtime.dlssModel")}
          value={runtime.dlss_model ?? "default"}
          options={[{ value: "default", label: t("runtime.dlssModelDefault") }, ...DLSS_MODELS.map((m) => ({ value: m, label: m }))]}
          onChange={(v) => onChange({ ...graphics, runtime: { ...runtime, dlss_model: v === "default" ? null : (v as DlssModel) } })}
        />
      </Row>
      <Row label={t("runtime.fsrExposure")} hint={t("runtime.fsrExposureHint")}>
        <Switch checked={runtime.fsr_auto_exposure} onCheckedChange={(fsr_auto_exposure) => onChange({ ...graphics, runtime: { ...runtime, fsr_auto_exposure } })} aria-label={t("runtime.fsrExposure")} />
      </Row>
      <Row label={t("runtime.smoothShaders")} hint={t("runtime.smoothShadersHint")}>
        <Switch checked={runtime.smooth_shaders} onCheckedChange={(smooth_shaders) => onChange({ ...graphics, runtime: { ...runtime, smooth_shaders } })} aria-label={t("runtime.smoothShaders")} />
      </Row>
      <Row label={t("library.graphics.streamBudget")} hint={t("library.graphics.streamBudgetHint")}>
        <Switch checked={runtime.stream_budget} onCheckedChange={(stream_budget) => onChange({ ...graphics, runtime: { ...runtime, stream_budget } })} aria-label={t("library.graphics.streamBudget")} />
      </Row>
      <Row label={t("library.graphics.skipIntro")} hint={t("library.graphics.skipIntroHint")}>
        <Switch checked={runtime.skip_intro} onCheckedChange={(skip_intro) => onChange({ ...graphics, runtime: { ...runtime, skip_intro } })} aria-label={t("library.graphics.skipIntro")} />
      </Row>
      <Row label={t("library.graphics.controls")} hint={t("library.graphics.controlsHint")}>
        <Select
          label={t("library.graphics.controls")}
          value={runtime.controls ?? "auto"}
          options={CONTROLS.map((value) => ({ value, label: controlsLabel[value] }))}
          onChange={(v) => onChange({ ...graphics, runtime: { ...runtime, controls: v as RuntimeControls } })}
        />
      </Row>
      {repo && windows && nvidia && (
        <Row label={t("library.graphics.shaderHeap")} hint={t("library.graphics.shaderHeapHint", { mb: heapMb })}>
          <Button size="sm" variant="secondary" disabled={busy} onClick={() => void run(setShaderHeap(repo))}>
            {t("library.graphics.shaderHeapSet")}
          </Button>
        </Row>
      )}
    </Group>
  )
}

/** The graphics controls, shared by a project and the defaults in Settings. */
export function GraphicsGroups({ graphics, onChange }: { graphics: Graphics; onChange(graphics: Graphics): void }) {
  const t = useT()
  const mode = graphicsMode(graphics)
  const detected = useStore((s) => s.snap?.system ?? null)
  const spec = useStore((s) => s.snap?.settings)
  const recommended = useMemo(() => recommendedMode(withSpec(detected, spec)), [detected, spec])
  const presetHint = [
    mode ? modeDetail(mode) : t("library.graphics.renderScale", { percent: Math.round(graphics.render_scale * PERCENT) }),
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
            onChange={(id) => onChange(withMode(graphics, id))}
          />
        </Row>
        <Row label={t("library.graphics.console")} hint={t("library.graphics.consoleHint")}>
          <Select label={t("library.graphics.console")} value={graphics.series_s ? "s" : "x"} options={CONSOLES} onChange={(v) => onChange({ ...graphics, series_s: v === "s" })} />
        </Row>
        <Row label={t("library.graphics.output")} hint={graphics.series_s ? t("library.graphics.outputSeriesS") : t("library.graphics.outputHint")}>
          <Select
            label={t("library.graphics.output")}
            value={graphics.output}
            options={OUTPUTS.map((id) => ({ value: id, label: outputLabel(id) }))}
            onChange={(output) => onChange({ ...graphics, output })}
          />
        </Row>
        <Row label={t("library.graphics.memory")} hint={t("library.graphics.memoryHint")}>
          <Select
            label={t("library.graphics.memory")}
            value={graphics.memory}
            options={MEMORY_SAVERS.map((id) => ({ value: id, label: memoryLabel(id) }))}
            onChange={(memory) => onChange({ ...graphics, memory })}
          />
        </Row>
      </Group>
      <Group title={t("library.graphics.fixes")}>
        <Row label={t("library.graphics.fix8gb")} hint={t("library.graphics.fix8gbHint")}>
          <Switch checked={graphics.fix_8gb} onCheckedChange={(fix_8gb) => onChange({ ...graphics, fix_8gb })} aria-label={t("library.graphics.fix8gb")} />
        </Row>
        <Row label={t("library.graphics.brightShadows")} hint={t("library.graphics.brightShadowsHint")}>
          <Switch checked={graphics.bright_shadows} onCheckedChange={(bright_shadows) => onChange({ ...graphics, bright_shadows })} aria-label={t("library.graphics.brightShadows")} />
        </Row>
        <Row label={t("library.graphics.fullscreen")} hint={t("library.graphics.fullscreenHint")}>
          <Switch checked={graphics.fullscreen} onCheckedChange={(fullscreen) => onChange({ ...graphics, fullscreen })} aria-label={t("library.graphics.fullscreen")} />
        </Row>
      </Group>
    </>
  )
}
