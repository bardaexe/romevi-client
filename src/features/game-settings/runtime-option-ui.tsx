// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { Row } from "@/components/ui/group"
import { Segmented } from "@/components/ui/segmented"
import { Select } from "@/components/ui/select"
import { useT } from "@/i18n"
import type { RuntimeOption, RuntimeSettingsView } from "@/lib/types"
import { cn } from "@/lib/utils"
import { layoutOf, NEWER_DEFAULTS, namedOption, namedValue } from "./option-names"
import { lacksNvidia } from "./option-rules"
import { DEFAULTS, isPicture, isUntested, OVERLAY_MODES, PRODUCTS, WORDS } from "./runtime-data"

/**
 * How the Game settings page shows a settings.ini option: its name, its value's words, the line
 * under it, and its control (a select, or a segmented control for the performance overlay).
 */
export function useRuntimeOptionUi(view: RuntimeSettingsView | null, locked: boolean, set: (key: string, value: string) => Promise<void>, waits: (o: RuntimeOption) => boolean, nvidia: boolean | null) {
  const t = useT()
  const valueLabel = (key: string, value: string): string => {
    if (value.toLowerCase() === "default") return t("runtime.default")
    const named = namedOption(t, key) || layoutOf(key) ? namedValue(t, key, value) : null
    if (named) return named
    const word = WORDS[value.toLowerCase()]
    if (word) return t(`runtime.values.${word}`)
    const product = PRODUCTS[value.toLowerCase()]
    if (product) return product
    if (key === "resolution") return value.replace("x", " × ")
    if (key === "exposure") return `${value} EV`
    return value
  }
  const select = (option: RuntimeOption, label: string) => {
    const current = option.value.toLowerCase() === "default" ? "default" : (option.choices.find((c) => c.toLowerCase() === option.value.toLowerCase()) ?? option.value)
    if (option.key === "perf_overlay") {
      const modes = OVERLAY_MODES.filter((m) => option.choices.includes(m))
      return (
        <Segmented
          label={label}
          value={current === "default" ? "off" : current}
          options={modes.map((m) => ({ value: m, label: t(`runtime.values.${m}`) }))}
          onChange={(value) => !locked && void set(option.key, value)}
        />
      )
    }
    // What Default gives: the title's own value where the running game said it, else larp's
    // where it names one (a documented file's runtime may choose otherwise).
    const fallback = option.title ?? (isPicture(option.key) && !view?.documented ? DEFAULTS[option.key] : NEWER_DEFAULTS[option.key])
    const options = [
      { value: "default", label: fallback ? t("runtime.defaultIs", { value: valueLabel(option.key, fallback) }) : t("runtime.default") },
      ...option.choices.map((c) => ({ value: c, label: valueLabel(option.key, c) })),
    ]
    return <Select label={label} value={current} options={options} disabled={locked} onChange={(value) => void set(option.key, value)} />
  }

  /** An option's name: the window's own, else the file's. */
  const label = (option: RuntimeOption) => namedOption(t, option.key)?.label ?? (isPicture(option.key) ? t(`runtime.picture.${option.key}.label`) : isUntested(option.key) ? t(`runtime.untestedOptions.${option.key}`) : (option.name ?? option.key))
  /** What the running game says of it, and whether the change waits for the next start: plain lines under the hint. */
  const lines = (option: RuntimeOption) => [option.status, lacksNvidia(option.key, nvidia) ? t("runtimeOptions.needsNvidia") : null, waits(option) ? t("runtime.nextStart") : null].filter((l): l is string => !!l)
  /** The line under it: the window's for a newer build's option, else the file's own where it documents its options, else the window's; then the lines above. */
  const hint = (option: RuntimeOption, own = true) => {
    const named = namedOption(t, option.key)
    const base = named ? named.hint : own ? (view?.documented && option.about) || (isPicture(option.key) ? t(`runtime.picture.${option.key}.hint`) : undefined) : undefined
    const extra = lines(option)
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
  const fileRow = (option: RuntimeOption) => (
    <Row key={option.key} label={label(option)} hint={hint(option)}>
      {select(option, label(option))}
    </Row>
  )
  return { valueLabel, select, label, hint, fileRow }
}
