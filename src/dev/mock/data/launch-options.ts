// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import type { LaunchOption } from "@/lib/types"
import { SWITCH } from "./larp-settings"

/** The launch options the package's features.json lists (as built): key, group, values without "default", what default is, a number. */
export const LAUNCH_OPTIONS: [string, LaunchOption["group"], string[], string | null, { min: number; max: number; decimals?: number; unit?: string }?][] = [
  ["resolution", "display", ["3840x2400", "3840x2160", "2560x1600", "2560x1440", "1920x1200", "1920x1080", "1680x1050", "1664x936", "1280x800", "1280x720"], null],
  ["ultrawide", "display", SWITCH, "off"],
  ["vsync", "display", SWITCH, "off"],
  ["tearing", "display", SWITCH, "on"],
  ["hide_pipeline_banner", "display", SWITCH, "off"],
  ["game_language", "advanced", ["auto", "en-US", "fr-FR", "de-DE", "it-IT", "es-ES", "es-MX", "pt-BR", "pt-PT", "ru-RU", "pl-PL", "ko-KR", "zh-CN", "zh-TW"], "auto"],
  ["dlss_preset", "advanced", ["M", "L", "K", "J", "E", "D", "C", "B", "A"], "K"],
  ["async_compute", "advanced", SWITCH, "on"],
  ["lazy_pipelines", "advanced", SWITCH, "off"],
  ["rendering_threads", "advanced", ["5", "6", "7", "8"], "8"],
  ["mip_bias", "advanced", ["auto", "auto-soft", "off"], "auto", { min: -4, max: 4, decimals: 2 }],
  ["stream_budget", "advanced", [], null, { min: 1, max: 9_999_999, unit: "MB" }],
  ["card_budget", "advanced", [], null, { min: 1, max: 9_999_999, unit: "MB" }],
  ["texture_cache_mb", "advanced", [], null, { min: 1, max: 9_999_999, unit: "MiB" }],
  ["dstorage_cache_gb", "advanced", [], null, { min: 0, max: 9999, unit: "GB" }],
  ["gpu_crash_details", "advanced", SWITCH, "off"],
  ["ds_input", "controller", ["auto", "native", "sdl"], "auto"],
  ["ds_triggers", "controller", SWITCH, "on"],
  ["ds_trigger_strength", "controller", ["strong", "medium", "weak", "off"], "strong"],
  ["ds_lightbar", "controller", ["dynamic", "off", "blue", "red", "amber", "magenta", "white"], "dynamic"],
  ["ds_haptics", "controller", SWITCH, "on"],
]
