// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ChevronDown, RotateCcw } from "lucide-react"
import { useCallback, useEffect, useRef, useState } from "react"
import { getBindings, resetBindings, setBinding, setBindingOption } from "@/api/game-settings"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Select } from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import runtimeMessages from "@/i18n/messages/en/runtime"
import type { BindingControl, BindingOption, BindingsView } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { fromKey, fromMouse, fromWheel, withKey, withoutKey } from "./key-capture"

/** Decimal places shown for aim sensitivity, which moves in small steps. */
const AIM_DECIMALS = 4
/** Decimal places shown for the stick sensitivity. */
const SLIDER_DECIMALS = 3
/** Decimal places a slider writes, where it is not the stick sensitivity's. */
const DECIMALS: Partial<Record<OptionKey, number>> = { AimSensitivity: AIM_DECIMALS, GasRiseMs: 0 }
/** How long Reset waits for its confirming second click, in milliseconds. */
const RESET_ARMED_MS = 4000

type ControlKey = keyof typeof runtimeMessages.controls.keys
type OptionKey = keyof typeof runtimeMessages.controls.options
type ValueKey = keyof typeof runtimeMessages.controls.values
type GroupKey = keyof typeof runtimeMessages.controls.groups

/** The mouse options, then the keyboard ones, as the game's own menu had them. */
const MOUSE: OptionKey[] = ["AimSensitivity", "Sensitivity", "InvertY", "MenuMouse", "NativeAim"]
const KEYBOARD: OptionKey[] = ["SprintMode", "KeyboardDriving", "VehicleAutoCenter", "GasRiseMs", "AircraftBumperYaw", "AircraftTenkeyless", "NativeActions", "AutoPadLayout", "WheelWeaponSwitch", "Prompts"]

/** The keys in groups, as the game's own menu had them; the minigame keys fold away. */
const KEY_GROUPS: { id: GroupKey; keys: ControlKey[] }[] = [
  { id: "actions", keys: ["Headlights", "QuickThrow", "SwitchShoulder", "Dive", "VehicleAim", "Focus"] },
  { id: "vehicles", keys: ["Handbrake", "Horn"] },
  {
    id: "aircraft",
    keys: ["AircraftYawLeft", "AircraftYawRight", "AircraftPitchForward", "AircraftPitchBack", "AircraftRollLeft", "AircraftRollRight", "AircraftFire", "AircraftGear"],
  },
  { id: "movement", keys: ["MoveUp", "MoveDown", "MoveLeft", "MoveRight", "Sprint"] },
  { id: "combat", keys: ["RT", "LT", "A", "B", "X", "Y", "LB", "RB", "LS", "RS"] },
  { id: "menus", keys: ["Menu", "View", "DpadUp", "DpadDown", "DpadLeft", "DpadRight"] },
]
const MINIGAMES: ControlKey[] = ["RightStickMouse", "LookUp", "LookDown", "LookLeft", "LookRight"]

const isControl = (key: string): key is ControlKey => key in runtimeMessages.controls.keys

/**
 * A channel build's mouse and keyboard controls (its package's bindings.ini): the mouse and
 * keyboard options, then every key in groups. Locked while a game that does not take changes runs.
 */
