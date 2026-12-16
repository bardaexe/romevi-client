// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// A ROME VI build's runtimes as client_runtimes.rs lists them: name, label, version, required, NVIDIA only.
export const MOCK_RUNTIMES: [string, string, string, boolean, boolean][] = [
  ["D3D12", "Microsoft Direct3D 12 Agility SDK", "1.620.2", true, false],
  ["DLSS", "NVIDIA DLSS", "310.9.16", true, true],
  ["Streamline", "NVIDIA Streamline", "2.14.16", true, true],
  ["FSR", "AMD FidelityFX SDK", "2.4.0", true, false],
  ["XeSS", "Intel XeSS SDK", "3.0.2", true, false],
  ["SDL3", "SDL3", "3.4.20", true, false],
  ["DLSSRR", "NVIDIA DLSS Ray Reconstruction", "310.9.16", false, true],
]
