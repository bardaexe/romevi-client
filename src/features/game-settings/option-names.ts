// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// How the window names the settings.ini options newer builds have, and their values. Which of
// them a build has, its own file says; an older build's has none of these.

import type { useT } from "@/i18n"
import messages from "@/i18n/messages/en/runtimeOptions"

type T = ReturnType<typeof useT>
type OptionKey = keyof typeof messages.labels
type HintKey = keyof typeof messages.hints
type ValueWord = keyof typeof messages.values
type ButtonName = keyof typeof messages.buttons

const isNamed = (key: string): key is OptionKey => key in messages.labels
const hasHint = (key: string): key is HintKey => key in messages.hints

/** The option's name and line in the window's words; null for an option this file does not name. */
export function namedOption(t: T, key: string): { label: string; hint: string | undefined } | null {
  if (!isNamed(key)) return null
  return { label: t(`runtimeOptions.labels.${key}`), hint: hasHint(key) ? t(`runtimeOptions.hints.${key}`) : undefined }
}

/** Values that are words, by the message that names them. */
const WORDS: Record<string, ValueWord> = {
  sharp: "sharp",
  soft: "soft",
  always: "always",
  "top-left": "topLeft",
  "top-right": "topRight",
  "bottom-left": "bottomLeft",
  "bottom-right": "bottomRight",
  linear: "linear",
  quadratic: "quadratic",
  max: "max",
  green: "green",
  purple: "purple",
  map: "map",
  swipes: "swipes",
  "map and swipes": "mapAndSwipes",
  both: "controllerAndPc",
  "controller speaker": "speakerToPc",
  "match trigger strength": "likeTriggerStrength",
  "light bar color": "likeLightBar",
}

/** A controller's buttons, by the name the file has for each before any " / " and Xbox name. */
const BUTTONS: Record<string, ButtonName> = {
  cross: "cross",
  circle: "circle",
  square: "square",
  triangle: "triangle",
  "d-pad up": "dpadUp",
  "d-pad down": "dpadDown",
  "d-pad left": "dpadLeft",
  "d-pad right": "dpadRight",
  options: "options",
  "touchpad click": "touchpadClick",
}

/** Colours, whose names the launch options' light bar has already. */
const COLOURS = ["blue", "red", "amber", "magenta", "white"] as const

/** Options in degrees. */
const DEGREES = new Set(["first_person_fov"])
/** Options in nits. */
const NITS = new Set(["hdr_peak_brightness", "hdr_paper_white"])

/** A button of the file ("cross / A", "L1 / LB") as the window writes it; null when it is none. */
function buttonLabel(t: T, value: string): string | null {
  const [name, ...xbox] = value.split(" / ")
  const known = BUTTONS[name.toLowerCase()]
  if (!known) return null
  return [t(`runtimeOptions.buttons.${known}`), ...xbox].join(" / ")
}

/** A value of an option in the window's words; null for one this file does not name. */
export function namedValue(t: T, key: string, value: string): string | null {
  const lower = value.toLowerCase()
  if (key === "controller_speaker" && lower === "on") return t("runtimeOptions.values.controllerOnly")
  if (lower === "auto") return t("runtime.launch.auto")
  if (lower === "usb") return "USB" // i18n-ignore: product name
  if (lower === "bluetooth") return "Bluetooth" // i18n-ignore: product name
  const word = WORDS[lower]
  if (word) return t(`runtimeOptions.values.${word}`)
  const colour = COLOURS.find((name) => name === lower)
  if (colour) return t(`runtime.launch.values.${colour}`)
  if (DEGREES.has(key)) return `${value}°`
  if (NITS.has(key)) return `${value} nits` // i18n-ignore: a unit
  return buttonLabel(t, value)
}

/** What Default gives where newer builds' own documentation says it. */
export const NEWER_DEFAULTS: Record<string, string> = {
  hdr_peak_brightness: "1000",
  hdr_brightness: "50",
  hdr_black_level: "50",
  hdr_paper_white: "150",
  frame_pacing: "on",
  panel_scale: "100%",
  panel_position: "top-left",
  overlay_opacity: "80%",
  perf_alerts: "auto",
  raw_reflections: "off",
  texture_sharpness: "sharp",
  anisotropic_filtering: "on",
  full_reflections: "off",
  color_filter: "0%",
  left_stick_sensitivity: "100%",
  left_stick_curve: "linear",
  right_stick_sensitivity: "100%",
  right_stick_curve: "linear",
  controller_connection: "auto",
  controller_vibration_strength: "10",
  controller_haptics_boost: "off",
  controller_trigger_strength: "10",
  controller_trigger_aim: "match trigger strength",
  controller_trigger_shoot: "match trigger strength",
  controller_trigger_brake: "match trigger strength",
  controller_trigger_gas: "match trigger strength",
  controller_trigger_stiffness: "off",
  controller_light_bar: "on",
  controller_light_bar_jason: "light bar color",
  controller_light_bar_lucia: "light bar color",
  controller_wanted_stars: "off",
  controller_speaker: "on",
  controller_speaker_volume: "10",
  controller_speaker_phone: "on",
  controller_cop_scanner: "on",
  controller_mute_button: "off",
  controller_touchpad: "map and swipes",
  controller_touchpad_sensitivity: "5",
  controller_touchpad_invert: "off",
  controller_swipe_up: "d-pad up",
  controller_swipe_down: "d-pad down",
  controller_swipe_left: "d-pad left",
  controller_swipe_right: "d-pad right",
  controller_swipe_up_hold: "off",
  controller_swipe_down_hold: "off",
  controller_swipe_left_hold: "off",
  controller_swipe_right_hold: "off",
  controller_edge_left_paddle: "off",
  controller_edge_right_paddle: "off",
  controller_edge_left_fn: "off",
  controller_edge_right_fn: "off",
}

/** What the player does while a set of buttons counts. */
export const LAYOUTS = ["foot", "drive", "boat", "fly", "drone"] as const
export type Layout = (typeof LAYOUTS)[number]

const REMAP = "controller_remap_"

/** The set of buttons a remap option is in; null for any other option. */
export function layoutOf(key: string): Layout | null {
  if (!key.startsWith(REMAP)) return null
  const rest = key.slice(REMAP.length)
  return LAYOUTS.find((layout) => rest.startsWith(`${layout}_`)) ?? "foot"
}
