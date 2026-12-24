// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Who gets the processor first while a game runtime prepares its shaders on every core.

use std::os::windows::process::CommandExt;
use std::process::Command;

use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, SetPriorityClass, SetThreadPriority,
    ABOVE_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW, THREAD_PRIORITY_ABOVE_NORMAL,
    THREAD_PRIORITY_LOWEST,
};

/// See `platform::hide_window_and_hurry`.
pub(crate) fn hide_window_and_hurry(command: &mut Command) {
    command.creation_flags(CREATE_NO_WINDOW | ABOVE_NORMAL_PRIORITY_CLASS);
}

/// See `platform::hurry_program`.
pub(crate) fn hurry_program() {
    // SAFETY: the handle is this process's own, which is never closed.
    unsafe { SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS) };
}

/// See `platform::hurry_thread`.
pub(crate) fn hurry_thread() {
    // SAFETY: the handle is this thread's own, which is never closed.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
}

/// See `platform::let_others_first`.
pub(crate) fn let_others_first() {
    // SAFETY: as in `hurry_thread`.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::io::AsRawHandle;
    use std::process::Stdio;
    use windows_sys::Win32::System::Threading::{GetPriorityClass, GetThreadPriority};

    #[test]
    fn a_program_in_a_hurry_is_so_from_its_first_moment() {
        // It waits for its input, so it runs while it is looked at.
        let mut command = Command::new("cmd");
        hide_window_and_hurry(&mut command);
        let mut child = command
            .args(["/q", "/k"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        // SAFETY: the child's handle is open until it is dropped.
        let class = unsafe { GetPriorityClass(child.as_raw_handle()) };
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(class, ABOVE_NORMAL_PRIORITY_CLASS);
    }

    #[test]
    fn only_the_thread_that_asks_is_changed() {
        // SAFETY: the thread's own handle.
        let mine = || unsafe { GetThreadPriority(GetCurrentThread()) };
        let before = mine();
        let changed = std::thread::spawn(move || {
            hurry_thread();
            let hurried = mine();
            let_others_first();
            (hurried, mine())
        });
        assert_eq!(
            changed.join().unwrap(),
            (THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_LOWEST)
        );
        assert_eq!(mine(), before);
    }
}
