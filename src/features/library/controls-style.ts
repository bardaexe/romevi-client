// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

export type Tone = "amber" | "green" | "pink" | "red" | "grey"
// Plain dots: no glow and no pulse. The button already shows when something is running.
export const DOT: Record<Tone, string> = {
  amber: "bg-warn",
  green: "bg-ok",
  pink: "bg-accent",
  red: "bg-bad",
  grey: "bg-white/45",
}

export const BIG = "h-[54px] w-[220px] rounded-lg text-[17px] font-bold tracking-[0.08em] uppercase"
/** The main action in VIPortLive pink. */
export const BIG_PRIMARY =
  "cursor-pointer bg-accent text-white shadow-[inset_0_1px_0_rgb(255_255_255/0.22),0_10px_30px_-8px_color-mix(in_srgb,var(--color-accent)_70%,transparent)] transition-[background-color,transform,opacity] duration-150 hover:bg-accent-hover active:translate-y-px disabled:cursor-default disabled:opacity-55 disabled:hover:bg-accent disabled:active:translate-y-0"
