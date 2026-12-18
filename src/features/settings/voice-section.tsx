// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, useState } from "react"
import { setSettings } from "@/api/settings"
import type { AudioDevice, VoiceSettings } from "@/api/types/snapshot"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Segmented } from "@/components/ui/segmented"
import { Select } from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useSettings } from "@/state/snapshot"

const ESCAPE = 27
/** N: the default talk key (src-tauri/src/settings/voice.rs). */
const DEFAULT_KEY = 0x4e
const DEFAULT_KEY_NAME = "N"
/** Pressed alone, these do not choose a key. */
const MODIFIERS = [16, 17, 18, 91, 92]
/** Keys whose names are printed on the keyboard. */
const NAMED: Record<number, string> = { 8: "Backspace", 9: "Tab", 13: "Enter", 20: "CapsLock", 32: "Space", 37: "Left", 38: "Up", 39: "Right", 40: "Down", 45: "Insert", 46: "Delete" }
/** Windows' virtual-key codes of the mouse buttons a browser numbers 1 (middle), 2 (right), 3 and 4 (the side buttons); the left button is never the talk key. */
const MOUSE_KEYS: Record<number, number> = { 1: 4, 2: 2, 3: 5, 4: 6 }
/** The longest key name the game takes. */
const MAX_KEY_NAME = 32
const MICROPHONE = { min: 50, max: 150 }
const VOLUME = { min: 0, max: 150 }
/** The select's value for Windows' default device. */
const SYSTEM = "system"

/** A key's name as the window shows it and the game's log writes it. */
function keyName(event: KeyboardEvent): string {
  if (NAMED[event.keyCode]) return NAMED[event.keyCode]
  const key = event.key.length === 1 ? event.key.toUpperCase() : event.key
  return key.slice(0, MAX_KEY_NAME) || String(event.keyCode)
}

/** A device list for a select: Windows' default first, and the chosen one even when it is unplugged. */
function deviceOptions(devices: AudioDevice[], chosen: AudioDevice | null, systemLabel: string) {
  const options = [{ value: SYSTEM, label: systemLabel }, ...devices.map((d) => ({ value: d.id, label: d.name || d.id }))]
  if (chosen && !devices.some((d) => d.id === chosen.id)) options.push({ value: chosen.id, label: chosen.name || chosen.id })
  return options
}

/** A percent slider that saves when it is let go, not on every step. */
function Percent({ value, range, label, onSave }: { value: number; range: { min: number; max: number }; label: string; onSave(value: number): void }) {
  const [draft, setDraft] = useState(value)
  useEffect(() => setDraft(value), [value])
  const save = () => {
    if (draft !== value) onSave(draft)
  }
  return (
    <div className="flex items-center gap-3">
      <input
        type="range"
        min={range.min}
        max={range.max}
        step={5}
        value={draft}
        onChange={(e) => setDraft(Number(e.target.value))}
        onPointerUp={save}
        onKeyUp={save}
        onBlur={save}
        aria-label={label}
        className="w-40 accent-accent"
      />
      <span className="min-w-12 text-right font-mono text-secondary text-fg-2 tabular-nums">{draft}%</span>
    </div>
  )
}

