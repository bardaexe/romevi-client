// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What differs between the systems the launcher runs on: hiding consoles,
//! finding the tools on a GUI's short `PATH`, opening links and folders,
//! ending programs, reading free space, and finding the game on other drives
//! or volumes.
//!
//! Everything the rest of the launcher calls lives here, so no other module
//! needs a `#[cfg]` for these jobs. Each system's own code is in its file:
//! `windows.rs`, `macos.rs` and `linux.rs` (Linux and the other Unix desktops).

use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
mod d3d12;
#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod windows_bar;

#[cfg(windows)]
pub(crate) use windows::is_reparse_point;

// The in-game bar (ingame_bar.rs): Windows only. Elsewhere the bar does not open, and these
// answer as if nothing were there.
#[cfg(windows)]
pub(crate) use windows_bar::{
    hide_bar, in_front, is_front, keep_unfocused, show_bar, tree_in_front, Hotkey,
};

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

#[cfg(not(windows))]
pub(crate) fn is_reparse_point(_: &std::fs::Metadata) -> bool {
    false
}

/// A two-way connection to the Discord app on this PC (discord.rs).
pub(crate) trait IpcStream: std::io::Read + std::io::Write + Send {}

impl<T: std::io::Read + std::io::Write + Send> IpcStream for T {}

/// The game's private line to the launcher (romevi/online.rs): a named pipe
/// `\\.\pipe\romevi-<pid>-<random>` on Windows, a socket `/tmp/romevi-<pid>-<random>.sock`
/// (this user only) elsewhere. The game accepts only these names.
pub(crate) struct LocalListener {
    endpoint: String,
    #[cfg(windows)]
    pipe: windows::GamePipe,
    #[cfg(unix)]
    socket: std::os::unix::net::UnixListener,
}

impl LocalListener {
    pub(crate) fn bind() -> std::io::Result<Self> {
        use ring::rand::SecureRandom;
        let mut random = [0u8; 8];
        ring::rand::SystemRandom::new()
            .fill(&mut random)
            .map_err(|_| std::io::Error::other("no random numbers"))?;
        let tag: String = random.iter().map(|b| format!("{b:02x}")).collect();
        let id = std::process::id();
        #[cfg(windows)]
        {
            let endpoint = format!(r"\\.\pipe\romevi-{id}-{tag}");
            let pipe = windows::GamePipe::bind(&endpoint)?;
            Ok(Self { endpoint, pipe })
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let endpoint = format!("/tmp/romevi-{id}-{tag}.sock");
            let socket = std::os::unix::net::UnixListener::bind(&endpoint)?;
            std::fs::set_permissions(&endpoint, std::fs::Permissions::from_mode(0o600))?;
            Ok(Self { endpoint, socket })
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
            stream.set_read_timeout(Some(std::time::Duration::from_secs(30)))?;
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
pub(crate) fn discord_ipc(index: u8, wait: std::time::Duration) -> Option<Box<dyn IpcStream>> {
    #[cfg(windows)]
    {
        windows::discord_pipe(index, wait).map(|pipe| Box::new(pipe) as Box<dyn IpcStream>)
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
                Some(Box::new(stream) as Box<dyn IpcStream>)
            })
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (index, wait);
        None
    }
}

/// Where Discord puts its IPC socket off Windows: `XDG_RUNTIME_DIR` (Linux), `TMPDIR` (macOS)
/// or the other temporary folders, then `/tmp`; in each, Flatpak's and Snap's own folders too.
#[cfg_attr(windows, allow(dead_code))]
fn discord_ipc_dirs(env: impl Fn(&'static str) -> Option<std::ffi::OsString>) -> Vec<PathBuf> {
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

/// Whether a spawned program gets a console window. Windows: never (a
/// detached console would flash); elsewhere a console is not a thing.
pub(crate) fn configure_background_command(c: &mut Command) {
    #[cfg(windows)]
    windows::hide_window(c);
    #[cfg(not(windows))]
    let _ = c;
}

/// The folders the build tools are installed to. Empty on Windows (its
/// installers write the `PATH` themselves).
pub(crate) fn tool_dirs() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        macos::tool_dirs()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

/// `PATH` with the tools' folders first, then what was already there.
/// Used by every spawned command, so a `PATH` changed after the launcher
/// started still reaches `git`, `cargo` and the game.
pub(crate) fn with_tool_dirs(existing: Option<std::ffi::OsString>) -> Option<std::ffi::OsString> {
    let mut dirs = tool_dirs();
    if let Some(path) = existing.as_ref() {
        dirs.extend(std::env::split_paths(path).filter(|d| !d.as_os_str().is_empty()));
    }
    if dirs.is_empty() {
        return existing;
    }
    dirs.dedup();
    std::env::join_paths(dirs).ok().or(existing)
}

/// Sets up the environment every program the launcher starts inherits. Run
/// first in `main`, before any thread starts.
///
/// macOS: apps started from Finder, Spotlight or the Dock get
/// `/usr/bin:/bin:/usr/sbin:/sbin` only and would not find cargo, rustc or a
/// Homebrew git; the user's login shell knows better. Linux: an AppImage's own
/// libraries are kept out of the programs' library path.
pub(crate) fn init_environment() {
    #[cfg(target_os = "macos")]
    {
        let current = std::env::var_os("PATH");
        if let Some(path) = macos::resolved_path(current.clone()) {
            std::env::set_var("PATH", path);
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::keep_child_programs_out_of_the_appimage();
        linux::avoid_blank_webview();
    }
}

/// The command line (cli.rs): lets a run from a terminal print there. Windows' release build is
/// a GUI-subsystem program with no console of its own; elsewhere stdout is already the terminal.
pub(crate) fn attach_console() {
    #[cfg(windows)]
    windows::attach_console();
}

/// Opens an `https` link in the player's browser.
pub(crate) fn open_url(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::open_url(url).map_err(|error| msg!("Could not open the link: {error}"))
    }
    #[cfg(target_os = "macos")]
    {
        macos::open_url(url)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|error| msg!("Could not open the link: {error}"))
    }
}

/// A string value from the Windows registry, under the current user's hive or, with `machine`,
/// the machine's: `value` None reads the key's default value. None when the key or value is
/// missing or is not a string, and always on other systems (they have no registry).
pub(crate) fn registry_string(machine: bool, key: &str, value: Option<&str>) -> Option<String> {
    #[cfg(windows)]
    {
        windows::registry_string(machine, key, value)
    }
    #[cfg(not(windows))]
    {
        let _ = (machine, key, value);
        None
    }
}

/// Opens a folder in the system's file manager.
pub(crate) fn open_folder(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("explorer")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| msg!("Could not open {path}: {error}", path = path.display()))
    }
    #[cfg(target_os = "macos")]
    {
        macos::open_folder(path)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| msg!("Could not open {path}: {error}", path = path.display()))
    }
}

