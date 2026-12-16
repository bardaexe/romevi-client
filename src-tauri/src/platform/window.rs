// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The in-game bar's window helpers (stubs outside Windows) and the primary screen.

#[cfg(not(windows))]
pub(crate) fn in_front(_pid: u32, _ours: isize) -> bool {
    false
}

#[cfg(not(windows))]
pub(crate) fn is_front(_hwnd: isize) -> bool {
    false
}

/// The quit hotkey (quit_hotkey.rs): Windows only.
#[cfg(not(windows))]
pub(crate) fn tree_in_front(_pid: u32) -> bool {
    false
}

#[cfg(not(windows))]
pub(crate) fn keep_unfocused(_hwnd: isize) {}

#[cfg(not(windows))]
pub(crate) fn show_bar(_hwnd: isize, _place: (i32, i32, i32, i32)) {}

#[cfg(not(windows))]
pub(crate) fn hide_bar(_hwnd: isize) {}

#[cfg(not(windows))]
pub(crate) struct Hotkey;

#[cfg(not(windows))]
impl Hotkey {
    pub(crate) fn ctrl_shift(_key: char) -> Option<Self> {
        None
    }

    pub(crate) fn combo(
        _id: i32,
        _ctrl: bool,
        _alt: bool,
        _shift: bool,
        _key: u16,
    ) -> Option<Self> {
        None
    }

    pub(crate) fn pressed(&self, wait: std::time::Duration) -> bool {
        std::thread::sleep(wait);
        false
    }
}

/// The main display's size in pixels, when the system says. Windows only for now; elsewhere
/// a "fit the screen" output falls back to 1080p.
pub(crate) fn primary_screen() -> Option<(u32, u32)> {
    #[cfg(windows)]
    {
        super::windows::primary_screen()
    }
    #[cfg(not(windows))]
    {
        None
    }
}
