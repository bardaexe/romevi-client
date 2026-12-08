import { ChevronDown, ChevronLeft } from "lucide-react"
import { useCallback, useEffect, useState } from "react"
import { Group, Row } from "@/components/ui/group"
import { Select } from "@/components/ui/select"
import { useT } from "@/i18n"
import larpMessages from "@/i18n/messages/en/larp"
import { run, useStore } from "@/lib/store"
import type { LarpOption, LarpSettingsView, Project } from "@/lib/types"
import { cn } from "@/lib/utils"

type PictureKey = keyof typeof larpMessages.picture
type UntestedKey = keyof typeof larpMessages.untestedOptions
type ValueWord = keyof typeof larpMessages.values

const isPicture = (key: string): key is PictureKey => key in larpMessages.picture
const isUntested = (key: string): key is UntestedKey => key in larpMessages.untestedOptions

/** larp's [picture] options in three groups, in the order the page shows them. */
const GROUPS: { id: keyof typeof larpMessages.groups; keys: PictureKey[] }[] = [
  { id: "upscaling", keys: ["resolution", "upscaler", "upscaler_mode", "upscaler_sharpening", "frame_generation", "frame_generator", "reflex"] },
  { id: "picture", keys: ["exposure", "gamma", "taa", "scaling_mode", "motion_blur", "motion_blur_limit", "motion_blur_scale"] },
  { id: "display", keys: ["texture_detail", "nvapi_cvv", "hud_placement", "hud_scale", "first_person"] },
]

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
}

/** Upscalers and frame generators: product names, the same in every language. */
const PRODUCTS: Record<string, string> = {
  dlss: "DLSS", // i18n-ignore: product name
  fsr: "FSR", // i18n-ignore: product name
  dittosr: "DittoSR", // i18n-ignore: product name
  ditto: "DittoSR", // i18n-ignore: product name
  mvfg: "MVFG", // i18n-ignore: product name
}

/**
 * larp's own game settings for a larp build (its `<data>\7952987A\settings.ini`, read when the
 * game starts): the [picture] options as rows, the [untested] ones behind a row. Locked while
 * the game runs, whose own menu saves the file as it read it.
 */
export function LarpGameSettings({ project: p, back }: { project: Project; back(): void }) {
  const t = useT()
  const [view, setView] = useState<LarpSettingsView | null>(null)
  const [more, setMore] = useState(false)
  const playing = useStore((s) => !!s.snap && s.snap.job.running && s.snap.job.repo === p.repo && s.snap.job.stage_kind === "playing")
  const load = useCallback(() => {
    void run<LarpSettingsView>({ type: "larp_settings", repo: p.repo }).then((found) => found && setView(found))
  }, [p.repo])
  // Read again when the game ends: its own menu may have changed the file.
  useEffect(load, [load, playing])

  const running = playing || !!view?.running
  const locked = !view || !view.exists || running
  const set = async (key: string, value: string) => {
    const next = await run<LarpSettingsView>({ type: "set_larp_setting", repo: p.repo, key, value })
    if (next) setView(next)
    else load()
  }

  const valueLabel = (key: string, value: string): string => {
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
    const fallback = isPicture(o.key) ? DEFAULTS[o.key] : undefined
    const options = [
      { value: "default", label: fallback ? t("larp.defaultIs", { value: valueLabel(o.key, fallback) }) : t("larp.default") },
      ...o.choices.map((c) => ({ value: c, label: valueLabel(o.key, c) })),
    ]
    return <Select label={label} value={current} options={options} disabled={locked} onChange={(value) => void set(o.key, value)} />
  }

  const byKey = new Map((view?.options ?? []).map((o) => [o.key, o]))
  const untested = (view?.options ?? []).filter((o) => o.section === "untested" && isUntested(o.key))
  const note = !view ? null : running ? t("larp.running") : !view.exists ? t("larp.missing") : null

  return (
    <div className="max-w-[760px] space-y-8">
      <div>
        <button type="button" onClick={back} className="flex cursor-pointer items-center gap-1 text-secondary text-fg-3 hover:text-fg">
          <ChevronLeft className="size-4" /> {t("common.back")}
        </button>
        <h3 className="mt-4 text-lead font-semibold text-fg">{t("larp.title")}</h3>
        <p className="mt-1 text-secondary text-fg-3">{t("larp.description")}</p>
        {note && <p className="mt-3 text-body text-fg-2">{note}</p>}
      </div>
      {view && (
        <>
          {GROUPS.map((group) => (
            <Group key={group.id} title={t(`larp.groups.${group.id}`)}>
              {group.keys.map((key) => {
                const o = byKey.get(key)
                if (!o) return null
                const label = t(`larp.picture.${key}.label`)
                return (
                  <Row key={key} label={label} hint={t(`larp.picture.${key}.hint`)}>
                    {select(o, label)}
                  </Row>
                )
              })}
            </Group>
          ))}
          {untested.length > 0 && (
            <Group title={more ? t("larp.untested") : undefined}>
              <button type="button" onClick={() => setMore((v) => !v)} aria-expanded={more} className="group block w-full cursor-pointer text-start">
                <Row label={more ? t("larp.showLess") : t("larp.showMore", { count: untested.length })} hint={t("larp.untestedHint")}>
                  <ChevronDown className={cn("size-4 text-fg-4 transition-transform duration-150 group-hover:text-fg motion-reduce:transition-none", more && "rotate-180")} aria-hidden />
                </Row>
              </button>
              {more &&
                untested.map((o) => {
                  if (!isUntested(o.key)) return null
                  const label = t(`larp.untestedOptions.${o.key}`)
                  return (
                    <Row key={o.key} label={label}>
                      {select(o, label)}
                    </Row>
                  )
                })}
            </Group>
          )}
        </>
      )}
    </div>
  )
}