/** Settings › Voice: how the player talks and hears on servers with voice. */
export function VoiceSection() {
  const t = useT()
  const settings = useSettings()
  const voice = settings.voice
  const devices = settings.audio_devices
  const [capturing, setCapturing] = useState(false)
  const save = (change: Partial<VoiceSettings>) => void run(setSettings({ voice: { ...voice, ...change } }))

  // While the talk key waits, the next key or mouse button (not the left one) is the choice; Esc cancels.
  useEffect(() => {
    if (!capturing) return
    const onKey = (event: KeyboardEvent) => {
      if (MODIFIERS.includes(event.keyCode)) return
      event.preventDefault()
      event.stopPropagation()
      setCapturing(false)
      if (event.keyCode !== ESCAPE) save({ key: event.keyCode, key_name: keyName(event) })
    }
    const onMouse = (event: MouseEvent) => {
      const key = MOUSE_KEYS[event.button]
      if (key === undefined) return
      event.preventDefault()
      event.stopPropagation()
      setCapturing(false)
      save({ key, key_name: t("settings.voice.mouse", { number: String(event.button + 1) }) })
    }
    window.addEventListener("keydown", onKey, true)
    window.addEventListener("mousedown", onMouse, true)
    return () => {
      window.removeEventListener("keydown", onKey, true)
      window.removeEventListener("mousedown", onMouse, true)
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [capturing])

  const chooseDevice = (list: AudioDevice[], id: string): AudioDevice | null => (id === SYSTEM ? null : (list.find((d) => d.id === id) ?? null))
  const modes = [
    { value: "push" as const, label: t("settings.voice.push") },
    { value: "open" as const, label: t("settings.voice.open") },
  ]

  return (
    <Group>
      <Row label={t("settings.voice.enabled")} hint={t("settings.voice.enabledHint")}>
        <Switch checked={voice.enabled} onCheckedChange={(enabled) => save({ enabled })} aria-label={t("settings.voice.enabled")} />
      </Row>
      <Row label={t("settings.voice.mode")} hint={t("settings.voice.modeHint")}>
        <Segmented size="sm" label={t("settings.voice.mode")} value={voice.open_microphone ? "open" : "push"} options={modes} onChange={(mode) => save({ open_microphone: mode === "open" })} />
      </Row>
      <Row
        label={t("settings.voice.key")}
        hint={voice.key !== DEFAULT_KEY ? `${t("settings.voice.keyHint")} ${t("settings.voice.keyDefault", { key: DEFAULT_KEY_NAME })}` : t("settings.voice.keyHint")}
      >
        <span className="min-w-14 text-right font-mono text-secondary text-fg-2">{voice.key_name}</span>
        <Button size="sm" variant={capturing ? "primary" : "ghost"} onClick={() => setCapturing(!capturing)}>
          {capturing ? t("settings.voice.press") : t("settings.voice.change")}
        </Button>
        {voice.key !== DEFAULT_KEY && (
          <Button size="sm" variant="ghost" onClick={() => save({ key: DEFAULT_KEY, key_name: DEFAULT_KEY_NAME })}>
            {t("settings.voice.reset")}
          </Button>
        )}
      </Row>
      <Row label={t("settings.voice.input")} hint={t("settings.voice.devicesHint")}>
        <Select
          label={t("settings.voice.input")}
          value={voice.input?.id ?? SYSTEM}
          options={deviceOptions(devices.inputs, voice.input, t("settings.voice.systemDefault"))}
          onChange={(id) => id !== (voice.input?.id ?? SYSTEM) && save({ input: chooseDevice(devices.inputs, id) ?? voice.input })}
        />
      </Row>
      <Row label={t("settings.voice.output")}>
        <Select
          label={t("settings.voice.output")}
          value={voice.output?.id ?? SYSTEM}
          options={deviceOptions(devices.outputs, voice.output, t("settings.voice.systemDefault"))}
          onChange={(id) => id !== (voice.output?.id ?? SYSTEM) && save({ output: chooseDevice(devices.outputs, id) ?? voice.output })}
        />
      </Row>
      <Row label={t("settings.voice.microphone")} hint={t("settings.voice.microphoneHint")}>
        <Percent value={voice.microphone} range={MICROPHONE} label={t("settings.voice.microphone")} onSave={(microphone) => save({ microphone })} />
      </Row>
      <Row label={t("settings.voice.volume")} hint={t("settings.voice.volumeHint")}>
        <Percent value={voice.volume} range={VOLUME} label={t("settings.voice.volume")} onSave={(volume) => save({ volume })} />
      </Row>
      <Row label={t("settings.voice.noiseSuppression")} hint={t("settings.voice.noiseSuppressionHint")}>
        <Switch checked={voice.noise_suppression} onCheckedChange={(noise_suppression) => save({ noise_suppression })} aria-label={t("settings.voice.noiseSuppression")} />
      </Row>
    </Group>
  )
}
