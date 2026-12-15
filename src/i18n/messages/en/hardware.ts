// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

// Graphics features a build needs (src/lib/hardware.ts): the row on a project's Overview
// and the reason it gives. Resizable BAR, GeForce, Radeon and Arc are names, kept as they are.
export default {
  label: "Graphics features",
  value: {
    ready: "Ready",
    missing: "Missing",
  },
  ready: "Has the graphics features this build needs",
  unknown: "Not read on this PC",
  headline: "This PC lacks a graphics feature this build needs",
  /** Why a build can't have what it needs, by `Missing` in src/lib/hardware.ts. */
  need: {
    mesh: "Needs a newer graphics card: GeForce GTX 16 or RTX, Radeon RX 6000, Intel Arc, or later",
    driver: "Needs a newer graphics driver",
    rebarCard: "Needs a GeForce RTX 30 or newer card, for Resizable BAR",
    windows: "Needs Windows 11 24H2 and Resizable BAR",
    rebar: "Needs Resizable BAR, turned on in the PC's BIOS",
  },
} as const
