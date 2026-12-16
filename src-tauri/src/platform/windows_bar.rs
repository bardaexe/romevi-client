// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows: what the in-game bar (ingame_bar.rs) needs of the system: whether the game has
//! the keyboard, a bar window that never takes it, and Ctrl+Shift+H for the whole system.
//! The quit hotkey (quit_hotkey.rs) uses the same registration for its keys.
//! Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), launcher/src/core/NativeWindow.cpp
//! and launcher/src/shell/FloatingBar.cpp.

use std::time::Duration;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowLongPtrW, GetWindowThreadProcessId, MsgWaitForMultipleObjects,
    PeekMessageW, SetWindowLongPtrW, SetWindowPos, ShowWindowAsync, GWL_EXSTYLE, HWND_TOPMOST, MSG,
    PM_NOREMOVE, PM_REMOVE, QS_HOTKEY, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
    WM_HOTKEY, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

/// The id the bar's hot key is registered under on its thread.
const HOTKEY_ID: i32 = 0x5649; // "VI"

/// Whether the window in front belongs to process `pid`, or is `ours` (the bar itself).
pub(crate) fn in_front(pid: u32, ours: isize) -> bool {
    // SAFETY: plain queries; a null window is answered with process 0.
    unsafe {
        let front = GetForegroundWindow();
        if front.is_null() {
            return false;
        }
        if ours != 0 && front as isize == ours {
            return true;
        }
        let mut owner = 0u32;
        GetWindowThreadProcessId(front, &mut owner);
        owner == pid
    }
}

/// Whether the window in front belongs to process `pid` or to a program it started (a
/// wrapper's game).
pub(crate) fn tree_in_front(pid: u32) -> bool {
    // SAFETY: plain queries; a null window is answered with process 0.
    let owner = unsafe {
        let front = GetForegroundWindow();
        if front.is_null() {
            return false;
        }
        let mut owner = 0u32;
        GetWindowThreadProcessId(front, &mut owner);
        owner
    };
    if owner == 0 || owner == std::process::id() {
        return false;
    }
    owner == pid || super::process_tree(pid, &super::windows::process_parents()).contains(&owner)
}

/// Whether the window in front is `hwnd`.
pub(crate) fn is_front(hwnd: isize) -> bool {
    // SAFETY: a plain query.
    hwnd != 0 && unsafe { GetForegroundWindow() } as isize == hwnd
}

/// Makes the window `hwnd` one that a click never activates and Alt+Tab never lists, so
/// the game keeps the keyboard while the player uses the bar.
pub(crate) fn keep_unfocused(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    let hwnd = hwnd as HWND;
    // SAFETY: a live window of this process; only its extended style changes.
    unsafe {
        let extended_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            (extended_style | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize,
        );
    }
}

/// Shows the bar at `place` (left, top, width, height in pixels) over everything, without
/// taking the keyboard from the game. Asynchronous: the window's own thread does it.
pub(crate) fn show_bar(hwnd: isize, place: (i32, i32, i32, i32)) {
    if hwnd == 0 {
        return;
    }
    let (left, top, width, height) = place;
    // SAFETY: a live window of this process; only its place and visibility change.
    unsafe {
        SetWindowPos(
            hwnd as HWND,
            HWND_TOPMOST,
            left,
            top,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS,
        );
    }
}

/// Hides the bar.
pub(crate) fn hide_bar(hwnd: isize) {
    if hwnd != 0 {
        // SAFETY: a live window of this process.
        unsafe { ShowWindowAsync(hwnd as HWND, SW_HIDE) };
    }
}

/// A key combination for the whole system, held by the thread that registered it until
/// dropped there (it is not `Send`). Another program holding the same keys makes
/// `ctrl_shift` and `combo` give None.
pub(crate) struct Hotkey {
    id: i32,
    _thread: std::marker::PhantomData<*const ()>,
}

impl Hotkey {
    /// Ctrl+Shift+`key`: the in-game bar's.
    pub(crate) fn ctrl_shift(key: char) -> Option<Self> {
        Self::register(
            HOTKEY_ID,
            MOD_CONTROL | MOD_SHIFT,
            key.to_ascii_uppercase() as u32,
        )
    }

    /// Any combination of Ctrl, Alt and Shift with the virtual key `key`, under `id` (each
    /// thread has its own ids).
    pub(crate) fn combo(id: i32, ctrl: bool, alt: bool, shift: bool, key: u16) -> Option<Self> {
        let mut mods = 0;
        for (on, m) in [(ctrl, MOD_CONTROL), (alt, MOD_ALT), (shift, MOD_SHIFT)] {
            if on {
                mods |= m;
            }
        }
        Self::register(id, mods, u32::from(key))
    }

    fn register(id: i32, mods: HOT_KEY_MODIFIERS, key: u32) -> Option<Self> {
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        // SAFETY: the first peek gives this thread its message queue, where the key's
        // messages arrive (a null window: the thread's own queue).
        let ok = unsafe {
            PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
            RegisterHotKey(std::ptr::null_mut(), id, mods | MOD_NOREPEAT, key)
        };
        (ok != 0).then_some(Self {
            id,
            _thread: std::marker::PhantomData,
        })
    }

    /// Waits up to `wait` for the keys; true when they were pressed.
    pub(crate) fn pressed(&self, wait: Duration) -> bool {
        let millis = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX);
        let mut pressed = false;
        // SAFETY: waits on this thread's own queue, then takes only its hot key messages.
        unsafe {
            MsgWaitForMultipleObjects(0, std::ptr::null(), 0, millis, QS_HOTKEY);
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(
                &mut msg,
                std::ptr::null_mut(),
                WM_HOTKEY,
                WM_HOTKEY,
                PM_REMOVE,
            ) != 0
            {
                pressed |= msg.wParam == self.id as usize;
            }
        }
        pressed
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        // SAFETY: the registration this thread made.
        unsafe { UnregisterHotKey(std::ptr::null_mut(), self.id) };
    }
}
