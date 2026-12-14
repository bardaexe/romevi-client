import { useCallback, useEffect, useState } from "react"
import { Row } from "@/components/ui/group"
import { Input } from "@/components/ui/input"
import { Select } from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import larpMessages from "@/i18n/messages/en/larp"
import { run } from "@/lib/store"
import type { Graphics, LaunchOption, LaunchOptionsView, Project } from "@/lib/types"

type LaunchKey = Exclude<keyof typeof larpMessages.launch, "auto" | "empty" | "values" | "console" | "skip_intro">
type LaunchWord = keyof typeof larpMessages.launch.values
type ValueWord = keyof typeof larpMessages.values

const isLaunchKey = (key: string): key is LaunchKey => key in larpMessages.launch && !["auto", "empty", "values", "console", "skip_intro"].includes(key)

/** What Default leaves, where the package's launch.ps1 has a known default (launch_options.rs). */
const LAUNCH_DEFAULTS: Partial<Record<LaunchKey, string>> = {
  ultrawide: "off",
  vsync: "off",
  tearing: "on",
  hide_pipeline_banner: "off",
  game_language: "auto",
  dlss_preset: "k",
  async_compute: "on",
  lazy_pipelines: "off",
  rendering_threads: "8",
  gpu_crash_details: "off",
  dstorage_cache_gb: "256",
  ds_input: "auto",
  ds_triggers: "on",
  ds_trigger_strength: "strong",
  ds_lightbar: "dynamic",
  ds_haptics: "on",
}

/** The game's languages, each by its own name: the same in every language. */
const LANGUAGES: Record<string, string> = {
  "en-us": "English", // i18n-ignore: language name
  "fr-fr": "Français", // i18n-ignore: language name
  "de-de": "Deutsch", // i18n-ignore: language name
  "it-it": "Italiano", // i18n-ignore: language name
  "es-es": "Español (España)", // i18n-ignore: language name
  "es-mx": "Español (Latinoamérica)", // i18n-ignore: language name
  "pt-br": "Português (Brasil)", // i18n-ignore: language name
  "pt-pt": "Português (Portugal)", // i18n-ignore: language name
  "ru-ru": "Русский", // i18n-ignore: language name
  "pl-pl": "Polski", // i18n-ignore: language name
  "ko-kr": "한국어", // i18n-ignore: language name
  "zh-cn": "简体中文", // i18n-ignore: language name
  "zh-tw": "繁體中文", // i18n-ignore: language name
}

/** A channel build's launch options (src-tauri/src/launch_options.rs), read again when its game starts or ends. */
export function useLaunchOptions(repo: string, playing: boolean) {
  const [view, setView] = useState<LaunchOptionsView | null>(null)
  const load = useCallback(() => {
    void run<LaunchOptionsView>({ type: "launch_options", repo }).then((found) => found && setView(found))
  }, [repo])
  useEffect(load, [load, playing])
  const set = async (key: string, value: string) => {
    const next = await run<LaunchOptionsView>({ type: "set_launch_option", repo, key, value })
    if (next) setView(next)
    else load()
  }
  return { view, set }
}

/** A launch option's value as the window names it. */
export function useLaunchValue() {
  const t = useT()
  return (key: string, value: string): string => {
    const v = value.toLowerCase()
    if (v === "default") return t("larp.default")
    if (v === "auto") return t("larp.launch.auto")
    if (key === "game_language") return LANGUAGES[v] ?? value
    if (key === "dlss_preset") return value.toUpperCase()
    if (key === "resolution") return value.replace("x", " × ")
    if (v in larpMessages.launch.values) return t(`larp.launch.values.${v as LaunchWord}`)
    if (v in larpMessages.values) return t(`larp.values.${v as ValueWord}`)
    return value
  }
}

/**
 * One launch option as a row: a list starting with Default, or a number field (empty is
 * Default). While the game runs, a value it did not start with says it applies at the next start.
 */
export function LaunchOptionRow({ option: o, view, set }: { option: LaunchOption; view: LaunchOptionsView; set(key: string, value: string): void }) {
  const t = useT()
  const valueLabel = useLaunchValue()
  if (!isLaunchKey(o.key)) return null
  const label = t(`larp.launch.${o.key}.label`)
  const waits = view.running && o.started !== null && o.started.toLowerCase() !== o.value.toLowerCase()
  const hint = (
    <>
      {t(`larp.launch.${o.key}.hint`)}
      {waits && <span className="mt-1 block">{t("larp.nextStart")}</span>}
    </>
  )
  const fallback = LAUNCH_DEFAULTS[o.key]
  if (o.choices.length === 0) {
    return (
      <Row label={label} hint={hint}>
        <NumberField key={o.value} option={o} label={label} placeholder={fallback ?? t("larp.launch.empty")} onCommit={(value) => set(o.key, value)} />
      </Row>
    )
  }
  const options = [
    { value: "default", label: fallback ? t("larp.defaultIs", { value: valueLabel(o.key, fallback) }) : t("larp.default") },
    ...o.choices.map((c) => ({ value: c, label: valueLabel(o.key, c) })),
  ]
  const current = o.value.toLowerCase() === "default" ? "default" : (o.choices.find((c) => c.toLowerCase() === o.value.toLowerCase()) ?? o.value)
  return (
    <Row label={label} hint={hint}>
      <Select label={label} value={current} options={options} onChange={(value) => set(o.key, value)} />
    </Row>
  )
}

/** A number launch option: saved when the field is left or Enter is pressed; empty is Default. */
function NumberField({ option: o, label, placeholder, onCommit }: { option: LaunchOption; label: string; placeholder: string; onCommit(value: string): void }) {
  const [text, setText] = useState(o.value.toLowerCase() === "default" ? "" : o.value)
  const commit = () => {
    const value = text.trim() === "" ? "default" : text.trim()
    if (value !== o.value) onCommit(value)
  }
  return (
    <Input
      aria-label={label}
      inputMode={o.decimal ? "decimal" : "numeric"}
      value={text}
      placeholder={placeholder}
      onChange={(e) => setText(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()}
      className="h-8 w-32 text-secondary tabular-nums"
    />
  )
}

/** The console profiles: product names, the same in every language. */
const CONSOLES = [
  { value: "x", label: "Series X" }, // i18n-ignore: product name
  { value: "s", label: "Series S" }, // i18n-ignore: product name
] as const

/** The build's console profile (`-SeriesS`), kept with its graphics settings. */
export function ConsoleRow({ project: p }: { project: Project }) {
  const t = useT()
  const g = p.launch.graphics
  const set = (graphics: Graphics) => void run({ type: "set_project_graphics", repo: p.repo, graphics })
  return (
    <Row label={t("larp.launch.console.label")} hint={t("larp.launch.console.hint")}>
      <Select label={t("larp.launch.console.label")} value={g.series_s ? "s" : "x"} options={CONSOLES} onChange={(v) => set({ ...g, series_s: v === "s" })} />
    </Row>
  )
}

/** "Skip intro movies" (`-Intro` when off), kept with the build's graphics settings. */
export function SkipIntroRow({ project: p }: { project: Project }) {
  const t = useT()
  const g = p.launch.graphics
  return (
    <Row label={t("larp.launch.skip_intro.label")} hint={t("larp.launch.skip_intro.hint")}>
      <Switch
        checked={g.runtime.skip_intro}
        onCheckedChange={(skip_intro) => void run({ type: "set_project_graphics", repo: p.repo, graphics: { ...g, runtime: { ...g.runtime, skip_intro } } })}
        aria-label={t("larp.launch.skip_intro.label")}
      />
    </Row>
  )
}
