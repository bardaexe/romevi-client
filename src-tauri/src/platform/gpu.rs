// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The graphics card: what it offers, its memory per process, and the per-program GPU
//! choice.

use crate::platform::CommitCharge;
use std::path::Path;

/// What the main graphics card's Direct3D 12 offers that some builds need, asked once when
/// the launcher looks at the PC (`SystemInfo::graphics`). None in a field: not known (no
/// Direct3D 12, an old driver, or not Windows).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub(crate) struct GraphicsFeatures {
    /// Mesh shaders (`D3D12_OPTIONS7` MeshShaderTier above none).
    pub mesh_shaders: Option<bool>,
    /// GPU upload heaps (`D3D12_OPTIONS16`): the game's memory in the card's own memory over
    /// Resizable BAR. Windows 11 24H2 or newer, with Resizable BAR on.
    pub upload_heaps: Option<bool>,
    /// The highest shader model, as "6.6".
    pub shader_model: Option<String>,
    /// The Windows build number (26100 is Windows 11 24H2).
    pub windows_build: Option<u32>,
}

/// The main card's Direct3D 12 features (see `GraphicsFeatures`). Slow (a device is made), so
/// called once, off the window's thread; all unknown on macOS and Linux.
pub(crate) fn graphics_features() -> GraphicsFeatures {
    #[cfg(windows)]
    {
        super::d3d12::graphics_features()
    }
    #[cfg(not(windows))]
    {
        GraphicsFeatures::default()
    }
}

/// The video memory a set of processes holds, from `GPU Process Memory` counter instances
/// (`pid_1234_luid_0x…_phys_0`, bytes): the sum over the instances of `pids`.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn gpu_memory_of(pids: &[u32], instances: &[(String, u64)]) -> Option<u64> {
    let mut found = false;
    let mut total = 0u64;
    for (name, bytes) in instances {
        let pid = name
            .strip_prefix("pid_")
            .and_then(|rest| rest.split('_').next())
            .and_then(|pid| pid.parse::<u32>().ok());
        if pid.is_some_and(|pid| pids.contains(&pid)) {
            found = true;
            total = total.saturating_add(*bytes);
        }
    }
    found.then_some(total)
}

/// Commit pages of `page_bytes` each, as gigabytes to one decimal. None for an empty limit.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn commit_from_pages(
    limit_pages: usize,
    used_pages: usize,
    page_bytes: usize,
) -> Option<CommitCharge> {
    /// Bytes in a gibibyte.
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    /// Tenths in one: gigabytes are rounded to one decimal.
    const TENTHS: f64 = 10.0;
    if limit_pages == 0 || page_bytes == 0 {
        return None;
    }
    let gigabytes =
        |pages: usize| (pages as f64 * page_bytes as f64 / GIB * TENTHS).round() / TENTHS;
    Some(CommitCharge {
        limit_gb: gigabytes(limit_pages),
        used_gb: gigabytes(used_pages),
    })
}

/// On a PC with more than one graphics chip, makes the system run `exe` on the fast one.
/// Windows: sets its per-program graphics choice to High performance (what Settings, System,
/// Display, Graphics writes) when the player has made no choice for it; a laptop otherwise
/// may start a game on the processor's graphics (#381). Elsewhere nothing. Whether it wrote.
pub(crate) fn prefer_high_performance_gpu(exe: &Path) -> Result<bool, String> {
    #[cfg(windows)]
    {
        super::windows::prefer_high_performance_gpu(exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        Ok(false)
    }
}

/// The value to write for a program's Windows graphics choice, given the one it has: `None`
/// when it has a choice already (the player's, or ours from before), else its other settings
/// with `GpuPreference=2;` (High performance) added.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn gpu_preference_with_high_performance(existing: Option<&str>) -> Option<String> {
    let existing = existing.unwrap_or_default().trim();
    if existing
        .split(';')
        .any(|setting| setting.trim().starts_with("GpuPreference="))
    {
        return None;
    }
    let mut value = existing.to_owned();
    if !value.is_empty() && !value.ends_with(';') {
        value.push(';');
    }
    value.push_str("GpuPreference=2;");
    Some(value)
}

#[cfg(test)]
#[test]
fn a_programs_own_graphics_choice_is_kept() {
    assert_eq!(
        gpu_preference_with_high_performance(None).as_deref(),
        Some("GpuPreference=2;")
    );
    assert_eq!(
        gpu_preference_with_high_performance(Some("SwapEffectUpgradeEnable=1;")).as_deref(),
        Some("SwapEffectUpgradeEnable=1;GpuPreference=2;")
    );
    assert_eq!(
        gpu_preference_with_high_performance(Some("AutoHDREnable=1")).as_deref(),
        Some("AutoHDREnable=1;GpuPreference=2;")
    );
    // Power saving, or Let Windows decide, chosen by the player: left as it is.
    assert_eq!(
        gpu_preference_with_high_performance(Some("GpuPreference=1;")),
        None
    );
    assert_eq!(
        gpu_preference_with_high_performance(Some("SwapEffectUpgradeEnable=1;GpuPreference=0;")),
        None
    );
}
