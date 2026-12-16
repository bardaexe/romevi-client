// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { Row } from "@/components/ui/group"
import { Segmented } from "@/components/ui/segmented"
import { Select } from "@/components/ui/select"
import { useT } from "@/i18n"
import type { LarpOption, LarpSettingsView } from "@/lib/types"
import { cn } from "@/lib/utils"
import { DEFAULTS, isPicture, isUntested, OVERLAY_MODES, PRODUCTS, WORDS } from "./larp-data"

/**
 * How the Game settings page shows a settings.ini option: its name, its value's words, the line
 * under it, and its control (a select, or a segmented control for the performance overlay).
 */
export function useLarpOptionUi(view: LarpSettingsView | null, locked: boolean, set: (key: string, value: string) => Promise<void>, waits: (o: LarpOption) => boolean) {
  const t = useT()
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
  /** One settings.ini option as a row. */
  const fileRow = (o: LarpOption) => (
    <Row key={o.key} label={label(o)} hint={hint(o)}>
      {select(o, label(o))}
    </Row>
  )
  return { valueLabel, select, label, hint, fileRow }
}