/// Makes `link` a folder link to `target` (find_builds.rs: a build already on the PC, used where
/// it is): a junction on Windows, which needs no administrator rights, a symlink elsewhere.
pub(crate) fn create_dir_link(target: &Path, link: &Path) -> Result<(), String> {
    if link.exists() || is_dir_link(link) {
        return Err(format!("{} is already there", link.display()));
    }
    if let Some(parent) = link.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    #[cfg(windows)]
    {
        windows::create_junction(target, link)
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link).map_err(|error| error.to_string())
    }
}

/// Whether `path` itself is a folder link (a symlink, or a junction on Windows), whatever it
/// points to: the folder behind it is the player's, never the launcher's to delete.
pub(crate) fn is_dir_link(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(windows)]
    {
        meta.file_type().is_symlink() || is_reparse_point(&meta)
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

/// Removes the folder link `path` and nothing behind it.
pub(crate) fn remove_dir_link(path: &Path) -> std::io::Result<()> {
    // A junction or a folder symlink is an (empty) directory entry on Windows: removing it as a
    // directory removes only the link. A symlink elsewhere is a file.
    #[cfg(windows)]
    {
        std::fs::remove_dir(path)
    }
    #[cfg(not(windows))]
    {
        std::fs::remove_file(path)
    }
}

/// Shows a file or folder selected in the file manager (Finder: "Reveal").
pub(crate) fn reveal(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::reveal(path)
    }
    #[cfg(windows)]
    {
        // Explorer selects with `/select,`; a folder itself is opened.
        if path.is_dir() {
            open_folder(path)
        } else {
            Command::new("explorer")
                .arg(format!("/select,{}", path.display()))
                .spawn()
                .map(|_| ())
                .map_err(|error| msg!("Could not show {path}: {error}", path = path.display()))
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // File managers have no common "select" option: open the folder holding it.
        match path.parent().filter(|_| !path.is_dir()) {
            Some(parent) => open_folder(parent),
            None => open_folder(path),
        }
    }
}

/// The system's commit charge: the memory promised to programs (RAM and page file)
/// against the most it can promise (the commit limit). Windows only; None elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CommitCharge {
    pub limit_gb: f64,
    pub used_gb: f64,
}

