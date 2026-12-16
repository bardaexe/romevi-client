// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

/** Colour sums for the themes (src/state/theme.ts): RGB channels 0-255, HSL parts 0-1. */

/** The brightest value of a colour channel. */
const CHANNEL_MAX = 255
/** Alphas are written rounded to thousandths. */
const ALPHA_PRECISION = 1000
/** The hue circle's six sectors (red, yellow, green, cyan, blue, magenta). */
const HUE_SECTORS = 6

export type RGB = [number, number, number]

export const hexRgb = (hex: string): RGB => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as RGB
export const rgbHex = (colour: RGB) => "#" + colour.map((v) => Math.round(Math.min(CHANNEL_MAX, Math.max(0, v))).toString(16).padStart(2, "0")).join("")
export const mix = (from: RGB, to: RGB, amount: number): RGB => [0, 1, 2].map((i) => from[i] + (to[i] - from[i]) * amount) as RGB
export const rgba = (colour: RGB, alpha: number) => `rgb(${colour.map(Math.round).join(" ")} / ${Math.round(alpha * ALPHA_PRECISION) / ALPHA_PRECISION})`

function toHsl([red, green, blue]: RGB): RGB {
  red /= CHANNEL_MAX; green /= CHANNEL_MAX; blue /= CHANNEL_MAX
  const max = Math.max(red, green, blue), min = Math.min(red, green, blue)
  const lightness = (max + min) / 2
  if (max === min) return [0, 0, lightness]
  const chroma = max - min
  const saturation = lightness > 0.5 ? chroma / (2 - max - min) : chroma / (max + min)
  const hue = max === red ? (green - blue) / chroma + (green < blue ? HUE_SECTORS : 0) : max === green ? (blue - red) / chroma + 2 : (red - green) / chroma + 4
  return [hue / HUE_SECTORS, saturation, lightness]
}

function fromHsl([hue, saturation, lightness]: RGB): RGB {
  if (saturation === 0) return [lightness * CHANNEL_MAX, lightness * CHANNEL_MAX, lightness * CHANNEL_MAX]
  const upper = lightness < 0.5 ? lightness * (1 + saturation) : lightness + saturation - lightness * saturation
  const lower = 2 * lightness - upper
  const channel = (position: number) => {
    if (position < 0) position += 1
    if (position > 1) position -= 1
    if (position < 1 / HUE_SECTORS) return lower + (upper - lower) * HUE_SECTORS * position
    if (position < 1 / 2) return upper
    if (position < 2 / 3) return lower + (upper - lower) * (2 / 3 - position) * HUE_SECTORS
    return lower
  }
  return [channel(hue + 1 / 3) * CHANNEL_MAX, channel(hue) * CHANNEL_MAX, channel(hue - 1 / 3) * CHANNEL_MAX]
}

/** The colour with its lightness kept between lowest and highest (0-1). */
export const clampLight = (colour: RGB, lowest: number, highest: number): RGB => {
  const [hue, saturation, lightness] = toHsl(colour)
  return fromHsl([hue, saturation, Math.min(highest, Math.max(lowest, lightness))])
}
