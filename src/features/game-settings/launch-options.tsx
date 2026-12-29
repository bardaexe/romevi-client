// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useCallback, useEffect, useState } from "react"
import { getLaunchOptions, setLaunchOption } from "@/api/game-settings"
import { setProjectGraphics } from "@/api/launch"
import { Row } from "@/components/ui/group"
import { Input } from "@/components/ui/input"
import { Select } from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import runtimeMessages from "@/i18n/messages/en/runtime"
import type { Graphics, LaunchOption, LaunchOptionsView, Project } from "@/lib/types"
import { run } from "@/state/refresh"

type LaunchKey = Exclude<keyof typeof runtimeMessages.launch, "auto" | "number" | "range" | "values" | "console" | "skip_intro">
type LaunchWord = keyof typeof runtimeMessages.launch.values
type ValueWord = keyof typeof runtimeMessages.values

const isLaunchKey = (key: string): key is LaunchKey => key in runtimeMessages.launch && !["auto", "number", "range", "values", "console", "skip_intro"].includes(key)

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
    void run(getLaunchOptions(repo)).then((found) => found && setView(found))
  }, [repo])
  useEffect(load, [load, playing])
  const set = async (key: string, value: string) => {
    const next = await run(setLaunchOption(repo, key, value))
    if (next) setView(next)
    else load()
  }
  return { view, set }
}

/** A launch option's value as the window names it. */
export function useLaunchValue() {
  const t = useT()
  return (key: string, value: string): string => {
    const lower = value.toLowerCase()
    if (lower === "default") return t("runtime.default")
    if (lower === "auto") return t("runtime.launch.auto")
    if (key === "game_language") return LANGUAGES[lower] ?? value
    if (key === "dlss_preset") return value.toUpperCase()
    if (key === "resolution") return value.replace("x", " × ")
    if (lower === "auto-soft") return t("runtime.launch.values.autoSoft")
    if (lower in runtimeMessages.launch.values) return t(`runtime.launch.values.${lower as LaunchWord}`)
    if (lower in runtimeMessages.values) return t(`runtime.values.${lower as ValueWord}`)
    return value
  }
}

/**
 * One launch option as a row: a list starting with Default (with what Default behaves as, where
 * the package says), a number field (empty is Default), or both, where an option takes a word
 * or a number (the list's Number shows the field). While the game runs, a value it did not start
 * with says it applies at the next start. `note`: why it does nothing on this PC.
 */
export function LaunchOptionRow({ option, view, note, set }: { option: LaunchOption; view: LaunchOptionsView; note?: string; set(key: string, value: string): void }) {
  const t = useT()
  const valueLabel = useLaunchValue()
  const isNumber = option.min !== null && option.value.toLowerCase() !== "default" && !option.choices.some((c) => c.toLowerCase() === option.value.toLowerCase())
  const [typing, setTyping] = useState(isNumber)
  if (!isLaunchKey(option.key)) return null
  const label = t(`runtime.launch.${option.key}.label`)
  const waits = view.running && option.started !== null && option.started.toLowerCase() !== option.value.toLowerCase()
  const hint = (
    <>
      {t(`runtime.launch.${option.key}.hint`)}
      {note && <span className="mt-1 block">{note}</span>}
      {waits && <span className="mt-1 block">{t("runtime.nextStart")}</span>}
    </>
  )
  const defaultLabel = option.default_is ? t("runtime.defaultIs", { value: valueLabel(option.key, option.default_is) }) : t("runtime.default")
  const field = option.min !== null && (
    <NumberField key={option.value} option={option} label={label} placeholder={option.choices.length ? "" : defaultLabel} onCommit={(value) => set(option.key, value)} />
  )
  if (option.choices.length === 0) {
    return (
      <Row label={label} hint={hint}>
        {field}
      </Row>
    )
  }
  const options = [
    { value: "default", label: defaultLabel },
    ...option.choices.map((c) => ({ value: c, label: valueLabel(option.key, c) })),
    ...(option.min !== null ? [{ value: NUMBER, label: t("runtime.launch.number") }] : []),
  ]
  const current = typing || isNumber ? NUMBER : option.value.toLowerCase() === "default" ? "default" : (option.choices.find((c) => c.toLowerCase() === option.value.toLowerCase()) ?? option.value)
  return (
    <Row label={label} hint={hint}>
      {(typing || isNumber) && field}
      <Select
        label={label}
        value={current}
        options={options}
        onChange={(value) => {
          setTyping(value === NUMBER)
          if (value !== NUMBER) set(option.key, value)
        }}
      />
    </Row>
  )
}

/** The list's entry that shows the number field. */
const NUMBER = "__number"

/** A number launch option: saved when the field is left or Enter is pressed; empty is Default. */
function NumberField({ option, label, placeholder, onCommit }: { option: LaunchOption; label: string; placeholder: string; onCommit(value: string): void }) {
  const t = useT()
  const numeric = option.value.toLowerCase() !== "default" && !option.choices.some((c) => c.toLowerCase() === option.value.toLowerCase())
  const [text, setText] = useState(numeric ? option.value : "")
  const commit = () => {
    const value = text.trim() === "" ? "default" : text.trim()
    if (value !== option.value && !(value === "default" && option.choices.length)) onCommit(value)
  }
  return (
    <div className="flex items-center gap-2">
      <Input
        aria-label={label}
        inputMode={option.decimals > 0 ? "decimal" : "numeric"}
        value={text}
        placeholder={placeholder}
        title={option.min !== null && option.max !== null ? t("runtime.launch.range", { min: option.min, max: option.max }) : undefined}
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()}
        className="h-8 w-28 text-secondary tabular-nums"
      />
      {option.unit && <span className="text-secondary text-fg-3">{option.unit}</span>}
    </div>
  )
}

/** The console profiles: product names, the same in every language. */
const CONSOLES = [
  { value: "x", label: "Series X" }, // i18n-ignore: product name
  { value: "s", label: "Series S" }, // i18n-ignore: product name
] as const

/** The build's console profile (`-SeriesS`), kept with its graphics settings. */
export function ConsoleRow({ project }: { project: Project }) {
  const t = useT()
  const saved = project.launch.graphics
  const set = (graphics: Graphics) => void run(setProjectGraphics(project.repo, graphics))
  return (
    <Row label={t("runtime.launch.console.label")} hint={t("runtime.launch.console.hint")}>
      <Select label={t("runtime.launch.console.label")} value={saved.series_s ? "s" : "x"} options={CONSOLES} onChange={(v) => set({ ...saved, series_s: v === "s" })} />
    </Row>
  )
}

/** "Skip intro movies" (`-Intro` when off), kept with the build's graphics settings. */
export function SkipIntroRow({ project }: { project: Project }) {
  const t = useT()
  const graphics = project.launch.graphics
  return (
    <Row label={t("runtime.launch.skip_intro.label")} hint={t("runtime.launch.skip_intro.hint")}>
      <Switch
        checked={graphics.runtime.skip_intro}
        onCheckedChange={(skip_intro) => void run(setProjectGraphics(project.repo, { ...graphics, runtime: { ...graphics.runtime, skip_intro } }))}
        aria-label={t("runtime.launch.skip_intro.label")}
      />
    </Row>
  )
}