/// The commit charge now, when the system says (see `CommitCharge`).
pub(crate) fn commit_charge() -> Option<CommitCharge> {
    #[cfg(windows)]
    {
        windows::commit_charge()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// What the main graphics card's Direct3D 12 offers that some builds need, asked once when
/// the launcher looks at the PC (`SystemInfo::graphics`). None in a field: not known (no
/// Direct3D 12, an old driver, or not Windows).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub(crate) struct GraphicsFeatures {
    /// Mesh shaders (`D3D12_OPTIONS7` MeshShaderTier above none).
    pub mesh_shaders: Option<bool>,
    /// GPU upload heaps (`D3D12_OPTIONS16`): the game's memory in the card's own memory over
    /// Resizable BAR. Windows 11 24H2 or newer, with Resizable BAR on.
    pub upload_heaps: Option<bool>,
    /// The highest shader model, as "6.6".
    pub shader_model: Option<String>,
    /// The Windows build number (26100 is Windows 11 24H2).
    pub windows_build: Option<u32>,
}

/// The main card's Direct3D 12 features (see `GraphicsFeatures`). Slow (a device is made), so
/// called once, off the window's thread; all unknown on macOS and Linux.
pub(crate) fn graphics_features() -> GraphicsFeatures {
    #[cfg(windows)]
    {
        d3d12::graphics_features()
    }
    #[cfg(not(windows))]
    {
        GraphicsFeatures::default()
    }
}

/// The main display's size in pixels, when the system says. Windows only for now; elsewhere
/// a "fit the screen" output falls back to 1080p.
pub(crate) fn primary_screen() -> Option<(u32, u32)> {
    #[cfg(windows)]
    {
        windows::primary_screen()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// The signal that ended a process (Linux and macOS); None on Windows, which has none.
pub(crate) fn exit_signal(status: &std::process::ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.signal()
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        None
    }
}

/// The most memory a game used so far: its process and the programs it started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProcessPeak {
    /// The peak working set (Windows) or resident set (Linux: VmHWM), in bytes.
    pub ram_bytes: Option<u64>,
    /// The most dedicated video memory seen in the samples (Windows), in bytes: approximate.
    pub vram_bytes: Option<u64>,
}

impl ProcessPeak {
    /// The larger of each.
    pub(crate) fn merge(&mut self, other: ProcessPeak) {
        let max = |a: Option<u64>, b: Option<u64>| match (a, b) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        self.ram_bytes = max(self.ram_bytes, other.ram_bytes);
        self.vram_bytes = max(self.vram_bytes, other.vram_bytes);
    }
}

/// Watches a running game's memory, sampled with [`ProcessProbe::sample`] (about every 2 s)
/// and once more after it exited. Nothing is measured on a Mac: the game runs in a runner
/// there, whose process is not the game's.
pub(crate) struct ProcessProbe {
    #[cfg(windows)]
    inner: windows::ProcessProbe,
    #[cfg(all(unix, not(target_os = "macos")))]
    pid: u32,
    peak: ProcessPeak,
}

impl ProcessProbe {
    pub(crate) fn new(pid: u32) -> Self {
        #[cfg(target_os = "macos")]
        let _ = pid;
        Self {
            #[cfg(windows)]
            inner: windows::ProcessProbe::new(pid),
            #[cfg(all(unix, not(target_os = "macos")))]
            pid,
            peak: ProcessPeak::default(),
        }
    }

    pub(crate) fn sample(&mut self) {
        #[cfg(windows)]
        let now = self.inner.sample();
        #[cfg(all(unix, not(target_os = "macos")))]
        let now = linux::sample_process(self.pid);
        #[cfg(target_os = "macos")]
        let now = ProcessPeak::default();
        self.peak.merge(now);
    }

    pub(crate) fn peak(&self) -> ProcessPeak {
        self.peak
    }
}

/// The processes started by `root`, directly or not, from (pid, parent pid) pairs; `root` first.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) fn process_tree(root: u32, processes: &[(u32, u32)]) -> Vec<u32> {
    let mut tree = vec![root];
    let mut i = 0;
    while i < tree.len() {
        let parent = tree[i];
        for (pid, ppid) in processes {
            // A reused pid can point back into the tree: each process once.
            if *ppid == parent && *pid != parent && !tree.contains(pid) {
                tree.push(*pid);
            }
        }
        i += 1;
    }
    tree
}

