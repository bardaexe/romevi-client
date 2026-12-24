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
    /// Who may open it; none: Windows' default for this user.
    access: Option<Access>,
    pending: std::sync::Mutex<Option<isize>>,
}

fn game_pipe_instance(
    name: &[u16],
    first: bool,
    access: Option<&Access>,
) -> std::io::Result<isize> {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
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
    let attributes = access.map(|access| SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: access.0,
        bInheritHandle: 0,
    });
    let attributes = attributes
        .as_ref()
        .map_or(std::ptr::null(), |of| of as *const _);
    // SAFETY: `name` is a NUL-terminated wide string that outlives the call, as do the attributes
    // and their descriptor; without them it is the default (the launcher's user).
    let handle = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            flags,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            GAME_PIPE_BUFFER,
            GAME_PIPE_BUFFER,
            0,
            attributes,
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
        Self::bind_as(name, None)
    }

    /// The pipe of this Windows user's ROME VI, by its name.
    pub(crate) fn bind_for_user() -> std::io::Result<(String, Self)> {
        let user = user_sid()?;
        let endpoint = format!(r"\\.\pipe\romevi-launcher-{user}");
        let name = endpoint.encode_utf16().chain(std::iter::once(0)).collect();
        let pipe = Self::bind_as(name, Some(Access::only(&user, is_administrator())?))?;
        Ok((endpoint, pipe))
    }

    fn bind_as(name: Vec<u16>, access: Option<Access>) -> std::io::Result<Self> {
        let first = game_pipe_instance(&name, true, access.as_ref())?;
        Ok(Self {
            name,
            access,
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
            None => game_pipe_instance(&self.name, false, self.access.as_ref())?,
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

/// Who may open a pipe: a security descriptor Windows made, freed with this.
struct Access(windows_sys::Win32::Security::PSECURITY_DESCRIPTOR);

// SAFETY: the descriptor is only read after it is made, by any thread.
unsafe impl Send for Access {}
// SAFETY: as above.
unsafe impl Sync for Access {}

impl Access {
    /// The user `sid` alone, everything; nobody else, sandboxed programs of that user included. The
    /// pipe of a program that runs as administrator takes only others that do: what is asked on it
    /// makes this one start a program.
    fn only(sid: &str, administrator: bool) -> std::io::Result<Self> {
        use windows_sys::Win32::Security::Authorization::{
            ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
        };
        // SDDL: a protected list (P) with one entry: allow (A) all generic rights (GA) to the user.
        // Then the label (ML): nothing below high integrity (HI) writes (NW) or reads (NR) it.
        let label = if administrator {
            "S:(ML;;NWNR;;;HI)"
        } else {
            ""
        };
        let text: Vec<u16> = format!("D:P(A;;GA;;;{sid}){label}")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut descriptor = std::ptr::null_mut();
        // SAFETY: a NUL-terminated text and a place for the descriptor, which is ours to free.
        let made = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                std::ptr::null_mut(),
            )
        };
        if made == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self(descriptor))
    }
}

impl Drop for Access {
    fn drop(&mut self) {
        // SAFETY: made by Windows for us, freed once.
        unsafe { windows_sys::Win32::Foundation::LocalFree(self.0) };
    }
}

/// The SID of the user this program runs as (`S-1-5-21-...`).
fn user_sid() -> std::io::Result<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree};
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    /// Bytes for the token's user: the structure and the longest SID after it, aligned as `u64`s.
    const USER_WORDS: usize = 32;
    let mut buffer = [0u64; USER_WORDS];
    // SAFETY: the token is checked and closed; the buffer's size is passed; the text is copied up
    // to its NUL before it is freed.
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut size = 0;
        let bytes = std::mem::size_of_val(&buffer) as u32;
        let read = GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            bytes,
            &mut size,
        );
        let failed = std::io::Error::last_os_error();
        CloseHandle(token);
        if read == 0 {
            return Err(failed);
        }
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut text = std::ptr::null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let length = (0..).take_while(|&at| *text.add(at) != 0).count();
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        LocalFree(text.cast());
        Ok(sid)
    }
}

/// Whether this program runs as administrator. One that cannot tell counts as if it did.
fn is_administrator() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut size = 0;
    // SAFETY: the token is checked and closed; the place for the answer is ours, with its size.
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return true;
        }
        let read = GetTokenInformation(
            token,
            TokenElevation,
            std::ptr::addr_of_mut!(elevation).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        );
        CloseHandle(token);
        read == 0 || elevation.TokenIsElevated != 0
    }
}

/// The process at the other end of a connected pipe.
pub(crate) fn client_of(pipe: &std::fs::File) -> Option<u32> {
    use std::os::windows::io::AsRawHandle;
    let mut process = 0;
    // SAFETY: the handle is the open pipe's, and the place for the id is ours.
    let known = unsafe {
        windows_sys::Win32::System::Pipes::GetNamedPipeClientProcessId(
            pipe.as_raw_handle(),
            &mut process,
        )
    };
    (known != 0 && process != 0).then_some(process)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_pipe_names_who_is_at_its_other_end_and_is_one_programs_alone() {
        // Another name than the real one: a launcher may run on this PC.
        let user = user_sid().unwrap();
        assert!(user.starts_with("S-1-"), "{user}");
        let endpoint = format!(r"\\.\pipe\romevi-test-{}", std::process::id());
        let name: Vec<u16> = endpoint.encode_utf16().chain(std::iter::once(0)).collect();
        let bind = || GamePipe::bind_as(name.clone(), Some(Access::only(&user, false).unwrap()));
        let pipe = bind().unwrap();
        assert!(bind().is_err(), "the name is taken");
        let client = std::thread::spawn(move || {
            std::fs::File::options()
                .read(true)
                .write(true)
                .open(endpoint)
                .unwrap()
        });
        let connected = pipe.accept().unwrap();
        assert_eq!(client_of(&connected), Some(std::process::id()));
        client.join().unwrap();
    }
}
