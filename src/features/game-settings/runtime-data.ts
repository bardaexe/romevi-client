// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import runtimeMessages from "@/i18n/messages/en/runtime"

type PictureKey = keyof typeof runtimeMessages.picture
type UntestedKey = keyof typeof runtimeMessages.untestedOptions
type ValueWord = keyof typeof runtimeMessages.values

export const isPicture = (key: string): key is PictureKey => key in runtimeMessages.picture
export const isUntested = (key: string): key is UntestedKey => key in runtimeMessages.untestedOptions

/**
 * The [picture] options in three groups, in the order the page shows them: larp's, and those
 * only ROME VI's runtime (VODKA) has. A [picture] option the file documents that no group
 * names goes under Other, by the file's own name for it.
 */
export const GROUPS: { id: "upscaling" | "picture" | "display"; keys: PictureKey[] }[] = [
  {
    id: "upscaling",
    keys: ["resolution", "upscaler", "upscaler_mode", "upscaler_sharpening", "upscaler_sharpener", "ray_reconstruction", "frame_generation", "frame_generator", "reflex"],
  },
  {
    id: "picture",
    keys: ["hdr", "exposure", "gamma", "taa", "scaling_mode", "motion_blur", "motion_blur_limit", "motion_blur_scale", "sync_interval", "depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"],
  },
  { id: "display", keys: ["display_mode", "frame_rate", "perf_overlay", "texture_detail", "draw_scale", "nvapi_cvv", "hud_placement", "hud_scale", "first_person"] },
]

/**
 * A ROME VI build's Game settings, in sub-sections: each a list of groups of rows, by key. A key
 * is a settings.ini option, a launch option (options.ini) or one of the build's own rows
 * ("console", "skip_intro"); one the build does not have is left out, and so is a group or
 * sub-section left empty. "resolution" is the launch option where the package takes one.
 */
export type SectionId = "display" | "upscaling" | "quality" | "effects" | "controls" | "controller" | "shaders" | "advanced"
export type SectionGroup = {
  group?: "overlay" | "extra"
  /** A group of the Controller sub-section, named in runtimeOptions. */
  controller?: "sticks" | "dualsense" | "lights" | "touchpad"
  /** Rare options, behind a row that unfolds them. */
  folded?: boolean
  keys: string[]
}
export const SECTIONS: { id: SectionId; groups: SectionGroup[] }[] = [
  {
    id: "display",
    groups: [
      { keys: ["console", "display_mode", "resolution", "ultrawide", "hdr", "hdr_peak_brightness", "hdr_brightness", "hdr_black_level", "hdr_paper_white", "frame_rate", "frame_pacing", "vsync", "tearing", "gamma", "exposure", "hud_placement", "hud_scale"] },
      { group: "overlay", keys: ["perf_overlay", "panel_scale", "panel_position", "overlay_opacity", "perf_alerts", "hide_pipeline_banner"] },
    ],
  },
  { id: "upscaling", groups: [{ keys: ["upscaler", "upscaler_mode", "upscaler_sharpening", "ray_reconstruction", "raw_reflections", "frame_generation", "frame_generator", "reflex"] }] },
  { id: "quality", groups: [{ keys: ["texture_detail", "texture_sharpness", "anisotropic_filtering", "full_reflections", "draw_scale", "motion_blur"] }] },
  { id: "effects", groups: [{ keys: ["first_person", "first_person_fov", "color_filter", "depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"] }] },
  { id: "controls", groups: [] },
  {
    id: "controller",
    groups: [
      { controller: "sticks", keys: ["left_stick_sensitivity", "left_stick_curve", "right_stick_sensitivity", "right_stick_curve"] },
      {
        controller: "dualsense",
        keys: [
          "controller_connection", "ds_input", "controller_vibration_strength", "controller_haptics_boost", "ds_haptics", "controller_trigger_strength",
          "ds_triggers", "ds_trigger_strength",
        ],
      },
      {
        controller: "lights",
        keys: [
          "controller_light_bar", "controller_light_bar_color", "controller_light_bar_jason", "controller_light_bar_lucia", "ds_lightbar", "controller_wanted_stars",
          "controller_speaker", "controller_speaker_volume", "controller_speaker_phone", "controller_cop_scanner", "controller_mute_button",
        ],
      },
      { controller: "touchpad", keys: ["controller_touchpad", "controller_touchpad_sensitivity", "controller_touchpad_invert"] },
      {
        folded: true,
        keys: [
          "controller_trigger_aim", "controller_trigger_shoot", "controller_trigger_brake", "controller_trigger_gas", "controller_trigger_stiffness",
          "controller_swipe_up", "controller_swipe_up_hold", "controller_swipe_down", "controller_swipe_down_hold", "controller_swipe_left",
          "controller_swipe_left_hold", "controller_swipe_right", "controller_swipe_right_hold", "controller_edge_left_paddle", "controller_edge_right_paddle",
          "controller_edge_left_fn", "controller_edge_right_fn",
        ],
      },
    ],
  },
  { id: "shaders", groups: [] },
  {
    id: "advanced",
    groups: [
      {
        keys: [
          "game_language", "skip_intro", "dlss_preset", "upscaler_sharpener", "scaling_mode", "taa", "motion_blur_limit", "motion_blur_scale", "sync_interval",
          "async_compute", "lazy_pipelines", "rendering_threads", "mip_bias", "stream_budget", "card_budget", "texture_cache_mb", "dstorage_cache_gb",
          "gpu_crash_details", "nvapi_cvv",
        ],
      },
    ],
  },
]
export const SECTIONED = new Set(SECTIONS.flatMap((s) => s.groups.flatMap((g) => g.keys)))

/** The sub-section each build showed last, while the window is open. */
export const lastSection = new Map<string, SectionId>()

/** The performance overlay's modes, as a segmented control: Default is Off. */
export const OVERLAY_MODES = ["off", "simple", "advanced"] as const
export const GROUPED = new Set<string>(GROUPS.flatMap((g) => g.keys))

/**
 * What Default gives where larp names it: its own options' defaults (larp-game's
 * `Target::layer_default`) and the game's values larp's notes give. The upscaler and the frame
 * generator are DLSS where the card has it, else FSR, which their hints say.
 */
export const DEFAULTS: Partial<Record<PictureKey, string>> = {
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
export const WORDS: Record<string, ValueWord> = {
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
  borderless: "borderless",
  windowed: "windowed",
  simple: "simple",
  advanced: "advanced",
}

/** Upscalers and frame generators: product names, the same in every language. */
export const PRODUCTS: Record<string, string> = {
  dlss: "DLSS", // i18n-ignore: product name
  fsr: "FSR", // i18n-ignore: product name
  dittosr: "DittoSR", // i18n-ignore: product name
  ditto: "DittoSR", // i18n-ignore: product name
  mvfg: "MVFG", // i18n-ignore: product name
  xess: "XeSS", // i18n-ignore: product name
  rcas: "RCAS", // i18n-ignore: product name
  cas: "CAS", // i18n-ignore: product name
  nis: "NIS", // i18n-ignore: product name
}