/// `VmHWM` (the peak resident set) of a Linux `/proc/<pid>/status`, in bytes.
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
pub(crate) fn vm_hwm_bytes(status: &str) -> Option<u64> {
    let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

/// The parent pid in a Linux `/proc/<pid>/stat` (after the program's name, which may hold spaces).
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
pub(crate) fn stat_parent(stat: &str) -> Option<u32> {
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(1)?.parse().ok()
}

/// The video memory a set of processes holds, from `GPU Process Memory` counter instances
/// (`pid_1234_luid_0x…_phys_0`, bytes): the sum over the instances of `pids`.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn gpu_memory_of(pids: &[u32], instances: &[(String, u64)]) -> Option<u64> {
    let mut found = false;
    let mut total = 0u64;
    for (name, bytes) in instances {
        let pid = name
            .strip_prefix("pid_")
            .and_then(|rest| rest.split('_').next())
            .and_then(|pid| pid.parse::<u32>().ok());
        if pid.is_some_and(|pid| pids.contains(&pid)) {
            found = true;
            total = total.saturating_add(*bytes);
        }
    }
    found.then_some(total)
}

/// Commit pages of `page_bytes` each, as gigabytes to one decimal. None for an empty limit.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn commit_from_pages(
    limit_pages: usize,
    used_pages: usize,
    page_bytes: usize,
) -> Option<CommitCharge> {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    if limit_pages == 0 || page_bytes == 0 {
        return None;
    }
    let gb = |pages: usize| (pages as f64 * page_bytes as f64 / GIB * 10.0).round() / 10.0;
    Some(CommitCharge {
        limit_gb: gb(limit_pages),
        used_gb: gb(used_pages),
    })
}

/// Free bytes on the disk holding `dir`. `None` when it cannot be read.
pub(crate) fn free_bytes(dir: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        windows::free_bytes(dir)
    }
    #[cfg(target_os = "macos")]
    {
        macos::free_bytes(dir)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = dir;
        None
    }
}

/// Runs a Windows setup (or `msiexec`) and waits for it: its exit code. `arguments` is the
/// command line after the program, as the setup reads it (NSIS's `/D=` takes the rest of the
/// line unquoted, so it is passed as it is). A setup that asks for administrator rights is
/// started through the shell, which asks the player. Elsewhere an error: setups are Windows'.
pub(crate) fn run_setup(program: &Path, arguments: &str) -> Result<i32, String> {
    #[cfg(windows)]
    {
        windows::run_setup(program, arguments)
    }
    #[cfg(not(windows))]
    {
        let _ = (program, arguments);
        Err("A Windows setup runs on Windows only.".into())
    }
}

/// Whether starting a program failed because it asks for administrator rights (Windows'
/// `ERROR_ELEVATION_REQUIRED`, 740: a program whose manifest says `requireAdministrator`).
pub(crate) fn needs_elevation(error: &std::io::Error) -> bool {
    cfg!(windows) && error.raw_os_error() == Some(740)
}

/// Starts `c`'s program with administrator rights, as the shell's "Run as administrator"
/// does: Windows asks the player first. Its arguments and folder are passed; its environment
/// and output are not (Windows starts it apart from the launcher). `started` gets its process
/// id; then it is waited for. Ok(None) when the player said no. Elsewhere an error.
pub(crate) fn run_elevated(
    c: &Command,
    started: impl FnOnce(u32),
) -> Result<Option<std::process::ExitStatus>, String> {
    #[cfg(windows)]
    {
        windows::run_elevated(c, started)
    }
    #[cfg(not(windows))]
    {
        let _ = (c, started);
        Err("Starting a program as administrator is for Windows only.".into())
    }
}

/// Ends every program running from a folder (the game and the runner), so an
/// uninstall or a rollback can delete it.
pub(crate) fn stop_programs_under(dir: &Path) {
    #[cfg(windows)]
    {
        windows::stop_programs_under(dir);
    }
    #[cfg(target_os = "macos")]
    {
        macos::stop_programs_under(dir);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::stop_programs_under(dir);
    }
}

