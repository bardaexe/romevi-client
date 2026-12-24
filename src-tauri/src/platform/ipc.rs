// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local pipes and sockets: the game's private pipe listener and Discord's IPC.

use std::path::PathBuf;

/// A two-way connection on this PC: the game's pipe, or the Discord app's (discord.rs).
pub(crate) trait IpcStream: std::io::Read + std::io::Write + Send {}

impl<T: std::io::Read + std::io::Write + Send> IpcStream for T {}

/// The connection to the Discord app, which speaks up on its own too (a join, a ping).
pub(crate) trait DiscordStream: IpcStream {
    /// Reads what has already come, without waiting: `WouldBlock` when nothing has.
    fn read_ready(&mut self, buf: &mut [u8]) -> std::io::Result<usize>;
}

#[cfg(unix)]
impl DiscordStream for std::os::unix::net::UnixStream {
    fn read_ready(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.set_nonblocking(true)?;
        let read = std::io::Read::read(self, buf);
        self.set_nonblocking(false)?;
        read
    }
}

/// The random bytes in a game pipe's or socket's name, so another program cannot guess it.
const NAME_RANDOM_BYTES: usize = 8;

/// Who may use the game's socket: its owner only (read and write).
#[cfg(unix)]
const SOCKET_MODE: u32 = 0o600;

/// How long the launcher waits for the game to write on its socket.
#[cfg(unix)]
const SOCKET_READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// The game's private line to the launcher (romevi/online.rs): a named pipe
/// `\\.\pipe\romevi-<pid>-<random>` on Windows, a socket `/tmp/romevi-<pid>-<random>.sock`
/// (this user only) elsewhere. The game accepts only these names.
pub(crate) struct LocalListener {
    endpoint: String,
    #[cfg(windows)]
    pipe: super::windows::GamePipe,
    #[cfg(unix)]
    socket: std::os::unix::net::UnixListener,
}

impl LocalListener {
    pub(crate) fn bind() -> std::io::Result<Self> {
        use ring::rand::SecureRandom;
        let mut random = [0u8; NAME_RANDOM_BYTES];
        ring::rand::SystemRandom::new()
            .fill(&mut random)
            .map_err(|_| std::io::Error::other("no random numbers"))?;
        let tag: String = random.iter().map(|b| format!("{b:02x}")).collect();
        let id = std::process::id();
        #[cfg(windows)]
        {
            let endpoint = format!(r"\\.\pipe\romevi-{id}-{tag}");
            let pipe = super::windows::GamePipe::bind(&endpoint)?;
            Ok(Self { endpoint, pipe })
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let endpoint = format!("/tmp/romevi-{id}-{tag}.sock");
            let socket = std::os::unix::net::UnixListener::bind(&endpoint)?;
            std::fs::set_permissions(&endpoint, std::fs::Permissions::from_mode(SOCKET_MODE))?;
            Ok(Self { endpoint, socket })
        }
    }

    /// The pipe every ROME VI program of this Windows user answers by the same name, one of them at
    /// a time: `\\.\pipe\romevi-launcher-<the user's SID>`, open to that user alone. An error of
    /// kind `Unsupported` where games of other launchers are not answered yet.
    pub(crate) fn bind_for_user() -> std::io::Result<Self> {
        #[cfg(windows)]
        {
            let (endpoint, pipe) = super::windows::GamePipe::bind_for_user()?;
            Ok(Self { endpoint, pipe })
        }
        #[cfg(not(windows))]
        {
            Err(std::io::ErrorKind::Unsupported.into())
        }
    }

    /// Waits for the next connection; with it the process at its other end, as the system names it.
    pub(crate) fn accept_from(&self) -> std::io::Result<(Box<dyn IpcStream>, Option<u32>)> {
        #[cfg(windows)]
        {
            let pipe = self.pipe.accept()?;
            let process = super::windows::client_of(&pipe);
            Ok((Box::new(pipe), process))
        }
        #[cfg(not(windows))]
        {
            Ok((self.accept()?, None))
        }
    }

    pub(crate) fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// Waits for the next connection.
    pub(crate) fn accept(&self) -> std::io::Result<Box<dyn IpcStream>> {
        #[cfg(windows)]
        {
            Ok(Box::new(self.pipe.accept()?))
        }
        #[cfg(unix)]
        {
            let (stream, _) = self.socket.accept()?;
            stream.set_read_timeout(Some(SOCKET_READ_TIMEOUT))?;
            Ok(Box::new(stream))
        }
    }

    /// A connection to `endpoint`, as the game makes one.
    pub(crate) fn connect(endpoint: &str) -> std::io::Result<Box<dyn IpcStream>> {
        #[cfg(windows)]
        {
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(endpoint)?;
            Ok(Box::new(file))
        }
        #[cfg(unix)]
        {
            Ok(Box::new(std::os::unix::net::UnixStream::connect(endpoint)?))
        }
    }

    /// Unblocks a waiting [`LocalListener::accept`] (when the link closes).
    pub(crate) fn wake(endpoint: &str) {
        let _ = Self::connect(endpoint);
    }
}

#[cfg(unix)]
impl Drop for LocalListener {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.endpoint);
    }
}

/// The Discord app's local IPC number `index` (0 to 9): the named pipe `discord-ipc-<index>`
/// on Windows, the socket of that name in the runtime or temporary folder elsewhere (also
/// Flatpak's and Snap's Discord). Reads and writes give up after `wait`. None: no Discord
/// listens there.
pub(crate) fn discord_ipc(index: u8, wait: std::time::Duration) -> Option<Box<dyn DiscordStream>> {
    #[cfg(windows)]
    {
        super::windows::discord_pipe(&discord_pipe_name(index)?, wait)
            .map(|pipe| Box::new(pipe) as Box<dyn DiscordStream>)
    }
    #[cfg(unix)]
    {
        use std::os::unix::net::UnixStream;
        let name = format!("discord-ipc-{index}");
        discord_ipc_dirs(std::env::var_os)
            .into_iter()
            .find_map(|dir| {
                let stream = UnixStream::connect(dir.join(&name)).ok()?;
                stream.set_read_timeout(Some(wait)).ok()?;
                stream.set_write_timeout(Some(wait)).ok()?;
                Some(Box::new(stream) as Box<dyn DiscordStream>)
            })
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (index, wait);
        None
    }
}

/// The Discord app's pipe `index`. A build for tests speaks only to the Discord a test names in
/// `ROMEVI_TEST_DISCORD`, never to the player's beside it.
#[cfg(windows)]
fn discord_pipe_name(index: u8) -> Option<String> {
    let named = cfg!(debug_assertions)
        .then(|| std::env::var("ROMEVI_TEST_DISCORD").ok())
        .flatten();
    match named {
        Some(name) => (index == 0).then_some(name),
        None => Some(format!(r"\\.\pipe\discord-ipc-{index}")),
    }
}

/// Where Discord puts its IPC socket off Windows: `XDG_RUNTIME_DIR` (Linux), `TMPDIR` (macOS)
/// or the other temporary folders, then `/tmp`; in each, Flatpak's and Snap's own folders too.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn discord_ipc_dirs(
    env: impl Fn(&'static str) -> Option<std::ffi::OsString>,
) -> Vec<PathBuf> {
    let mut bases: Vec<PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .into_iter()
        .filter_map(&env)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .collect();
    bases.push(PathBuf::from("/tmp"));
    let mut dirs = Vec::new();
    for base in bases {
        for dir in [
            base.clone(),
            base.join("app").join("com.discordapp.Discord"),
            base.join("snap.discord"),
        ] {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    dirs
}
