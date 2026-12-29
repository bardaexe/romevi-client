// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { beforeAll, describe, expect, it } from "vitest"
import { setLocale, t } from "@/i18n"
import messages from "@/i18n/messages/en/runtimeOptions"
import { layoutOf, NEWER_DEFAULTS, namedOption, namedValue } from "./option-names"
import { lacksNvidia, showsLaunch, showsOption } from "./option-rules"
import { SECTIONED } from "./runtime-data"

const file = (values: Record<string, string>) => new Map(Object.entries(values).map(([key, value]) => [key, { key, value }]))

beforeAll(() => setLocale("en"))

describe("the options of newer builds", () => {
  it("each has a place on the page, and only they have a line or a default", () => {
    const named = Object.keys(messages.labels)
    expect(named.filter((key) => !SECTIONED.has(key))).toEqual([])
    for (const key of [...Object.keys(messages.hints), ...Object.keys(NEWER_DEFAULTS)]) expect(namedOption(t, key), key).not.toBeNull()
  })

  it("write the buttons, colours and units in the window's words", () => {
    expect(namedValue(t, "controller_remap_cross", "circle / B")).toBe("Circle / B")
    expect(namedValue(t, "controller_swipe_up", "d-pad up")).toBe("D-pad up")
    expect(namedValue(t, "controller_remap_l1", "L1 / LB")).toBeNull()
    expect(namedValue(t, "controller_light_bar_color", "amber")).toBe("Amber")
    expect(namedValue(t, "first_person_fov", "90")).toBe("90°")
    expect(namedValue(t, "controller_speaker", "on")).toBe("Controller")
    expect(namedValue(t, "controller_cop_scanner", "on")).toBeNull()
  })

  it("puts every remapped button in its set", () => {
    expect(["controller_remap_cross", "controller_remap_drive_l1", "controller_remap_drone_up", "controller_swipe_up"].map(layoutOf)).toEqual(["foot", "drive", "drone", null])
  })
})

describe("what the page shows", () => {
  it("leaves out what only an NVIDIA card can use on another PC, unless it was changed", () => {
    expect(showsOption({ key: "raw_reflections", value: "default" }, file({}), false)).toBe(false)
    expect(showsOption({ key: "raw_reflections", value: "on" }, file({}), false)).toBe(true)
    expect(showsLaunch({ key: "dlss_preset", value: "default" }, file({}), false)).toBe(false)
    for (const known of [true, null]) expect(showsOption({ key: "raw_reflections", value: "default" }, file({}), known)).toBe(true)
    expect(lacksNvidia("upscaler", false)).toBe(false)
  })

  it("shows one trigger strength: the newer build's, or the launch option of an older one", () => {
    const older = { key: "ds_trigger_strength", value: "default" }
    expect(showsLaunch(older, file({}), true)).toBe(true)
    expect(showsLaunch(older, file({ controller_trigger_strength: "default" }), true)).toBe(false)
    // One chosen before still counts under the newer one's Default, so it stays in view.
    expect(showsLaunch({ ...older, value: "weak" }, file({ controller_trigger_strength: "default" }), true)).toBe(true)
  })

  it("shows the HDR picture only with HDR on, and swipes only while the touchpad takes them", () => {
    const peak = { key: "hdr_peak_brightness", value: "1000" }
    expect(showsOption(peak, file({ hdr: "on" }), true)).toBe(true)
    expect(showsOption(peak, file({ hdr: "default" }), true)).toBe(false)
    const swipe = { key: "controller_swipe_up", value: "default" }
    expect(["default", "swipes", "map", "off"].map((value) => showsOption(swipe, file({ controller_touchpad: value }), true))).toEqual([true, true, false, false])
  })
})