/// The git settings that make it check a server's certificate against the system's own store
/// (#360): on Windows, git's schannel backend, which reads Windows' certificate store, where an
/// antivirus or company proxy that inspects secure connections puts its root. Git on macOS and
/// Linux uses the system's list already: nothing to add there.
pub(crate) fn git_system_certificates() -> &'static [&'static str] {
    #[cfg(windows)]
    {
        &windows::GIT_SYSTEM_CERTIFICATES
    }
    #[cfg(not(windows))]
    {
        &[]
    }
}

/// Starts `c` so [`stop_tree`] can end it with everything it starts: its own process group on
/// Unix; on Windows `taskkill /T` follows the children, and no console window shows.
pub(crate) fn own_process_group(c: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    #[cfg(windows)]
    windows::hide_window(c);
}

/// Ends a program started with [`own_process_group`] and every program under it, at once (an
/// agent and the tools it runs). Never blocks the caller.
pub(crate) fn stop_tree(pid: u32) {
    #[cfg(windows)]
    {
        let mut c = Command::new("taskkill");
        c.args(["/PID", &pid.to_string(), "/T", "/F"]);
        windows::hide_window(&mut c);
        let _ = c.spawn();
    }
    #[cfg(unix)]
    {
        let group = format!("-{pid}");
        let _ = Command::new("kill").args(["-TERM", "--", &group]).status();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let _ = Command::new("kill").args(["-KILL", "--", &group]).status();
        });
    }
}

/// Whether a program runs from a folder (a game the launcher did not start, or one
/// still open after it closed). Unknown counts as running, so nothing is deleted under it.
pub(crate) fn programs_running_under(dir: &Path) -> bool {
    #[cfg(windows)]
    {
        windows::programs_running_under(dir)
    }
    #[cfg(target_os = "macos")]
    {
        macos::programs_running_under(dir)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::programs_running_under(dir)
    }
}

/// Ends one program: a polite close first so the game can save, a forced one
/// seconds later if it is still there. Never blocks the caller.
pub(crate) fn stop_program(pid: u32) {
    #[cfg(windows)]
    {
        windows::stop_program(pid);
    }
    #[cfg(target_os = "macos")]
    {
        macos::stop_program(pid);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::stop_program(pid);
    }
}

/// The id of a running process whose program is `exe`: a game another app (Vice Mods VI)
/// started from a build's folder. None off Windows, where that app does not run.
pub(crate) fn pid_of_program(exe: &Path) -> Option<u32> {
    #[cfg(windows)]
    {
        windows::pid_of_program(exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        None
    }
}

/// Whether process `pid` still runs (Windows; elsewhere false, see [`pid_of_program`]).
pub(crate) fn process_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        windows::process_alive(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

/// Whether another launcher window runs besides this process.
pub(crate) fn other_launcher_running(me: u32) -> Result<bool, String> {
    #[cfg(windows)]
    {
        windows::other_launcher_running(me)
    }
    #[cfg(target_os = "macos")]
    {
        macos::other_launcher_running(me)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::other_launcher_running(me)
    }
}

/// A time as the player's clock shows it. `None` where it cannot be read.
pub(crate) fn local_time(seconds: u64) -> Option<String> {
    #[cfg(windows)]
    {
        crate::build_activity::local_time(seconds)
    }
    #[cfg(target_os = "macos")]
    {
        macos::local_time(seconds)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = seconds;
        None
    }
}

/// The roots a search for the game walks: the fixed and removable drives on Windows (not
/// network or CD drives), the mounted volumes and the shared folder on macOS, the disks
/// mounted under `/media`, `/run/media` and `/mnt` on Linux. The home folder is searched
/// first by the launcher itself ([`home_folder`]).
pub(crate) fn game_search_roots() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        windows::game_search_roots()
    }
    #[cfg(target_os = "macos")]
    {
        macos::game_search_roots()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::game_search_roots()
    }
}

/// The player's home folder: `%USERPROFILE%` on Windows, `$HOME` elsewhere.
pub(crate) fn home_folder() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var)
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .filter(|home| home.is_dir())
}

/// Where a saved folder may be if its drive letter or volume name changed.
pub(crate) fn moved_folder_candidates(saved: &Path, tail: &Path) -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        windows::moved_folder_candidates(saved, tail)
    }
    #[cfg(target_os = "macos")]
    {
        macos::moved_folder_candidates(saved, tail)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = saved;
        vec![PathBuf::from("/").join(tail)]
    }
}

/// Whether the disk a folder is on is connected. A relative folder counts as
/// connected.
pub(crate) fn drive_connected(dir: &Path) -> bool {
    #[cfg(windows)]
    {
        windows::drive_connected(dir)
    }
    #[cfg(target_os = "macos")]
    {
        macos::drive_connected(dir)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::drive_connected(dir)
    }
}

