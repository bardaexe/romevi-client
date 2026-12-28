// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Programs: starting them hidden, the tools' `PATH`, the environment at start, their
//! process trees, stopping them, and elevation.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Whether a spawned program gets a console window. Windows: never (a
/// detached console would flash); elsewhere a console is not a thing.
pub(crate) fn hide_window(command: &mut Command) {
    #[cfg(windows)]
    super::windows::hide_window(command);
    #[cfg(not(windows))]
    let _ = command;
}

/// [`hide_window`] for a program the player waits for in a running game: it goes before the ordinary
/// programs from its first moment, as a runtime that prepares its shaders keeps every core busy.
pub(crate) fn hide_window_and_hurry(command: &mut Command) {
    #[cfg(windows)]
    super::windows::hide_window_and_hurry(command);
    #[cfg(not(windows))]
    hide_window(command);
}

/// This whole program goes before the ordinary ones: one that only answers a game.
pub(crate) fn hurry_program() {
    #[cfg(windows)]
    super::windows::hurry_program();
}

/// This thread goes before the ordinary ones: a game waits for what it does.
pub(crate) fn hurry_thread() {
    #[cfg(windows)]
    super::windows::hurry_thread();
}

/// This thread takes what the others leave: nobody waits for what it does.
pub(crate) fn let_others_first() {
    #[cfg(windows)]
    super::windows::let_others_first();
}

/// The folders the build tools are installed to. Empty on Windows (its
/// installers write the `PATH` themselves).
pub(crate) fn tool_dirs() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        super::macos::tool_dirs()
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
        if let Some(path) = super::macos::resolved_path(current.clone()) {
            std::env::set_var("PATH", path);
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        super::linux::keep_child_programs_out_of_the_appimage();
        super::linux::avoid_blank_webview();
    }
}

/// The command line (cli.rs): lets a run from a terminal print there. Windows' release build is
/// a GUI-subsystem program with no console of its own; elsewhere stdout is already the terminal.
pub(crate) fn attach_console() {
    #[cfg(windows)]
    super::windows::attach_console();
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
        super::windows::commit_charge()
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
        let max = |first: Option<u64>, second: Option<u64>| match (first, second) {
            (Some(first), Some(second)) => Some(first.max(second)),
            (first, second) => first.or(second),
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
    inner: super::windows::ProcessProbe,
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
            inner: super::windows::ProcessProbe::new(pid),
            #[cfg(all(unix, not(target_os = "macos")))]
            pid,
            peak: ProcessPeak::default(),
        }
    }

    pub(crate) fn sample(&mut self) {
        #[cfg(windows)]
        let now = self.inner.sample();
        #[cfg(all(unix, not(target_os = "macos")))]
        let now = super::linux::sample_process(self.pid);
        #[cfg(target_os = "macos")]
        let now = ProcessPeak::default();
        self.peak.merge(now);
    }

    pub(crate) fn peak(&self) -> ProcessPeak {
        self.peak
    }

    /// The processes of the game's tree the samples saw (Windows; elsewhere none): the game a
    /// start script runs is one of them.
    pub(crate) fn processes(&self) -> Vec<u32> {
        #[cfg(windows)]
        {
            self.inner.seen.clone()
        }
        #[cfg(not(windows))]
        {
            Vec::new()
        }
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
    let kilobytes: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kilobytes * BYTES_PER_KB)
}

/// Bytes in one of `/proc`'s kilobytes ("kB").
const BYTES_PER_KB: u64 = 1024;

/// The parent pid in a Linux `/proc/<pid>/stat` (after the program's name, which may hold spaces).
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
pub(crate) fn stat_parent(stat: &str) -> Option<u32> {
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(1)?.parse().ok()
}

/// Runs a Windows setup (or `msiexec`) and waits for it: its exit code. `arguments` is the
/// command line after the program, as the setup reads it (NSIS's `/D=` takes the rest of the
/// line unquoted, so it is passed as it is). A setup that asks for administrator rights is
/// started through the shell, which asks the player. Elsewhere an error: setups are Windows'.
pub(crate) fn run_setup(program: &Path, arguments: &str) -> Result<i32, String> {
    #[cfg(windows)]
    {
        super::windows::run_setup(program, arguments)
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
    cfg!(windows) && error.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED)
}

/// Windows' `ERROR_ELEVATION_REQUIRED`: the program asks for administrator rights.
pub(crate) const ERROR_ELEVATION_REQUIRED: i32 = 740;

/// Starts `command`'s program with administrator rights, as the shell's "Run as administrator"
/// does: Windows asks the player first. Its arguments and folder are passed; its environment
/// and output are not (Windows starts it apart from the launcher). `started` gets its process
/// id; then it is waited for. Ok(None) when the player said no. Elsewhere an error.
pub(crate) fn run_elevated(
    command: &Command,
    started: impl FnOnce(u32),
) -> Result<Option<std::process::ExitStatus>, String> {
    #[cfg(windows)]
    {
        super::windows::run_elevated(command, started)
    }
    #[cfg(not(windows))]
    {
        let _ = (command, started);
        Err("Starting a program as administrator is for Windows only.".into())
    }
}

