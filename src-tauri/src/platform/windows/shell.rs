// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Windows desktop: links, the primary screen, the console, the registry.

/// Opens a web link in the default browser with ShellExecuteExW, the way the shell opens one.
/// `explorer.exe <link>` took a link it could not read as one (a long one, say) for a folder
/// and opened Documents (issue #104). The call runs on its own thread, set up for COM as
/// ShellExecute asks, and waits for the answer. `SEE_MASK_NOASYNC`: the thread ends (and
/// COM with it) right after the call, so a browser reached through DDE or a COM handler
/// (`ddeexec`, `DelegateExecute`) must be started before it returns, or the shell drops the
/// request and nothing opens. The browser may also come to the front: the launcher is the
/// foreground window when the player clicks.
pub(crate) fn open_url(url: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, SW_SHOWNORMAL};
    const ASFW_ANY: u32 = u32::MAX;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, file) = (wide("open"), wide(url));
    std::thread::spawn(move || {
        // SAFETY: both strings are NUL-terminated and outlive the call; the info struct is
        // zeroed and sized as the API asks; COM is set up and torn down on this thread alone.
        unsafe {
            let com = CoInitializeEx(
                std::ptr::null(),
                (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            );
            AllowSetForegroundWindow(ASFW_ANY);
            let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
            info.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
            info.lpVerb = verb.as_ptr();
            info.lpFile = file.as_ptr();
            info.nShow = SW_SHOWNORMAL;
            let opened = ShellExecuteExW(&mut info) != 0;
            let code = info.hInstApp as isize;
            if com >= 0 {
                CoUninitialize();
            }
            if opened {
                Ok(())
            } else {
                Err(format!(
                    "ShellExecuteEx error {code} ({})",
                    std::io::Error::last_os_error()
                ))
            }
        }
    })
    .join()
    .unwrap_or_else(|_| Err("ShellExecute stopped".to_string()))
}

/// The main display's size in real pixels. Read from its display mode, which does not depend on
/// whether this process is DPI aware: the window is, but `--fix` runs without one, and there
/// `GetSystemMetrics` would give a scaled size (2560x1440 for a 4K screen at 150%).
pub(crate) fn primary_screen() -> Option<(u32, u32)> {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS,
    };
    // SAFETY: DEVMODEW is plain data; dmSize tells the call which version of it is passed, and a
    // null device name means the display the system calls primary.
    let mode = unsafe {
        let mut mode: DEVMODEW = std::mem::zeroed();
        mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        (EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut mode) != 0)
            .then_some(mode)
    }?;
    let (width, height) = (mode.dmPelsWidth, mode.dmPelsHeight);
    (width > 0 && height > 0).then_some((width, height))
}

/// The command line (cli.rs): the release build is a GUI-subsystem program, so a terminal that
/// starts it gives it no stdout. Attaches to the parent's console and points the missing
/// standard handles at it. Handles that go somewhere already (the agent tool's pipe, a file,
/// the debug build's own console) are left alone.
pub(crate) fn attach_console() {
    use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, GetFileType, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_UNKNOWN,
        OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Console::{
        AttachConsole, GetStdHandle, SetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE,
        STD_HANDLE, STD_OUTPUT_HANDLE,
    };
    // SAFETY: plain Win32 calls on this process's own standard handles.
    let missing = |id: STD_HANDLE| unsafe {
        let handle = GetStdHandle(id);
        handle.is_null()
            || handle == INVALID_HANDLE_VALUE
            || GetFileType(handle) == FILE_TYPE_UNKNOWN
    };
    let ids = [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];
    if !ids.iter().any(|&id| missing(id)) {
        return;
    }
    // SAFETY: as above; a process without a parent console just gets 0 back.
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } == 0 {
        return;
    }
    let name: Vec<u16> = "CONOUT$".encode_utf16().chain([0]).collect();
    // SAFETY: `name` is a NUL-terminated wide string that outlives the call.
    let console = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if console == INVALID_HANDLE_VALUE {
        return;
    }
    for id in ids {
        if missing(id) {
            // SAFETY: `console` is a valid handle this process keeps open until it exits.
            unsafe { SetStdHandle(id, console) };
        }
    }
}

/// See `platform::registry_string`: RegGetValueW on the current user's hive or the machine's,
/// string values only (an expandable one comes back expanded).
pub(crate) fn registry_string(machine: bool, key: &str, value: Option<&str>) -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    /// The longest registry value read, in UTF-16 units.
    const MAX_VALUE_UNITS: usize = 1024;
    /// Bytes in a UTF-16 unit, as the registry counts a value's size.
    const UTF16_UNIT_BYTES: usize = 2;
    let hive = if machine {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    };
    let subkey = wide(key);
    let name = value.map(wide);
    let name_ptr = name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr());
    let mut buffer = vec![0u16; MAX_VALUE_UNITS];
    let mut bytes = (buffer.len() * UTF16_UNIT_BYTES) as u32;
    // SAFETY: the key and value names are NUL-terminated and outlive the call; the buffer is
    // `bytes` long and RegGetValueW writes no more than that.
    let read = unsafe {
        RegGetValueW(
            hive,
            subkey.as_ptr(),
            name_ptr,
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if read != 0 {
        return None;
    }
    let units = &buffer[..(bytes as usize / UTF16_UNIT_BYTES).min(buffer.len())];
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    Some(String::from_utf16_lossy(&units[..end]))
}