/// On a PC with more than one graphics chip, makes the system run `exe` on the fast one.
/// Windows: sets its per-program graphics choice to High performance (what Settings, System,
/// Display, Graphics writes) when the player has made no choice for it; a laptop otherwise
/// may start a game on the processor's graphics (#381). Elsewhere nothing. Whether it wrote.
pub(crate) fn prefer_high_performance_gpu(exe: &Path) -> Result<bool, String> {
    #[cfg(windows)]
    {
        windows::prefer_high_performance_gpu(exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        Ok(false)
    }
}

/// The value to write for a program's Windows graphics choice, given the one it has: `None`
/// when it has a choice already (the player's, or ours from before), else its other settings
/// with `GpuPreference=2;` (High performance) added.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn gpu_preference_with_high_performance(existing: Option<&str>) -> Option<String> {
    let existing = existing.unwrap_or_default().trim();
    if existing
        .split(';')
        .any(|setting| setting.trim().starts_with("GpuPreference="))
    {
        return None;
    }
    let mut value = existing.to_owned();
    if !value.is_empty() && !value.ends_with(';') {
        value.push(';');
    }
    value.push_str("GpuPreference=2;");
    Some(value)
}

#[cfg(test)]
#[test]
fn a_programs_own_graphics_choice_is_kept() {
    assert_eq!(
        gpu_preference_with_high_performance(None).as_deref(),
        Some("GpuPreference=2;")
    );
    assert_eq!(
        gpu_preference_with_high_performance(Some("SwapEffectUpgradeEnable=1;")).as_deref(),
        Some("SwapEffectUpgradeEnable=1;GpuPreference=2;")
    );
    assert_eq!(
        gpu_preference_with_high_performance(Some("AutoHDREnable=1")).as_deref(),
        Some("AutoHDREnable=1;GpuPreference=2;")
    );
    // Power saving, or Let Windows decide, chosen by the player: left as it is.
    assert_eq!(
        gpu_preference_with_high_performance(Some("GpuPreference=1;")),
        None
    );
    assert_eq!(
        gpu_preference_with_high_performance(Some("SwapEffectUpgradeEnable=1;GpuPreference=0;")),
        None
    );
}

/// The name a Cargo binary target gets on this system.
pub(crate) fn exe_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_owned()
    }
}

/// What kind of program a file is: a Windows PE, a native Mach-O, a script, or
/// something else. Used to tell a player that a prebuilt ZIP is Windows-only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Binary {
    Windows,
    Native,
    Script,
    Unknown,
}

/// Reads the first bytes of `path`. Never panics; an unreadable file is `Unknown`.
pub(crate) fn binary_kind(path: &Path) -> Binary {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(path) else {
        return Binary::Unknown;
    };
    let mut magic = [0u8; 4];
    let read = file.read(&mut magic).unwrap_or(0);
    if read >= 2 && &magic[..2] == b"MZ" {
        return Binary::Windows;
    }
    if read >= 2 && &magic[..2] == b"#!" {
        return Binary::Script;
    }
    if read == 4 {
        let m = u32::from_be_bytes(magic);
        // Mach-O thin (both byte orders, 32 and 64 bit) and universal ("fat") images.
        if matches!(
            m,
            0xfeed_face | 0xfeed_facf | 0xcefa_edfe | 0xcffa_edfe | 0xcafe_babe | 0xbeba_feca
        ) {
            return Binary::Native;
        }
    }
    if read == 4 {
        let m = u32::from_le_bytes(magic);
        if matches!(m, 0xfeed_face | 0xfeed_facf) {
            return Binary::Native;
        }
    }
    Binary::Unknown
}

/// Whether `path` is the program, a bundle, or a folder holding it: the thing
/// to run. A macOS `.app` runs its own program with the arguments and
/// environment the caller set, so its output is still captured.
pub(crate) fn program_for(path: &Path) -> (PathBuf, Option<PathBuf>) {
    if path.extension().is_some_and(|ext| ext == "app") && path.is_dir() {
        let macos = path.join("Contents").join("MacOS");
        if let Ok(entries) = std::fs::read_dir(&macos) {
            if let Some(found) = entries.flatten().map(|e| e.path()).find(|p| p.is_file()) {
                return (found, Some(macos));
            }
        }
    }
    (path.to_path_buf(), path.parent().map(Path::to_path_buf))
}