/// Ends every program running from a folder (the game and the runner), so an
/// uninstall or a rollback can delete it.
pub(crate) fn stop_programs_under(dir: &Path) {
    #[cfg(windows)]
    {
        super::windows::stop_programs_under(dir);
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::stop_programs_under(dir);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        super::linux::stop_programs_under(dir);
    }
}

/// Starts `command` so [`stop_tree`] can end it with everything it starts: its own process
/// group on Unix; on Windows `taskkill /T` follows the children, and no console window shows.
pub(crate) fn own_process_group(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    super::windows::hide_window(command);
}

/// How long a process group asked to close (SIGTERM) has before it is ended (SIGKILL).
#[cfg(unix)]
const TREE_STOP_GRACE: std::time::Duration = std::time::Duration::from_secs(3);

/// Ends a program started with [`own_process_group`] and every program under it, at once (an
/// agent and the tools it runs). Never blocks the caller.
pub(crate) fn stop_tree(pid: u32) {
    #[cfg(windows)]
    {
        let mut taskkill = Command::new("taskkill");
        taskkill.args(["/PID", &pid.to_string(), "/T", "/F"]);
        super::windows::hide_window(&mut taskkill);
        let _ = taskkill.spawn();
    }
    #[cfg(unix)]
    {
        let group = format!("-{pid}");
        let _ = Command::new("kill").args(["-TERM", "--", &group]).status();
        std::thread::spawn(move || {
            std::thread::sleep(TREE_STOP_GRACE);
            let _ = Command::new("kill").args(["-KILL", "--", &group]).status();
        });
    }
}

/// Whether a program runs from a folder (a game the launcher did not start, or one
/// still open after it closed). Unknown counts as running, so nothing is deleted under it.
pub(crate) fn programs_running_under(dir: &Path) -> bool {
    #[cfg(windows)]
    {
        super::windows::programs_running_under(dir)
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::programs_running_under(dir)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        super::linux::programs_running_under(dir)
    }
}

/// Ends one program: a polite close first so the game can save, a forced one
/// seconds later if it is still there. Never blocks the caller.
pub(crate) fn stop_program(pid: u32) {
    #[cfg(windows)]
    {
        super::windows::stop_program(pid);
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::stop_program(pid);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        super::linux::stop_program(pid);
    }
}

/// `program` in `folder` with the rest of a command line as another program wrote it, quotes and all.
/// Windows only, as the games of other launchers are.
pub(crate) fn program_with_line(program: &Path, arguments: &str, folder: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(folder);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::raw_arg(&mut command, arguments);
    #[cfg(not(windows))]
    command.arg(arguments);
    command
}

/// Ends a program that may have started this one: a polite close, then a forced one, of itself
/// alone. Windows only, as the games of other launchers are.
pub(crate) fn close_program(pid: u32) {
    #[cfg(windows)]
    super::windows::close_program(pid);
    #[cfg(not(windows))]
    let _ = pid;
}

/// The program process `pid` runs, as Windows names it; none elsewhere.
pub(crate) fn program_of(pid: u32) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        super::windows::process_image(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// The id of a running process whose program is `exe`: a game another app (Vice Mods VI)
/// started from a build's folder. None off Windows, where that app does not run.
pub(crate) fn pid_of_program(exe: &Path) -> Option<u32> {
    #[cfg(windows)]
    {
        super::windows::pid_of_program(exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        None
    }
}

/// The id of a running process of `exe` that process `parent`, which may have ended, started: a
/// program that started itself again. Windows only, as the games of other launchers are.
pub(crate) fn started_by(parent: u32, exe: &Path) -> Option<u32> {
    #[cfg(windows)]
    {
        super::windows::started_by(parent, exe)
    }
    #[cfg(not(windows))]
    {
        let _ = (parent, exe);
        None
    }
}

/// Whether process `pid` still runs (Windows; elsewhere false, see [`pid_of_program`]).
pub(crate) fn process_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        super::windows::process_alive(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

/// Whether this program ends as soon as process `game` did, whatever it still has to do: both are in
/// a Windows job that its owner closes then, and that ends all that is left in it.
pub(crate) fn ends_with(game: u32) -> bool {
    #[cfg(windows)]
    {
        super::windows::ends_with(game)
    }
    #[cfg(not(windows))]
    {
        let _ = game;
        false
    }
}

/// Waits until process `pid` ends: its exit code. None when it cannot be told (Windows; elsewhere
/// always, see [`pid_of_program`]).
pub(crate) fn wait_for_exit(pid: u32) -> Option<i64> {
    #[cfg(windows)]
    {
        super::windows::wait_for_exit(pid).map(i64::from)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// Every running process with its program's file name, windowless ones included (Windows;
/// elsewhere none: a game there runs inside a runner, under the runner's names).
pub(crate) fn process_names() -> Vec<(u32, String)> {
    #[cfg(windows)]
    {
        super::windows::process_names()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Whether another launcher window runs besides this process.
pub(crate) fn other_launcher_running(me: u32) -> Result<bool, String> {
    #[cfg(windows)]
    {
        super::windows::other_launcher_running(me)
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::other_launcher_running(me)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        super::linux::other_launcher_running(me)
    }
}
