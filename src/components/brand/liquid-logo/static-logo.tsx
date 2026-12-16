// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useId } from "react"
import { cn } from "@/lib/utils"
import { LOGO_PATH } from "./logo-path"

/** The no-WebGL mark: the same outline with a still, quiet version of the liquid. */
export function StaticLogo({ size, className }: { size: number; className?: string }) {
  const id = `liquid-logo-${useId().replace(/:/g, "")}`
  return (
    <svg aria-hidden width={size} height={size} viewBox="0 0 512 512" className={cn("inline-block shrink-0 align-middle", className)}>
      <defs>
        <linearGradient id={`${id}-base`} x1="0.15" y1="0.1" x2="0.85" y2="0.95">
          <stop offset="0" stopColor="#242875" />
          <stop offset="1" stopColor="#10133F" />
        </linearGradient>
        <radialGradient id={`${id}-pink`} cx="0.68" cy="0.64" r="0.42">
          <stop offset="0" stopColor="#FF649F" stopOpacity="0.9" />
          <stop offset="0.55" stopColor="#C52D78" stopOpacity="0.8" />
          <stop offset="1" stopColor="#C52D78" stopOpacity="0" />
        </radialGradient>
        <radialGradient id={`${id}-sheen`} cx="0.3" cy="0.24" r="0.35">
          <stop offset="0" stopColor="#FFFFFF" stopOpacity="0.12" />
          <stop offset="1" stopColor="#FFFFFF" stopOpacity="0" />
        </radialGradient>
      </defs>
      <path d={LOGO_PATH} fill={`url(#${id}-base)`} />
      <path d={LOGO_PATH} fill={`url(#${id}-pink)`} />
      <path d={LOGO_PATH} fill={`url(#${id}-sheen)`} />
    </svg>
  )
}

/** The two waves alone (the outline's subpaths after the disc). */
const WAVES_PATH = LOGO_PATH.split("Z")
  .slice(1)
  .filter(Boolean)
  .map((d) => `${d}Z`)
  .join("")

/** The no-WebGL gloss mark: a still lens with the waves engraved, a window highlight and a rim light. */
export function StaticGloss({ size, className }: { size: number; className?: string }) {
  const id = `liquid-gloss-${useId().replace(/:/g, "")}`
  return (
    <svg aria-hidden width={size} height={size} viewBox="0 0 512 512" className={cn("inline-block shrink-0 align-middle", className)}>
      <defs>
        <radialGradient id={`${id}-base`} cx="0.36" cy="0.3" r="0.8">
          <stop offset="0" stopColor="#3A3FB0" />
          <stop offset="0.55" stopColor="#1A1E5E" />
          <stop offset="1" stopColor="#0A0C2C" />
        </radialGradient>
        <radialGradient id={`${id}-pink`} cx="0.66" cy="0.66" r="0.45">
          <stop offset="0" stopColor="#FF649F" stopOpacity="0.95" />
          <stop offset="0.6" stopColor="#C52D78" stopOpacity="0.8" />
          <stop offset="1" stopColor="#C52D78" stopOpacity="0" />
        </radialGradient>
        <radialGradient id={`${id}-rim`} cx="0.5" cy="0.5" r="0.5">
          <stop offset="0.78" stopColor="#FF649F" stopOpacity="0" />
          <stop offset="0.93" stopColor="#B04CFF" stopOpacity="0.45" />
          <stop offset="1" stopColor="#7FE6FF" stopOpacity="0.85" />
        </radialGradient>
        <linearGradient id={`${id}-rimside`} x1="0.2" y1="0.15" x2="0.85" y2="0.95">
          <stop offset="0.45" stopColor="#fff" stopOpacity="0" />
          <stop offset="1" stopColor="#fff" stopOpacity="1" />
        </linearGradient>
        <mask id={`${id}-rimmask`}>
          <rect width="512" height="512" fill={`url(#${id}-rimside)`} />
        </mask>
        <linearGradient id={`${id}-window`} x1="0.2" y1="0.05" x2="0.45" y2="0.5">
          <stop offset="0" stopColor="#fff" stopOpacity="0.85" />
          <stop offset="1" stopColor="#fff" stopOpacity="0.08" />
        </linearGradient>
      </defs>
      <circle cx="256" cy="256" r="256" fill={`url(#${id}-base)`} />
      <circle cx="256" cy="256" r="256" fill={`url(#${id}-pink)`} />
      <circle cx="256" cy="256" r="256" fill={`url(#${id}-rim)`} mask={`url(#${id}-rimmask)`} />
      {/* The engraving: a lit far wall peeking out below dark glass channels. */}
      <path d={WAVES_PATH} fill="#FF9CC6" opacity="0.85" transform="translate(4 6)" />
      <path d={WAVES_PATH} fill="#06071E" />
      <path d="M86 196 A176 176 0 0 1 250 64 L246 104 A136 136 0 0 0 124 200 Z" fill={`url(#${id}-window)`} />
      <circle cx="176" cy="150" r="13" fill="#fff" />
    </svg>
  )
}