export function ControlsSettings({ repo, playing }: { repo: string; playing: boolean }) {
  const t = useT()
  const [view, setView] = useState<BindingsView | null>(null)
  const [minigames, setMinigames] = useState(false)
  const load = useCallback(() => {
    void run(getBindings(repo)).then((found) => found && setView(found))
  }, [repo])
  useEffect(load, [load, playing])
  if (!view) return null
  const locked = view.running && !view.live
  const apply = async (change: Promise<BindingsView>) => {
    const next = await run(change)
    if (next) setView(next)
    else load()
  }
  const option = (key: OptionKey) => view.options.find((o) => o.key === key)
  const control = (key: ControlKey) => view.controls.find((c) => c.key === key)
  const note = view.running ? (view.live ? t("runtime.controls.runningLive") : t("runtime.controls.running")) : !view.exists ? t("runtime.controls.missing") : null
  const setKeys = (control: BindingControl, keys: string[]) => void apply(setBinding(repo, control.key, keys))
  const keyRows = (keys: ControlKey[]) =>
    keys.flatMap((key) => control(key) ?? []).map((c) => <KeyRow key={c.key} control={c} locked={locked} onChange={(keys) => setKeys(c, keys)} />)

  return (
    <div className="space-y-8">
      {note && <p className="text-body text-fg-2">{note}</p>}
      {[
        { title: t("runtime.controls.mouse"), keys: MOUSE },
        { title: t("runtime.controls.keyboard"), keys: KEYBOARD },
      ].map((group) => (
        <Group key={group.title} title={group.title}>
          {group.keys.flatMap((key) => option(key) ?? []).map((option) => (
            <OptionRow key={option.key} option={option} locked={locked} onChange={(value) => void apply(setBindingOption(repo, option.key, value))} />
          ))}
        </Group>
      ))}
      {KEY_GROUPS.map((group) => (
        <Group key={group.id} title={t(`runtime.controls.groups.${group.id}`)}>
          {keyRows(group.keys)}
        </Group>
      ))}
      <Group title={minigames ? t("runtime.controls.groups.minigames") : undefined}>
        <button type="button" onClick={() => setMinigames((v) => !v)} aria-expanded={minigames} className="group block w-full cursor-pointer text-start">
          <Row label={minigames ? t("runtime.controls.hideMinigames") : t("runtime.controls.showMinigames")} hint={t("runtime.controls.minigamesHint")}>
            <ChevronDown className={cn("size-4 text-fg-4 transition-transform duration-150 group-hover:text-fg motion-reduce:transition-none", minigames && "rotate-180")} aria-hidden />
          </Row>
        </button>
        {minigames && keyRows(MINIGAMES)}
      </Group>
      <Group>
        <Row label={t("runtime.controls.reset")} hint={t("runtime.controls.resetHint")}>
          <ResetButton disabled={locked} onReset={() => void apply(resetBindings(repo))} />
        </Row>
      </Group>
    </div>
  )
}

/** A mouse or keyboard option: a slider over its steps, a switch, or a list. */
function OptionRow({ option, locked, onChange }: { option: BindingOption; locked: boolean; onChange(value: string): void }) {
  const t = useT()
  const key = option.key as OptionKey
  const label = t(`runtime.controls.options.${key}.label`)
  const hint = t(`runtime.controls.options.${key}.hint`)
  if (option.steps.length > 0) {
    const value = Number(option.value)
    // The nearest step: a file's own value between two shows on the closer one.
    const at = option.steps.reduce((best, step, i) => (Math.abs(step - value) < Math.abs(option.steps[best] - value) ? i : best), 0)
    const places = DECIMALS[key] ?? SLIDER_DECIMALS
    return (
      <Row label={label} hint={hint}>
        <div className="flex items-center gap-3">
          <input
            type="range"
            min={0}
            max={option.steps.length - 1}
            value={at}
            disabled={locked}
            aria-label={label}
            aria-valuetext={option.value}
            onChange={(e) => onChange(option.steps[Number(e.target.value)].toFixed(places))}
            className="w-40 cursor-pointer accent-accent disabled:cursor-default disabled:opacity-45"
          />
          <span className="w-14 text-right text-secondary text-fg-2 tabular-nums">{option.value}</span>
        </div>
      </Row>
    )
  }
  if (option.choices.length === 0) {
    return (
      <Row label={label} hint={hint}>
        <Switch checked={option.value === "on"} disabled={locked} onCheckedChange={(on) => onChange(on ? "on" : "off")} aria-label={label} />
      </Row>
    )
  }
  const options = option.choices.map((c) => ({ value: c, label: c in runtimeMessages.controls.values ? t(`runtime.controls.values.${c as ValueKey}`) : c }))
  return (
    <Row label={label} hint={hint}>
      <Select label={label} value={option.value} options={options} disabled={locked} onChange={onChange} />
    </Row>
  )
}

/**
 * One control: its keys as chips, each a button that waits for a new key (a key, a mouse button
 * or the wheel; Delete removes it, Esc cancels), and a chip to add one.
 */
