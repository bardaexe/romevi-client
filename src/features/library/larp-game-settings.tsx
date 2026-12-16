// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { ChevronDown, ChevronLeft } from "lucide-react"
import { type ReactNode, useCallback, useEffect, useState } from "react"
import { toast } from "sonner"
import { applyLarpRecommendation, getLarpRecommendation, getLarpSettings, setLarpSetting } from "@/api/game-settings"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Segmented } from "@/components/ui/segmented"
import { Select } from "@/components/ui/select"
import { useT } from "@/i18n"
import larpMessages from "@/i18n/messages/en/larp"
import type { LarpOption, LarpRecommendation, LarpSettingsView, Project } from "@/lib/types"
import { cn, isChannel } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"
import { ControlsSettings } from "./controls-settings"
import { waitsForStart } from "./game-settings-rules"
import { ConsoleRow, LaunchOptionRow, SkipIntroRow, useLaunchOptions } from "./launch-options"
import { ShadersSettings } from "./shaders-settings"

type PictureKey = keyof typeof larpMessages.picture
type UntestedKey = keyof typeof larpMessages.untestedOptions
type ValueWord = keyof typeof larpMessages.values

const isPicture = (key: string): key is PictureKey => key in larpMessages.picture
const isUntested = (key: string): key is UntestedKey => key in larpMessages.untestedOptions

/**
 * The [picture] options in three groups, in the order the page shows them: larp's, and those
 * only ROME VI's runtime (VODKA) has. A [picture] option the file documents that no group
 * names goes under Other, by the file's own name for it.
 */
const GROUPS: { id: "upscaling" | "picture" | "display"; keys: PictureKey[] }[] = [
  {
    id: "upscaling",
    keys: ["resolution", "upscaler", "upscaler_mode", "upscaler_sharpening", "upscaler_sharpener", "ray_reconstruction", "frame_generation", "frame_generator", "reflex"],
  },
  {
    id: "picture",
    keys: ["hdr", "exposure", "gamma", "taa", "scaling_mode", "motion_blur", "motion_blur_limit", "motion_blur_scale", "sync_interval", "depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"],
  },
  { id: "display", keys: ["display_mode", "frame_rate", "perf_overlay", "texture_detail", "draw_scale", "nvapi_cvv", "hud_placement", "hud_scale", "first_person"] },
]

/**
 * A ROME VI build's Game settings, in sub-sections: each a list of groups of rows, by key. A key
 * is a settings.ini option, a launch option (options.ini) or one of the build's own rows
 * ("console", "skip_intro"); one the build does not have is left out, and so is a group or
 * sub-section left empty. "resolution" is the launch option where the package takes one.
 */
type SectionId = "display" | "upscaling" | "quality" | "effects" | "controls" | "shaders" | "advanced" | "experimental"
const SECTIONS: { id: SectionId; groups: { group?: "overlay" | "controller" | "extra"; keys: string[] }[] }[] = [
  {
    id: "display",
    groups: [
      { keys: ["console", "display_mode", "resolution", "ultrawide", "hdr", "frame_rate", "vsync", "tearing", "gamma", "exposure", "hud_placement", "hud_scale"] },
      { group: "overlay", keys: ["perf_overlay", "hide_pipeline_banner"] },
    ],
  },
  { id: "upscaling", groups: [{ keys: ["upscaler", "upscaler_mode", "upscaler_sharpening", "ray_reconstruction", "frame_generation", "frame_generator", "reflex"] }] },
  { id: "quality", groups: [{ keys: ["texture_detail", "draw_scale", "motion_blur"] }] },
  { id: "effects", groups: [{ keys: ["depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze", "first_person"] }] },
  { id: "controls", groups: [{ group: "controller", keys: ["ds_input", "ds_triggers", "ds_trigger_strength", "ds_lightbar", "ds_haptics"] }] },
  { id: "shaders", groups: [] },
  {
    id: "advanced",
    groups: [
      {
        keys: [
          "game_language", "skip_intro", "dlss_preset", "upscaler_sharpener", "scaling_mode", "taa", "motion_blur_limit", "motion_blur_scale", "sync_interval",
          "async_compute", "lazy_pipelines", "rendering_threads", "mip_bias", "stream_budget", "card_budget", "texture_cache_mb", "dstorage_cache_gb",
          "gpu_crash_details", "nvapi_cvv",
        ],
      },
    ],
  },
  { id: "experimental", groups: [] },
]
const SECTIONED = new Set(SECTIONS.flatMap((s) => s.groups.flatMap((g) => g.keys)))

