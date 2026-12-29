// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Which of a build's options its Game settings page shows: what the build does not have, what this
// PC cannot use, and what another option replaced or switches off, stays away.

import type { LaunchOption, RuntimeOption } from "@/lib/types"

type Value = { key: string; value: string }

const isDefault = (option: Pick<Value, "value">) => option.value.toLowerCase() === "default"

/** Options only an NVIDIA card can use. */
const NVIDIA_ONLY = new Set(["ray_reconstruction", "raw_reflections", "reflex", "dlss_preset"])

/** Launch options a settings.ini option of newer builds took over (launch option: that option). */
const REPLACED: Record<string, string> = {
  ds_triggers: "controller_trigger_strength",
  ds_trigger_strength: "controller_trigger_strength",
  ds_lightbar: "controller_light_bar_color",
}

/** The HDR picture's options, which count only while HDR is on. */
const HDR_ONLY = new Set(["hdr_peak_brightness", "hdr_brightness", "hdr_black_level", "hdr_paper_white"])

/** The start of every swipe option's key. */
const SWIPE = "controller_swipe_"

/** Whether an option needs an NVIDIA card and this PC has none; `nvidia` null: not known yet. */
export const lacksNvidia = (key: string, nvidia: boolean | null) => nvidia === false && NVIDIA_ONLY.has(key)

/**
 * Whether a launch option shows. One a newer option replaced, or one for a card this PC does not
 * have, goes, unless it was changed: its value still counts, so the player must see it.
 */
export function showsLaunch(option: Pick<LaunchOption, "key" | "value">, file: ReadonlyMap<string, Value>, nvidia: boolean | null): boolean {
  const replaced = option.key in REPLACED && file.has(REPLACED[option.key])
  return !isDefault(option) || !(replaced || lacksNvidia(option.key, nvidia))
}

/** Whether a settings.ini option shows, beside the build's others. */
export function showsOption(option: Pick<RuntimeOption, "key" | "value">, file: ReadonlyMap<string, Value>, nvidia: boolean | null): boolean {
  if (HDR_ONLY.has(option.key)) return file.get("hdr")?.value.toLowerCase() === "on"
  if (option.key.startsWith(SWIPE)) return !["off", "map"].includes(file.get("controller_touchpad")?.value.toLowerCase() ?? "")
  return !isDefault(option) || !lacksNvidia(option.key, nvidia)
}
