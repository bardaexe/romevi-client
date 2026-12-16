// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! Borderless fullscreen for a game's window: the projects open a normal
//! window with a title bar; once it shows, its frame goes and it covers its
//! whole monitor. Done again for a minute in case the game remakes it.

#[cfg(windows)]
pub fn keep_borderless(pid: u32) {
    /// How long the window is kept borderless once it was made so, in seconds.
    const KEEP_AFTER_DONE_SECS: u64 = 60;
    /// How long the window is waited for before it first shows, in seconds.
    const WAIT_FOR_WINDOW_SECS: u64 = 600;
    /// The wait between two looks at the window once it was made borderless, in milliseconds.
    const CHECK_AFTER_DONE_MS: u64 = 2000;
    /// The wait between two looks for the window before it shows, in milliseconds.
    const CHECK_BEFORE_MS: u64 = 400;
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let mut done_once = false;
        while started.elapsed()
            < std::time::Duration::from_secs(if done_once {
                KEEP_AFTER_DONE_SECS
            } else {
                WAIT_FOR_WINDOW_SECS
            })
        {
            if let Some(hwnd) = find_window(pid) {
                if !is_borderless(hwnd) {
                    make_borderless(hwnd);
                    done_once = true;
                }
            } else if done_once {
                // The window went: the game ended.
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(if done_once {
                CHECK_AFTER_DONE_MS
            } else {
                CHECK_BEFORE_MS
            }));
        }
    });
}

#[cfg(not(windows))]
pub fn keep_borderless(_pid: u32) {}

/// Whether process `pid` shows its window yet: `None` before it does, else whether
/// that window is borderless (it covers its monitor). Always `None` where it cannot be told.
#[cfg(windows)]
pub fn game_window(pid: u32) -> Option<bool> {
    find_window(pid).map(is_borderless)
}

#[cfg(not(windows))]
pub fn game_window(_pid: u32) -> Option<bool> {
    None
}

/// Where process `pid`'s window is on the screen, in pixels: left, top, width, height.
/// `None` before it shows, and always where it cannot be told.
#[cfg(windows)]
pub fn game_rect(pid: u32) -> Option<(i32, i32, i32, i32)> {
    let hwnd = find_window(pid)?;
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: a live window handle and an out pointer.
    (unsafe { GetWindowRect(hwnd, &mut rect) } != 0).then_some((
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
    ))
}

/// Gives the keyboard back to process `pid`'s window (the in-game bar must never keep it).
#[cfg(windows)]
pub fn focus_game(pid: u32) {
    if let Some(hwnd) = find_window(pid) {
        // SAFETY: a live window handle; the call only asks for it to come to the front.
        unsafe { SetForegroundWindow(hwnd) };
    }
}

#[cfg(not(windows))]
pub fn focus_game(_pid: u32) {}

#[cfg(not(windows))]
pub fn game_rect(_pid: u32) -> Option<(i32, i32, i32, i32)> {
    None
}

#[cfg(windows)]
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

/// The biggest visible top-level window of process `pid`.
#[cfg(windows)]
fn find_window(pid: u32) -> Option<HWND> {
    /// The smallest window taken for the game's, as a side of a square, in pixels: smaller ones
    /// are splash or helper windows.
    const MIN_WINDOW_SIDE: i64 = 200;
    struct Search {
        pid: u32,
        best: HWND,
        area: i64,
    }
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the `Search` below, alive during the enumeration.
        let search = unsafe { &mut *(data as *mut Search) };
        let mut owner = 0u32;
        // SAFETY: a window handle from the enumeration.
        unsafe { GetWindowThreadProcessId(hwnd, &mut owner) };
        if owner == search.pid && unsafe { IsWindowVisible(hwnd) } != 0 {
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            // SAFETY: as above, and an out pointer.
            unsafe { GetWindowRect(hwnd, &mut rect) };
            let area = i64::from(rect.right - rect.left) * i64::from(rect.bottom - rect.top);
            if area > search.area {
                search.area = area;
                search.best = hwnd;
            }
        }
        1
    }
    let mut search = Search {
        pid,
        best: std::ptr::null_mut(),
        area: 0,
    };
    // SAFETY: the callback reads `search` only during this call.
    unsafe { EnumWindows(Some(each), &mut search as *mut Search as LPARAM) };
    (!search.best.is_null() && search.area > MIN_WINDOW_SIDE * MIN_WINDOW_SIDE)
        .then_some(search.best)
}

#[cfg(windows)]
fn is_borderless(hwnd: HWND) -> bool {
    // SAFETY: a live window handle.
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
    style & WS_CAPTION == 0
}

#[cfg(windows)]
fn make_borderless(hwnd: HWND) {
    // SAFETY: a live window of the game's; only its frame and place change.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let frame = WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU;
        SetWindowLongPtrW(
            hwnd,
            GWL_STYLE,
            ((style & !frame) | WS_POPUP | WS_VISIBLE) as isize,
        );
        let extended_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let edges = WS_EX_DLGMODALFRAME | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE | WS_EX_WINDOWEDGE;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (extended_style & !edges) as isize);
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            let bounds = info.rcMonitor;
            SetWindowPos(
                hwnd,
                HWND_TOP,
                bounds.left,
                bounds.top,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
        }
        SetForegroundWindow(hwnd);
    }
}