/** The sub-section each build showed last, while the window is open. */
const lastSection = new Map<string, SectionId>()

/** The performance overlay's modes, as a segmented control: Default is Off. */
const OVERLAY_MODES = ["off", "simple", "advanced"] as const
const GROUPED = new Set<string>(GROUPS.flatMap((g) => g.keys))

/**
 * What Default gives where larp names it: its own options' defaults (larp-game's
 * `Target::layer_default`) and the game's values larp's notes give. The upscaler and the frame
 * generator are DLSS where the card has it, else FSR, which their hints say.
 */
const DEFAULTS: Partial<Record<PictureKey, string>> = {
  upscaler_mode: "performance",
  upscaler_sharpening: "off",
  frame_generation: "off",
  reflex: "on",
  exposure: "0.0",
  gamma: "15",
  motion_blur_limit: "16",
  motion_blur_scale: "1",
  texture_detail: "full",
  nvapi_cvv: "off",
  hud_placement: "centered",
  hud_scale: "100%",
  first_person: "off",
}

/** larp's values that are words, by the message that names them. */
const WORDS: Record<string, ValueWord> = {
  off: "off",
  on: "on",
  boost: "boost",
  low: "low",
  medium: "medium",
  high: "high",
  ultra: "ultra",
  native: "native",
  "ultra quality": "ultraQuality",
  quality: "quality",
  balanced: "balanced",
  performance: "performance",
  "ultra performance": "ultraPerformance",
  full: "full",
  "1 level down": "oneLevelDown",
  "2 levels down": "twoLevelsDown",
  centered: "centered",
  "screen edges": "screenEdges",
  borderless: "borderless",
  windowed: "windowed",
  simple: "simple",
  advanced: "advanced",
}

/** Upscalers and frame generators: product names, the same in every language. */
const PRODUCTS: Record<string, string> = {
  dlss: "DLSS", // i18n-ignore: product name
  fsr: "FSR", // i18n-ignore: product name
  dittosr: "DittoSR", // i18n-ignore: product name
  ditto: "DittoSR", // i18n-ignore: product name
  mvfg: "MVFG", // i18n-ignore: product name
  xess: "XeSS", // i18n-ignore: product name
  rcas: "RCAS", // i18n-ignore: product name
  cas: "CAS", // i18n-ignore: product name
}

/**
 * The game settings of a larp build (its `<data>\7952987A\settings.ini`) or a ROME VI channel
 * build (`<package>\preferences\7952987A\settings.ini`), read when the game starts: "Configure
 * for my PC" first, then the [picture] options as rows, the [untested] ones behind a row. A file
 * that documents its own options (VODKA's) gives their values and the line on each. A build
 * whose runtime applies changes live (its package's features.json) stays open while the game
 * runs, each row saying when its change lands; another build is locked then, as its game saves
 * the file as it read it.
 */
