// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows: what Direct3D 12 offers on the main graphics card, asked once in the
//! background when the launcher looks at the PC (system.rs `detect`).
//!
//! Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), launcher/src/core/HardwareInfo.cpp
//! (`askUploadHeaps`): the card with the most dedicated memory is the one a game picks on a
//! laptop with two, and a device made on it answers `CheckFeatureSupport`. Every query that
//! fails (no Direct3D 12, an old driver or runtime that doesn't know it) stays unknown.

use ::windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use ::windows::Win32::Graphics::Direct3D12::{
    D3D12CreateDevice, ID3D12Device, D3D12_FEATURE, D3D12_FEATURE_D3D12_OPTIONS16,
    D3D12_FEATURE_D3D12_OPTIONS7, D3D12_FEATURE_DATA_D3D12_OPTIONS16,
    D3D12_FEATURE_DATA_D3D12_OPTIONS7, D3D12_FEATURE_DATA_SHADER_MODEL, D3D12_FEATURE_SHADER_MODEL,
    D3D12_MESH_SHADER_TIER_NOT_SUPPORTED, D3D_SHADER_MODEL,
};
use ::windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
};

/// Shader model 6.9 down to 6.0, as `D3D_SHADER_MODEL` writes them (0x69 is 6.9). A runtime
/// refuses a model newer than it knows, so the query starts high and steps down.
const SHADER_MODELS: std::ops::RangeInclusive<i32> = 0x60..=0x69;
/// A shader model is written `0xMm`: its major version in the high four bits...
const SHADER_MODEL_MAJOR_SHIFT: i32 = 4;
/// ...and its minor version in the low four.
const SHADER_MODEL_MINOR_MASK: i32 = 0xf;

pub(super) fn graphics_features() -> super::GraphicsFeatures {
    let mut out = super::GraphicsFeatures::default();
    let Some(device) = main_device() else {
        return out;
    };
    let mut options7 = D3D12_FEATURE_DATA_D3D12_OPTIONS7::default();
    if check(&device, D3D12_FEATURE_D3D12_OPTIONS7, &mut options7) {
        out.mesh_shaders = Some(options7.MeshShaderTier != D3D12_MESH_SHADER_TIER_NOT_SUPPORTED);
    }
    let mut options16 = D3D12_FEATURE_DATA_D3D12_OPTIONS16::default();
    if check(&device, D3D12_FEATURE_D3D12_OPTIONS16, &mut options16) {
        out.upload_heaps = Some(options16.GPUUploadHeapSupported.as_bool());
    }
    for model in SHADER_MODELS.rev() {
        let mut data = D3D12_FEATURE_DATA_SHADER_MODEL {
            HighestShaderModel: D3D_SHADER_MODEL(model),
        };
        if check(&device, D3D12_FEATURE_SHADER_MODEL, &mut data) {
            let model = data.HighestShaderModel.0;
            out.shader_model = Some(format!(
                "{}.{}",
                model >> SHADER_MODEL_MAJOR_SHIFT,
                model & SHADER_MODEL_MINOR_MASK
            ));
            break;
        }
    }
    out
}

/// A Direct3D 12 device on the hardware card with the most dedicated memory.
fn main_device() -> Option<ID3D12Device> {
    // SAFETY: plain DXGI / D3D12 calls; every interface is reference counted by the crate.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut best: Option<(usize, IDXGIAdapter1)> = None;
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            if best
                .as_ref()
                .is_none_or(|(memory, _)| desc.DedicatedVideoMemory > *memory)
            {
                best = Some((desc.DedicatedVideoMemory, adapter));
            }
        }
        let (_, adapter) = best?;
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device).ok()?;
        device
    }
}

/// `CheckFeatureSupport` into `data`; false when the device or runtime does not answer.
fn check<T>(device: &ID3D12Device, feature: D3D12_FEATURE, data: &mut T) -> bool {
    // SAFETY: `data` is the struct this feature fills, and its size is passed with it.
    unsafe {
        device
            .CheckFeatureSupport(
                feature,
                (data as *mut T).cast(),
                std::mem::size_of::<T>() as u32,
            )
            .is_ok()
    }
}