/// Whether the C++ build tools (Windows), Xcode Command Line Tools (macOS)
/// or the system C compiler (Linux) are installed: Rust needs their linker.
pub(crate) fn build_tools_installed() -> bool {
    #[cfg(windows)]
    {
        windows::build_tools_installed()
    }
    #[cfg(target_os = "macos")]
    {
        macos::build_tools_installed()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::build_tools_installed()
    }
}

/// What Rust still needs of the C++ build tools on Windows, by the Visual Studio Installer's
/// names for them; empty when nothing is missing, and always elsewhere.
pub(crate) fn build_tools_missing() -> Vec<&'static str> {
    #[cfg(windows)]
    {
        windows::build_tools_missing()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// The developer environment for the C++ tools (Windows): what `vcvars64.bat` sets, read once
/// (again after [`forget_msvc_env`]).
/// None elsewhere, and on Windows when no Visual Studio install has the linker.
pub(crate) fn msvc_env() -> Option<Vec<(String, String)>> {
    #[cfg(windows)]
    {
        windows::msvc_env()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Makes [`msvc_env`] read the developer environment again: the C++ tools or the Windows
/// SDK changed while the launcher runs. Nothing elsewhere.
pub(crate) fn forget_msvc_env() {
    #[cfg(windows)]
    windows::forget_msvc_env();
}

/// Variables a build's C compiler needs that the launcher's `PATH` can leave out (macOS:
/// `SDKROOT`, the SDK `xcrun` names). Programs found before `/usr/bin` (the Command Line
/// Tools' own `cc`, Homebrew's) do not ask `xcrun` for the SDK, so a crate's C code
/// (cc-rs) failed with "'assert.h' file not found" (#450). Empty when `SDKROOT` is set
/// already, when no SDK is found, and on other systems.
pub(crate) fn build_env() -> Vec<(String, String)> {
    #[cfg(target_os = "macos")]
    {
        macos::build_env()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

/// Makes [`build_env`] look for the SDK again: the build tools changed while the launcher
/// runs. Nothing elsewhere.
pub(crate) fn forget_build_env() {
    #[cfg(target_os = "macos")]
    macos::forget_build_env();
}

/// The Visual Studio Installer and its command line (for [`run_setup`]) that add the C++
/// tools and the Windows SDK to a Visual Studio install already on this PC (Windows). None
/// elsewhere, and on Windows when no Visual Studio install is there.
pub(crate) fn build_tools_modify() -> Option<(PathBuf, String)> {
    #[cfg(windows)]
    {
        windows::build_tools_modify()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Whether `path` is something that can be started: a file, or a `.app` bundle.
pub(crate) fn is_program(path: &Path) -> bool {
    path.is_file() || (path.extension().is_some_and(|ext| ext == "app") && path.is_dir())
}

/// Adds the execute bit after unpacking, where the system has one.
pub(crate) fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            let mut permissions = meta.permissions();
            permissions.set_mode(permissions.mode() | 0o755);
            let _ = std::fs::set_permissions(path, permissions);
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Clears macOS's quarantine flag from a freshly unpacked folder, where it is
/// set. Gatekeeper would otherwise refuse the game the first time.
pub(crate) fn clear_quarantine(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::clear_quarantine(path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        false
    }
}

/// Whether `path` still carries the quarantine flag.
pub(crate) fn is_quarantined(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::is_quarantined(path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discord_sockets_are_looked_for_in_the_runtime_and_temporary_folders() {
        let env = |key: &str| match key {
            "XDG_RUNTIME_DIR" => Some("/run/user/1000".into()),
            "TMPDIR" => Some("".into()),
            _ => None,
        };
        let dirs = discord_ipc_dirs(env);
        assert_eq!(dirs[0], PathBuf::from("/run/user/1000"));
        assert!(dirs.contains(&PathBuf::from("/run/user/1000/app/com.discordapp.Discord")));
        assert!(dirs.contains(&PathBuf::from("/run/user/1000/snap.discord")));
        assert!(dirs.contains(&PathBuf::from("/tmp")));
        // An empty TMPDIR is no folder.
        assert!(!dirs.contains(&PathBuf::from("")));
    }

    #[test]
    fn requires_elevation_is_told_apart_on_windows_only() {
        // os error 740: a program whose manifest asks for administrator rights (#316).
        let elevation = std::io::Error::from_raw_os_error(740);
        assert_eq!(needs_elevation(&elevation), cfg!(windows));
        let other = std::io::Error::from_raw_os_error(5);
        assert!(!needs_elevation(&other));
    }

    #[test]
    fn a_process_tree_follows_parents_once() {
        let processes = [(10, 1), (11, 10), (12, 11), (13, 1), (14, 12), (10, 14)];
        assert_eq!(process_tree(10, &processes), vec![10, 11, 12, 14]);
        assert_eq!(process_tree(99, &processes), vec![99]);
    }

    #[test]
    fn linux_peaks_and_parents_are_read_from_proc() {
        let status = "Name:\tvictory\nVmPeak:\t 9000 kB\nVmHWM:\t  4194304 kB\nVmRSS:\t 100 kB\n";
        assert_eq!(vm_hwm_bytes(status), Some(4 << 30));
        assert_eq!(vm_hwm_bytes("Name:\tzombie\n"), None);
        assert_eq!(
            stat_parent("1234 (my game (x)) S 999 1234 1234 0"),
            Some(999)
        );
        assert_eq!(stat_parent("garbage"), None);
    }

    #[test]
    fn gpu_memory_is_summed_over_the_games_processes() {
        let instances = [
            ("pid_100_luid_0x0_0x1_phys_0".to_string(), 3u64 << 30),
            ("pid_100_luid_0x0_0x2_phys_0".to_string(), 1 << 20),
            ("pid_101_luid_0x0_0x1_phys_0".to_string(), 1 << 30),
            ("pid_1000_luid_0x0_0x1_phys_0".to_string(), 7 << 30),
            ("_Total".to_string(), 99),
        ];
        assert_eq!(
            gpu_memory_of(&[100, 101], &instances),
            Some((4 << 30) + (1 << 20))
        );
        assert_eq!(gpu_memory_of(&[5], &instances), None);
        let mut peak = ProcessPeak {
            ram_bytes: Some(5),
            vram_bytes: None,
        };
        peak.merge(ProcessPeak {
            ram_bytes: Some(3),
            vram_bytes: Some(8),
        });
        assert_eq!(
            peak,
            ProcessPeak {
                ram_bytes: Some(5),
                vram_bytes: Some(8)
            }
        );
    }

    #[test]
    fn this_process_can_be_sampled() {
        let mut probe = ProcessProbe::new(std::process::id());
        probe.sample();
        if cfg!(target_os = "macos") {
            assert_eq!(probe.peak(), ProcessPeak::default());
        } else {
            assert!(probe.peak().ram_bytes.is_some_and(|bytes| bytes > 0));
        }
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "romevi-platform-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn binaries_are_recognised_by_their_first_bytes() {
        let dir = temp("kind");
        let pe = dir.join("a.exe");
        std::fs::write(&pe, b"MZ\x90\x00rest").unwrap();
        assert_eq!(binary_kind(&pe), Binary::Windows);
        let macho = dir.join("a");
        std::fs::write(&macho, [0xcf, 0xfa, 0xed, 0xfe, 0, 0, 0, 0]).unwrap();
        assert_eq!(binary_kind(&macho), Binary::Native);
        let fat = dir.join("b");
        std::fs::write(&fat, [0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 0]).unwrap();
        assert_eq!(binary_kind(&fat), Binary::Native);
        let script = dir.join("c.sh");
        std::fs::write(&script, b"#!/bin/sh\n").unwrap();
        assert_eq!(binary_kind(&script), Binary::Script);
        let other = dir.join("d.txt");
        std::fs::write(&other, b"hello").unwrap();
        assert_eq!(binary_kind(&other), Binary::Unknown);
        assert_eq!(binary_kind(&dir.join("missing")), Binary::Unknown);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_bundle_runs_the_program_inside_it() {
        let dir = temp("bundle");
        let app = dir.join("Game.app");
        let macos = app.join("Contents").join("MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::write(macos.join("game"), b"x").unwrap();
        let (program, cwd) = program_for(&app);
        assert_eq!(program, macos.join("game"));
        assert_eq!(cwd, Some(macos));
        let plain = dir.join("victory");
        std::fs::write(&plain, b"x").unwrap();
        assert_eq!(program_for(&plain), (plain.clone(), Some(dir.clone())));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_exe_suffix_follows_the_system() {
        let name = exe_name("victory");
        if cfg!(windows) {
            assert_eq!(name, "victory.exe");
        } else {
            assert_eq!(name, "victory");
        }
    }
}