export function LarpGameSettings({
  project: p,
  back,
  effects,
  advanced,
}: {
  project: Project
  /** Back to the Graphics tab, for a larp build; a ROME VI build's tab is this page, in sub-sections. */
  back?(): void
  /** More groups under Effects and camera and under Advanced (a ROME VI build's ReShade, its Developer mode rows). */
  effects?: ReactNode
  advanced?: ReactNode
}) {
  const t = useT()
  const [view, setView] = useState<LarpSettingsView | null>(null)
  const [more, setMore] = useState(false)
  const [section, setSection] = useState<SectionId>(() => lastSection.get(p.repo) ?? "display")
  const open = (id: SectionId) => {
    lastSection.set(p.repo, id)
    setSection(id)
  }
  // Start-only options changed while this game runs, where it does not say what it runs with.
  const [later, setLater] = useState<ReadonlySet<string>>(new Set())
  const playing = useStore((s) => !!s.snap && s.snap.job.running && s.snap.job.repo === p.repo && s.snap.job.stage_kind === "playing")
  const load = useCallback(() => {
    void run(getLarpSettings(p.repo)).then((found) => found && setView(found))
  }, [p.repo])
  // Read again when the game starts or ends: the game itself may have changed the file.
  useEffect(load, [load, playing])
  useEffect(() => {
    if (!playing) setLater(new Set())
  }, [playing])

  const running = playing || !!view?.running
  const live = !!view?.live
  // While a live game runs, its own changes (F7, the sensitivity keys) show within seconds, and
  // whenever the window comes back.
  useEffect(() => {
    if (!running || !live) return
    const timer = setInterval(load, 2000)
    window.addEventListener("focus", load)
    return () => {
      clearInterval(timer)
      window.removeEventListener("focus", load)
    }
  }, [running, live, load])
  const locked = !view || !view.exists || (running && !live)
  const set = async (key: string, value: string) => {
    const next = await run(setLarpSetting(p.repo, key, value))
    if (next) setView(next)
    else load()
    if (running && live) setLater((s) => new Set(s).add(key))
  }
  const waits = (o: LarpOption) => waitsForStart(o, running, live, later)

  const valueLabel = (key: string, value: string): string => {
    if (value.toLowerCase() === "default") return t("larp.default")
    const word = WORDS[value.toLowerCase()]
    if (word) return t(`larp.values.${word}`)
    const product = PRODUCTS[value.toLowerCase()]
    if (product) return product
    if (key === "resolution") return value.replace("x", " × ")
    if (key === "exposure") return `${value} EV`
    return value
  }
  const select = (o: LarpOption, label: string) => {
    const current = o.value.toLowerCase() === "default" ? "default" : (o.choices.find((c) => c.toLowerCase() === o.value.toLowerCase()) ?? o.value)
    if (o.key === "perf_overlay") {
      const modes = OVERLAY_MODES.filter((m) => o.choices.includes(m))
      return (
        <Segmented
          label={label}
          value={current === "default" ? "off" : current}
          options={modes.map((m) => ({ value: m, label: t(`larp.values.${m}`) }))}
          onChange={(value) => !locked && void set(o.key, value)}
        />
      )
    }
    // What Default gives: the title's own value where the running game said it, else larp's
    // where it names one (a documented file's runtime may choose otherwise).
    const fallback = o.title ?? (isPicture(o.key) && !view?.documented ? DEFAULTS[o.key] : undefined)
    const options = [
      { value: "default", label: fallback ? t("larp.defaultIs", { value: valueLabel(o.key, fallback) }) : t("larp.default") },
      ...o.choices.map((c) => ({ value: c, label: valueLabel(o.key, c) })),
    ]
    return <Select label={label} value={current} options={options} disabled={locked} onChange={(value) => void set(o.key, value)} />
  }

  const byKey = new Map((view?.options ?? []).map((o) => [o.key, o]))
  // larp's list shows the [untested] options it names; a documented file, every one it has.
  const untested = (view?.options ?? []).filter((o) => o.section === "untested" && (view?.documented || isUntested(o.key)))
  const other = (view?.options ?? []).filter((o) => o.section === "picture" && !GROUPED.has(o.key))
  /** An option's name: the window's own, else the file's. */
  const label = (o: LarpOption) => (isPicture(o.key) ? t(`larp.picture.${o.key}.label`) : isUntested(o.key) ? t(`larp.untestedOptions.${o.key}`) : (o.name ?? o.key))
  /** What the running game says of it, and whether the change waits for the next start: plain lines under the hint. */
  const lines = (o: LarpOption) => [o.status, waits(o) ? t("larp.nextStart") : null].filter((l): l is string => !!l)
  /** The line under it: the file's own where it documents its options, else the window's; then the lines above. */
  const hint = (o: LarpOption, own = true) => {
    const base = own ? (view?.documented && o.about) || (isPicture(o.key) ? t(`larp.picture.${o.key}.hint`) : undefined) : undefined
    const extra = lines(o)
    if (!extra.length) return base
    return (
      <>
        {base}
        {extra.map((line) => (
          <span key={line} className={cn("block", base && "mt-1")}>
            {line}
          </span>
        ))}
      </>
    )
  }
  const note = !view ? null : running ? (live ? t("larp.runningLive") : t("larp.running")) : !view.exists ? t("larp.missing") : null
  // A channel build's launch options (its package's options.ini), read at each start.
  const channel = isChannel(p.repo)
  const launch = useLaunchOptions(p.repo, playing)
  const openSystem = useStore((s) => s.openSystem)
  /** One settings.ini option as a row. */
  const fileRow = (o: LarpOption) => (
    <Row key={o.key} label={label(o)} hint={hint(o)}>
      {select(o, label(o))}
    </Row>
  )
  /** A row by its key in SECTIONS: the build's own, a launch option, or a settings.ini option; null where the build has none. */
  const rowFor = (key: string): ReactNode => {
    if (key === "console") return <ConsoleRow key={key} project={p} />
    if (key === "skip_intro") return <SkipIntroRow key={key} project={p} />
    const started = launch.view?.options.find((o) => o.key === key)
    if (started && launch.view) return <LaunchOptionRow key={key} option={started} view={launch.view} set={(k, value) => void launch.set(k, value)} />
    const o = view ? byKey.get(key) : undefined
    // Ray Reconstruction needs its optional runtime: where the build lists it uninstalled, the
    // row says so and links to the System page, which installs it.
    if (o && key === "ray_reconstruction" && launch.view?.ray_reconstruction === false)
      return (
        <Row
          key={key}
          label={label(o)}
          hint={
            <>
              {hint(o)}
              <span className="mt-1 block">
                {t("larp.rayReconstructionMissing")}{" "}
                <button type="button" onClick={() => openSystem(p.repo)} className="cursor-pointer text-accent-fg underline-offset-2 hover:underline">
                  {t("larp.rayReconstructionInstall")}
                </button>
              </span>
            </>
          }
        >
          {select(o, label(o))}
        </Row>
      )
    return o ? fileRow(o) : null
  }
  const untestedGroup = untested.length > 0 && (
    <Group title={more ? t("larp.untested") : undefined}>
      <button type="button" onClick={() => setMore((v) => !v)} aria-expanded={more} className="group block w-full cursor-pointer text-start">
        <Row label={more ? t("larp.showLess") : t("larp.showMore", { count: untested.length })} hint={t("larp.untestedHint")}>
          <ChevronDown className={cn("size-4 text-fg-4 transition-transform duration-150 group-hover:text-fg motion-reduce:transition-none", more && "rotate-180")} aria-hidden />
        </Row>
      </button>
      {more &&
        untested.map((o) => (
          <Row key={o.key} label={label(o)} hint={hint(o, false)}>
            {select(o, label(o))}
          </Row>
        ))}
    </Group>
  )
  const configure = <ConfigureForPc project={p} locked={running && !live} valueLabel={valueLabel} labelOf={(key) => { const o = byKey.get(key); return o ? label(o) : key }} onApplied={setView} />

  if (channel && !back) {
    // A documented file's options no sub-section names go under Advanced, by the file's own names.
    const unnamed = (view?.options ?? []).filter((o) => o.section === "picture" && !SECTIONED.has(o.key))
    const groupsOf = (id: SectionId) =>
      (SECTIONS.find((s) => s.id === id)?.groups ?? [])
        .map((g) => ({ group: g.group, rows: g.keys.map(rowFor).filter(Boolean) }))
        .concat(id === "advanced" && unnamed.length ? [{ group: "extra" as const, rows: unnamed.map(fileRow) }] : [])
        .filter((g) => g.rows.length > 0)
    const shown = SECTIONS.filter((s) => s.id === "display" || s.id === "controls" || (s.id === "shaders" ? !!launch.view?.prepare_shaders : s.id === "experimental" ? !!untestedGroup : groupsOf(s.id).length > 0 || (s.id === "effects" && !!effects) || (s.id === "advanced" && !!advanced)))
    const current = shown.some((s) => s.id === section) ? section : "display"
    return (
      <div className="space-y-8">
        <nav aria-label={t("larp.sections.label")} className="-mt-2 flex flex-wrap gap-x-4 gap-y-1">
          {shown.map((s) => (
            <button
              key={s.id}
              type="button"
              aria-current={s.id === current ? "true" : undefined}
              onClick={() => open(s.id)}
              className={cn("h-8 cursor-pointer text-secondary font-medium transition-colors duration-150", s.id === current ? "text-fg" : "text-fg-3 hover:text-fg-2")}
            >
              {t(`larp.sections.${s.id}`)}
            </button>
          ))}
        </nav>
        {note && <p className="text-body text-fg-2">{note}</p>}
        {current === "display" && configure}
        {current === "controls" && <ControlsSettings repo={p.repo} playing={playing} />}
        {current === "shaders" && <ShadersSettings project={p} playing={running} />}
        {groupsOf(current).map((g, i) => (
          <Group key={g.group ?? i} title={g.group ? t(`larp.groups.${g.group}`) : undefined}>
            {g.rows}
          </Group>
        ))}
        {current === "effects" && effects}
        {current === "advanced" && advanced}
        {current === "experimental" && untestedGroup}
      </div>
    )
  }

  return (
    <div className="space-y-8">
      <div>
        <button type="button" onClick={back} className="flex cursor-pointer items-center gap-1 text-secondary text-fg-3 hover:text-fg">
          <ChevronLeft className="size-4" /> {t("common.back")}
        </button>
        <h3 className="mt-4 text-lead font-semibold text-fg">{t("larp.title")}</h3>
        <p className="mt-1 text-secondary text-fg-3">{t("larp.description")}</p>
        {note && <p className="mt-3 text-body text-fg-2">{note}</p>}
      </div>
      {configure}
      {view && (
        <>
          {GROUPS.map((group) => {
            const rows = group.keys.flatMap((key) => byKey.get(key) ?? [])
            if (!rows.length) return null
            return (
              <Group key={group.id} title={t(`larp.groups.${group.id}`)}>
                {rows.map(fileRow)}
              </Group>
            )
          })}
          {other.length > 0 && <Group title={t("larp.groups.extra")}>{other.map(fileRow)}</Group>}
          {untestedGroup}
        </>
      )}
    </div>
  )
}

/**
 * "Configure for my PC" (src-tauri/src/pc_settings.rs): what the launcher would set for this
 * PC's card, memory and processor, each with its reason, behind Review; Apply makes the changes.
 * The launcher also does it by itself at a channel build's first start after the game wrote
 * the file, while every option is still at Default.
 */
function ConfigureForPc({
  project: p,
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
    void run(getLarpRecommendation(p.repo)).then((found) => found && setRec(found))
  }, [p.repo])
  useEffect(load, [load])
  const consoleName = (seriesS: boolean) => (seriesS ? "Series S" : "Series X") // i18n-ignore: product names
  const nothing = !!rec && rec.changes.length === 0 && !rec.console_change
  const apply = async () => {
    const view = await run(applyLarpRecommendation(p.repo))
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
          {rec.changes.map((c) => (
            <Row key={c.key} label={labelOf(c.key)} hint={c.why}>
              <span className="text-secondary text-fg-2 tabular-nums">{t("larp.configure.change", { now: valueLabel(c.key, c.now), value: valueLabel(c.key, c.value) })}</span>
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