function KeyRow({ control, locked, onChange }: { control: BindingControl; locked: boolean; onChange(keys: string[]): void }) {
  const t = useT()
  const [waiting, setWaiting] = useState<number | null>(null)
  if (!isControl(control.key)) return null
  const label = t(`runtime.controls.keys.${control.key}`)
  const isDefault = control.keys.length === control.default.length && control.keys.every((k, i) => k === control.default[i])
  const addAt = control.single && control.keys.length > 0 ? null : control.keys.length
  const finish = (name: string | null, clear = false) => {
    const at = waiting
    setWaiting(null)
    if (at === null) return
    if (clear) {
      if (at < control.keys.length) onChange(withoutKey(control.keys, at))
    } else if (name) onChange(withKey(control.keys, at, name, control.single))
  }
  return (
    <Row label={label} hint={waiting !== null ? t("runtime.controls.pressHint") : undefined}>
      <div className="flex flex-wrap items-center justify-end gap-1.5">
        {control.keys.length === 0 && waiting === null && <span className="text-secondary text-fg-4">{t("runtime.controls.none")}</span>}
        {control.keys.map((key, i) => (
          <KeyChip key={key} label={key} title={t("runtime.controls.changeKey", { key })} waiting={waiting === i} locked={locked} onStart={() => setWaiting(i)} onDone={finish} />
        ))}
        {addAt !== null && (
          <KeyChip label="+" title={t("runtime.controls.add")} waiting={waiting === addAt} locked={locked} onStart={() => setWaiting(addAt)} onDone={finish} />
        )}
        {!isDefault && (
          <Tooltip label={t("runtime.controls.toDefault")}>
            <Button variant="ghost" size="icon-sm" disabled={locked} aria-label={t("runtime.controls.toDefault")} onClick={() => onChange(control.default)}>
              <RotateCcw />
            </Button>
          </Tooltip>
        )}
      </div>
    </Row>
  )
}

/** A key as a rectangular chip; while it waits, it takes the next key, mouse button or wheel turn. */
function KeyChip({ label, title, waiting, locked, onStart, onDone }: { label: string; title: string; waiting: boolean; locked: boolean; onStart(): void; onDone(name: string | null, clear?: boolean): void }) {
  const t = useT()
  const ref = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    if (!waiting) return
    const node = ref.current
    node?.focus()
    const key = (event: KeyboardEvent) => {
      event.preventDefault()
      event.stopPropagation()
      const got = fromKey(event.code)
      if (got.kind === "key") onDone(got.name)
      else if (got.kind === "cancel") onDone(null)
      else if (got.kind === "clear") onDone(null, true)
    }
    const mouse = (event: MouseEvent) => {
      event.preventDefault()
      event.stopPropagation()
      onDone(fromMouse(event.button))
    }
    const wheel = (event: WheelEvent) => {
      event.preventDefault()
      const name = fromWheel(event.deltaY)
      if (name) onDone(name)
    }
    const menu = (event: Event) => event.preventDefault()
    // Pressed after this click: the click that started waiting is not a key.
    const start = window.setTimeout(() => {
      window.addEventListener("keydown", key, true)
      window.addEventListener("mousedown", mouse, true)
      window.addEventListener("wheel", wheel, { capture: true, passive: false })
      window.addEventListener("contextmenu", menu, true)
    }, 0)
    return () => {
      window.clearTimeout(start)
      window.removeEventListener("keydown", key, true)
      window.removeEventListener("mousedown", mouse, true)
      window.removeEventListener("wheel", wheel, true)
      window.removeEventListener("contextmenu", menu, true)
    }
  }, [waiting, onDone])
  return (
    <button
      ref={ref}
      type="button"
      disabled={locked}
      title={title}
      aria-label={waiting ? t("runtime.controls.press") : title}
      onClick={() => !waiting && onStart()}
      className={cn(
        "h-7 min-w-8 cursor-pointer rounded-md border border-line px-2 text-secondary text-fg tabular-nums transition-colors duration-150 hover:bg-fill-2 disabled:cursor-default disabled:opacity-45",
        waiting && "border-accent bg-accent/12 text-fg",
      )}
    >
      {waiting ? t("runtime.controls.press") : label}
    </button>
  )
}

/** Resets every key; the first click asks for a second within a few seconds. */
function ResetButton({ disabled, onReset }: { disabled: boolean; onReset(): void }) {
  const t = useT()
  const [armed, setArmed] = useState(false)
  useEffect(() => {
    if (!armed) return
    const off = window.setTimeout(() => setArmed(false), RESET_ARMED_MS)
    return () => window.clearTimeout(off)
  }, [armed])
  return (
    <Button
      size="sm"
      variant={armed ? "danger" : "secondary"}
      disabled={disabled}
      onClick={() => {
        if (!armed) return setArmed(true)
        setArmed(false)
        onReset()
      }}
    >
      {armed ? t("runtime.controls.resetConfirm") : t("runtime.controls.reset")}
    </Button>
  )
}
