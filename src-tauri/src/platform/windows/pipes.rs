// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Named pipes: Discord's, and the game's private pipe.

/// The Discord app's local IPC pipe `\\.\pipe\discord-ipc-<index>` (discord.rs). A read waits
/// at most `wait` for Discord's answer, so a Discord that stops answering cannot hold its thread.
pub(crate) struct DiscordPipe {
    file: std::fs::File,
    wait: std::time::Duration,
}

pub(crate) fn discord_pipe(index: u8, wait: std::time::Duration) -> Option<DiscordPipe> {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!(r"\\.\pipe\discord-ipc-{index}"))
        .ok()
        .map(|file| DiscordPipe { file, wait })
}

/// How often a read from Discord's pipe looks whether anything came.
const READ_POLL_STEP: std::time::Duration = std::time::Duration::from_millis(15);

/// The size of the game pipe's output and input buffers, in bytes.
const GAME_PIPE_BUFFER: u32 = 8192;

impl DiscordPipe {
    /// How many bytes Discord has sent that are not read yet.
    fn ready(&self) -> std::io::Result<u32> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Pipes::PeekNamedPipe;
        let mut ready = 0u32;
        // SAFETY: the handle is the open pipe's; no buffer is read into, only the count.
        let ok = unsafe {
            PeekNamedPipe(
                self.file.as_raw_handle(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &mut ready,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(ready)
    }
}

impl crate::platform::DiscordStream for DiscordPipe {
    fn read_ready(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.ready()? == 0 {
            return Err(std::io::ErrorKind::WouldBlock.into());
        }
        std::io::Read::read(&mut self.file, buf)
    }
}

impl std::io::Read for DiscordPipe {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let until = std::time::Instant::now() + self.wait;
        loop {
            if self.ready()? > 0 {
                return std::io::Read::read(&mut self.file, buf);
            }
            if std::time::Instant::now() >= until {
                return Err(std::io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(READ_POLL_STEP);
        }
    }
}

impl std::io::Write for DiscordPipe {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        std::io::Write::write(&mut self.file, buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        std::io::Write::flush(&mut self.file)
    }
}

/// The game's private pipe (romevi/online.rs): a named pipe `\\.\pipe\romevi-<pid>-<random>`,
/// local clients only. The first instance is made with FILE_FLAG_FIRST_PIPE_INSTANCE, so no
/// other program can have taken the name first.
pub(crate) struct GamePipe {
    name: Vec<u16>,
    pending: std::sync::Mutex<Option<isize>>,
}

fn game_pipe_instance(name: &[u16], first: bool) -> std::io::Result<isize> {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX,
    };
    use windows_sys::Win32::System::Pipes::{
        CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
        PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };
    let flags = PIPE_ACCESS_DUPLEX
        | if first {
            FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            0
        };
    // SAFETY: `name` is a NUL-terminated wide string that outlives the call; no security
    // attributes (the default: the launcher's user).
    let handle = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            flags,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            GAME_PIPE_BUFFER,
            GAME_PIPE_BUFFER,
            0,
            std::ptr::null(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(std::io::Error::last_os_error());
    }
    Ok(handle as isize)
}

impl GamePipe {
    pub(crate) fn bind(endpoint: &str) -> std::io::Result<Self> {
        let name: Vec<u16> = endpoint.encode_utf16().chain(std::iter::once(0)).collect();
        let first = game_pipe_instance(&name, true)?;
        Ok(Self {
            name,
            pending: std::sync::Mutex::new(Some(first)),
        })
    }

    /// Waits for the next connection.
    pub(crate) fn accept(&self) -> std::io::Result<std::fs::File> {
        use std::os::windows::io::FromRawHandle;
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED};
        use windows_sys::Win32::System::Pipes::ConnectNamedPipe;
        let taken = self.pending.lock().ok().and_then(|mut p| p.take());
        let handle = match taken {
            Some(handle) => handle,
            None => game_pipe_instance(&self.name, false)?,
        };
        // SAFETY: the handle is the pipe instance just made; no overlapped I/O.
        let connected = unsafe { ConnectNamedPipe(handle as _, std::ptr::null_mut()) };
        if connected == 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() != Some(ERROR_PIPE_CONNECTED as i32) {
                // SAFETY: the handle is ours and not used again.
                unsafe { CloseHandle(handle as _) };
                return Err(error);
            }
        }
        // SAFETY: the connected instance is owned from here on by the File.
        Ok(unsafe { std::fs::File::from_raw_handle(handle as _) })
    }
}

impl Drop for GamePipe {
    fn drop(&mut self) {
        if let Some(handle) = self
            .pending
            .lock()
            .ok()
            .and_then(|mut pending| pending.take())
        {
            // SAFETY: an instance nobody connected to; ours alone.
            unsafe { windows_sys::Win32::Foundation::CloseHandle(handle as _) };
        }
    }
}
