// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import type { ReshadePackage } from "@/lib/types"

// ReShade's own list of effect packages (EffectPackages.ini), the first few.
export const RESHADE_PACKAGES: Omit<ReshadePackage, "installed">[] = [
  { name: "Standard effects", description: "A small set of utility effects (DisplayDepth, UIMask, ...)", repository: "https://github.com/crosire/reshade-shaders/tree/slim", required: true, recommended: true },
  { name: "SweetFX by CeeJay.dk", description: "The original SweetFX shader collection (LumaSharpen, SMAA, ...)", repository: "https://github.com/CeeJayDK/SweetFX", required: false, recommended: true },
  { name: "Legacy effects", description: "Effects known from previous ReShade versions (AmbientLight, ...)", repository: "https://github.com/crosire/reshade-shaders/tree/legacy", required: false, recommended: false },
  { name: "OtisFX by Otis_Inf", description: "A set of effects for virtual photographers (Cinematic DOF, ...)", repository: "https://github.com/FransBouma/OtisFX", required: false, recommended: false },
  { name: "FXShaders by luluco250", description: "Various bloom effects, Flashlight, ...", repository: "https://github.com/luluco250/FXShaders", required: false, recommended: false },
]
