// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The per-program GPU choice in the registry.

use std::path::Path;

/// Windows' per-program graphics choice (Settings, System, Display, Graphics): one string
/// value per program path under this key.
const GPU_PREFERENCES: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";

/// The longest graphics preference read, in UTF-16 units.
const MAX_PREFERENCE_UNITS: usize = 512;

/// Bytes in a UTF-16 unit, as the registry counts a value's size.
const UTF16_UNIT_BYTES: usize = 2;

/// Windows' `ERROR_MORE_DATA`: the value is longer than the buffer.
const ERROR_MORE_DATA: u32 = 234;

/// Sets Windows' graphics choice for `exe` to High performance when it has none yet
/// (`crate::platform::gpu_preference_with_high_performance`). Whether it wrote one.
pub(crate) fn prefer_high_performance_gpu(exe: &Path) -> Result<bool, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let subkey = wide(std::ffi::OsStr::new(GPU_PREFERENCES));
    let name = wide(exe.as_os_str());
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: every pointer is a live, NUL-terminated buffer or a valid out-pointer, and the
    // key opened here is closed before returning.
    unsafe {
        let opened = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if opened != 0 {
            return Err(format!(
                "the graphics settings key could not be opened (error {opened})"
            ));
        }
        let mut kind = 0u32;
        let mut buffer = vec![0u16; MAX_PREFERENCE_UNITS];
        let mut bytes = (buffer.len() * UTF16_UNIT_BYTES) as u32;
        let read = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            &mut kind,
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        );
        let existing = (read == 0 && kind == REG_SZ).then(|| {
            let units = &buffer[..(bytes as usize / UTF16_UNIT_BYTES).min(buffer.len())];
            let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
            String::from_utf16_lossy(&units[..end])
        });
        // A value of another type, or one too long to read, is the player's: left alone.
        let leave = (read == 0 && existing.is_none()) || read == ERROR_MORE_DATA;
        let written = match (!leave)
            .then(|| crate::platform::gpu_preference_with_high_performance(existing.as_deref()))
            .flatten()
        {
            None => Ok(false),
            Some(value) => {
                let data = wide(std::ffi::OsStr::new(&value));
                let set = RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    data.as_ptr().cast(),
                    (data.len() * UTF16_UNIT_BYTES) as u32,
                );
                if set == 0 {
                    Ok(true)
                } else {
                    Err(format!(
                        "the graphics setting could not be written (error {set})"
                    ))
                }
            }
        };
        RegCloseKey(key);
        written
    }
}
