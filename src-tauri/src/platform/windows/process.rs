// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows programs: hidden consoles, setup and elevation, `taskkill`/`tasklist`, process trees and
//! peaks.

use std::path::Path;
use std::process::{Command, Stdio};

/// The exit code given for a setup that ended without one.
const NO_EXIT_CODE: i32 = -1;

/// How long a program asked to close has before it is ended.
const STOP_GRACE: std::time::Duration = std::time::Duration::from_secs(8);

/// The longest path Windows gives, in UTF-16 units.
const MAX_PATH_UNITS: usize = 32_768;

/// Runs a program without its console window flashing up.
pub(crate) fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

/// The commit limit and the commit in use, from GetPerformanceInfo (psapi.dll).
pub(crate) fn commit_charge() -> Option<crate::platform::CommitCharge> {
    use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    let mut info: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32;
    info.cb = size;
    if unsafe { GetPerformanceInfo(&mut info, size) } == 0 {
        return None;
    }
    crate::platform::commit_from_pages(info.CommitLimit, info.CommitTotal, info.PageSize)
}

/// See `platform::run_setup`. ERROR_ELEVATION_REQUIRED (740) means the setup's manifest asks
/// for administrator rights, which CreateProcess cannot give: PowerShell's `Start-Process
/// -Verb RunAs` asks the player through the system's prompt and waits. The program and its
/// command line reach PowerShell as environment variables, never inside its script.
pub(crate) fn run_setup(program: &Path, arguments: &str) -> Result<i32, String> {
    use std::os::windows::process::CommandExt;
    let mut direct = Command::new(program);
    direct.raw_arg(arguments);
    match direct.status() {
        Ok(status) => Ok(status.code().unwrap_or(NO_EXIT_CODE)),
        Err(error) if error.raw_os_error() == Some(crate::platform::ERROR_ELEVATION_REQUIRED) => {
            let mut shell = Command::new("powershell");
            shell.args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$p = Start-Process -FilePath $env:ROMEVI_SETUP -ArgumentList $env:ROMEVI_SETUP_ARGS -Verb RunAs -Wait -PassThru; exit $p.ExitCode",
            ]);
            shell
                .env("ROMEVI_SETUP", program)
                .env("ROMEVI_SETUP_ARGS", arguments);
            hide_window(&mut shell);
            shell
                .status()
                .map(|status| status.code().unwrap_or(NO_EXIT_CODE))
                .map_err(|error| error.to_string())
        }
        Err(error) => Err(error.to_string()),
    }
}

/// See `platform::run_elevated`: ShellExecuteExW with the `runas` verb, which shows Windows'
/// administrator prompt, then a wait on the process it started.
pub(crate) fn run_elevated(
    command: &Command,
    started: impl FnOnce(u32),
) -> Result<Option<std::process::ExitStatus>, String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::ExitStatusExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED};
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessId, WaitForSingleObject, INFINITE,
    };
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let verb = wide(OsStr::new("runas"));
    let file = wide(command.get_program());
    let arguments: Vec<String> = command
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let parameters = wide(OsStr::new(&command_line(&arguments)));
    let directory = command.get_current_dir().map(|dir| wide(dir.as_os_str()));
    // SAFETY: SHELLEXECUTEINFOW is plain data; all-zero is its empty value.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.lpDirectory = directory
        .as_ref()
        .map_or(std::ptr::null(), |dir| dir.as_ptr());
    info.nShow = SW_SHOWNORMAL;
    // SAFETY: every string is NUL-terminated and outlives the call; COM is set up for the
    // call as ShellExecuteEx asks, and torn down only if this call set it up.
    let (ok, error) = unsafe {
        let com = CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        let ok = ShellExecuteExW(&mut info) != 0;
        let error = GetLastError();
        if com >= 0 {
            CoUninitialize();
        }
        (ok, error)
    };
    if !ok {
        if error == ERROR_CANCELLED {
            return Ok(None);
        }
        return Err(std::io::Error::from_raw_os_error(error as i32).to_string());
    }
    let process = info.hProcess;
    if process.is_null() {
        return Err("Windows started the program but gave no handle to wait on.".into());
    }
    // SAFETY: `process` is the open handle ShellExecuteExW returned; it is closed once, here.
    let code = unsafe {
        started(GetProcessId(process));
        WaitForSingleObject(process, INFINITE);
        let mut code = 0u32;
        let read = GetExitCodeProcess(process, &mut code) != 0;
        CloseHandle(process);
        read.then_some(code)
    };
    let code = code.ok_or("Could not read the program's exit code.")?;
    Ok(Some(std::process::ExitStatus::from_raw(code)))
}

/// A command line from `arguments` that a Windows program splits back into them (the
/// Microsoft C runtime's rules: quotes around an argument with a space, tab or quote; a quote
/// escaped with a backslash; backslashes doubled only before a quote).
pub(super) fn command_line(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|arg| {
            if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
                return arg.clone();
            }
            let mut quoted = String::from('"');
            let mut backslashes = 0;
            for character in arg.chars() {
                match character {
                    '\\' => backslashes += 1,
                    '"' => {
                        quoted.push_str(&"\\".repeat(backslashes * 2 + 1));
                        quoted.push('"');
                        backslashes = 0;
                    }
                    _ => {
                        quoted.push_str(&"\\".repeat(backslashes));
                        quoted.push(character);
                        backslashes = 0;
                    }
                }
            }
            quoted.push_str(&"\\".repeat(backslashes * 2));
            quoted.push('"');
            quoted
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Ends every process whose program lives under `dir` (the game and the runner).
pub(crate) fn stop_programs_under(dir: &Path) {
    let folder = dir.display().to_string().replace('\'', "''");
    let script = format!(
        "Get-Process | Where-Object {{ $_.Path -and $_.Path.StartsWith('{folder}', [StringComparison]::OrdinalIgnoreCase) }} | Stop-Process -Force -ErrorAction SilentlyContinue"
    );
    let mut command = Command::new("powershell");
    command.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    hide_window(&mut command);
    let _ = command.status();
}

/// Whether a process whose program lives under `dir` runs; `true` when that cannot be told.
pub(crate) fn programs_running_under(dir: &Path) -> bool {
    // The trailing separator keeps `repos\a_b` from matching `repos\a_b2`.
    let folder =
        format!("{}\\", dir.display().to_string().trim_end_matches('\\')).replace('\'', "''");
    let script = format!(
        "@(Get-Process | Where-Object {{ $_.Path -and $_.Path.StartsWith('{folder}', [StringComparison]::OrdinalIgnoreCase) }}).Count"
    );
    let mut command = Command::new("powershell");
    command.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    command.stdin(Stdio::null()).stderr(Stdio::null());
    hide_window(&mut command);
    match command.output() {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse::<u32>()
            .map_or(true, |count| count > 0),
        _ => true,
    }
}

/// A window close first, so the game can save; forced only if it is still
/// running a few seconds later.
pub(crate) fn stop_program(pid: u32) {
    std::thread::spawn(move || {
        let pid = pid.to_string();
        let mut close = Command::new("taskkill");
        close.args(["/PID", &pid, "/T"]);
        hide_window(&mut close);
        let _ = close.status();
        std::thread::sleep(STOP_GRACE);
        let mut force = Command::new("taskkill");
        force.args(["/PID", &pid, "/T", "/F"]);
        hide_window(&mut force);
        let _ = force.status();
    });
}

/// The same for a program others were started by: only itself is closed, not what it started, which
/// may be this launcher.
pub(crate) fn close_program(pid: u32) {
    std::thread::spawn(move || {
        let ask = |force: bool| {
            let mut close = Command::new("taskkill");
            close.args(["/PID", &pid.to_string()]);
            if force {
                close.arg("/F");
            }
            hide_window(&mut close);
            let _ = close.status();
        };
        ask(false);
        std::thread::sleep(STOP_GRACE);
        if process_alive(pid) {
            ask(true);
        }
    });
}

/// Whether a ROME VI other than `me` runs, from tasklist's CSV output.
pub(crate) fn other_launcher_running(me: u32) -> Result<bool, String> {
    let mut command = Command::new("tasklist");
    command.args(["/FI", "IMAGENAME eq romevi.exe", "/FO", "CSV", "/NH"]);
    hide_window(&mut command);
    let output = command.output().map_err(|_| {
        "could not check whether ROME VI is running (tasklist failed), so Fix was not started"
            .to_string()
    })?;
    if !output.status.success() {
        return Err(
            "could not check whether ROME VI is running (tasklist failed), so Fix was not started"
                .into(),
        );
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text
        .lines()
        .filter_map(|line| line.split(',').nth(1))
        .filter_map(|pid| pid.trim().trim_matches('"').parse::<u32>().ok())
        .any(|pid| pid != me))
}

/// A game's memory, sampled: the peak working set of its process (kept open, so the peak can
/// still be read once it exited) and of the processes it started, and the dedicated video
/// memory Windows' `GPU Process Memory` counters give them.
pub(crate) struct ProcessProbe {
    pid: u32,
    handle: windows_sys::Win32::Foundation::HANDLE,
    /// The PDH query and its counter; 0 when the counters cannot be read.
    query: isize,
    counter: isize,
    /// Every process of the game's tree seen in a sample, the game's own first.
    pub(crate) seen: Vec<u32>,
}

impl ProcessProbe {
    pub(crate) fn new(pid: u32) -> Self {
        use windows_sys::Win32::System::Performance::{
            PdhAddEnglishCounterW, PdhCloseQuery, PdhOpenQueryW,
        };
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
        };
        // SAFETY: plain calls; a null handle or a 0 query is checked before every use.
        unsafe {
            let mut handle =
                OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
            if handle.is_null() {
                handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            }
            let (mut query, mut counter) = (0isize, 0isize);
            let path: Vec<u16> = "\\GPU Process Memory(*)\\Dedicated Usage"
                .encode_utf16()
                .chain(Some(0))
                .collect();
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                query = 0;
            } else if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                PdhCloseQuery(query);
                query = 0;
            }
            Self {
                pid,
                handle,
                query,
                counter,
                seen: vec![pid],
            }
        }
    }

    pub(crate) fn sample(&mut self) -> crate::platform::ProcessPeak {
        let tree = crate::platform::process_tree(self.pid, &process_parents());
        for pid in &tree {
            if !self.seen.contains(pid) {
                self.seen.push(*pid);
            }
        }
        let mut ram = peak_working_set(self.handle);
        for pid in tree.iter().skip(1) {
            ram = ram.max(peak_working_set_of(*pid));
        }
        crate::platform::ProcessPeak {
            ram_bytes: ram,
            vram_bytes: crate::platform::gpu_memory_of(&tree, &self.gpu_memory()),
        }
    }

    /// Every `GPU Process Memory` instance's dedicated usage now, in bytes.
    fn gpu_memory(&self) -> Vec<(String, u64)> {
        use windows_sys::Win32::System::Performance::{
            PdhCollectQueryData, PdhGetFormattedCounterArrayW, PDH_FMT_COUNTERVALUE_ITEM_W,
            PDH_FMT_LARGE, PDH_MORE_DATA,
        };
        if self.query == 0 {
            return Vec::new();
        }
        // SAFETY: the buffer is sized as PDH asks, 8-byte aligned, and the items it fills
        // (names included) live inside it until it is dropped at the end of this call.
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return Vec::new();
            }
            let (mut size, mut count) = (0u32, 0u32);
            let status = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_LARGE,
                &mut size,
                &mut count,
                std::ptr::null_mut(),
            );
            if status != PDH_MORE_DATA || size == 0 {
                return Vec::new();
            }
            let mut buffer = vec![0u64; (size as usize).div_ceil(std::mem::size_of::<u64>())];
            let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_LARGE,
                &mut size,
                &mut count,
                items,
            ) != 0
            {
                return Vec::new();
            }
            (0..count as usize)
                .filter_map(|i| {
                    let item = &*items.add(i);
                    // PDH_CSTATUS_VALID_DATA (0) and PDH_CSTATUS_NEW_DATA (1).
                    if item.FmtValue.CStatus > 1 || item.szName.is_null() {
                        return None;
                    }
                    let mut len = 0;
                    while *item.szName.add(len) != 0 {
                        len += 1;
                    }
                    let name =
                        String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, len));
                    let bytes = u64::try_from(item.FmtValue.Anonymous.largeValue).ok()?;
                    Some((name, bytes))
                })
                .collect()
        }
    }
}

impl Drop for ProcessProbe {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Performance::PdhCloseQuery;
        // SAFETY: both were opened by `new` and are closed once.
        unsafe {
            if !self.handle.is_null() {
                CloseHandle(self.handle);
            }
            if self.query != 0 {
                PdhCloseQuery(self.query);
            }
        }
    }
}

/// A process's peak working set, in bytes.
fn peak_working_set(handle: windows_sys::Win32::Foundation::HANDLE) -> Option<u64> {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    if handle.is_null() {
        return None;
    }
    // SAFETY: the counters are plain data, their size passed with them.
    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        counters.cb = size;
        (K32GetProcessMemoryInfo(handle, &mut counters, size) != 0)
            .then_some(counters.PeakWorkingSetSize as u64)
    }
}

fn peak_working_set_of(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };
    // SAFETY: the handle is checked, used and closed here.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
        if handle.is_null() {
            return None;
        }
        let peak = peak_working_set(handle);
        CloseHandle(handle);
        peak
    }
}

/// Every process with its parent's id, from a Toolhelp snapshot.
pub(crate) fn process_parents() -> Vec<(u32, u32)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let mut out = Vec::new();
    // SAFETY: the snapshot is checked and closed; each entry is plain data with its size set.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return out;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            out.push((entry.th32ProcessID, entry.th32ParentProcessID));
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    out
}

/// Every process with its program's file name (`larp-multiplayer.exe`), from a Toolhelp
/// snapshot: it lists processes that have no window too.
pub(crate) fn process_names() -> Vec<(u32, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let mut out = Vec::new();
    // SAFETY: the snapshot is checked and closed; each entry is plain data with its size set.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return out;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            let name = &entry.szExeFile;
            let length = name
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(name.len());
            out.push((
                entry.th32ProcessID,
                String::from_utf16_lossy(&name[..length]),
            ));
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    out
}

/// The program a process runs, by its id; None when it cannot be asked.
pub(crate) fn process_image(pid: u32) -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: the handle is checked and closed; the buffer's length is passed and updated.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buffer = vec![0u16; MAX_PATH_UNITS];
        let mut size = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut size) != 0;
        CloseHandle(handle);
        ok.then(|| std::ffi::OsString::from_wide(&buffer[..size as usize]).into())
    }
}

/// The id of a running process whose program is `exe` (case aside), if one runs.
pub(crate) fn pid_of_program(exe: &Path) -> Option<u32> {
    running(exe, |_| true)
}

/// The id of a running process of `exe` that process `parent` started; `parent` may have ended.
pub(crate) fn started_by(parent: u32, exe: &Path) -> Option<u32> {
    running(exe, |by| by == parent)
}

/// A running process of `exe` whose parent's id `is` right.
fn running(exe: &Path, is: impl Fn(u32) -> bool) -> Option<u32> {
    let want = exe.to_string_lossy().replace('/', "\\").to_lowercase();
    process_parents()
        .into_iter()
        .filter(|(pid, parent)| *pid != 0 && is(*parent))
        .map(|(pid, _)| pid)
        .find(|pid| {
            process_image(*pid).is_some_and(|image| image.to_string_lossy().to_lowercase() == want)
        })
}

/// Whether process `pid` still runs.
pub(crate) fn process_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: the handle is checked and closed.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        let read = GetExitCodeProcess(handle, &mut code) != 0;
        CloseHandle(handle);
        read && code == STILL_ACTIVE as u32
    }
}

/// Waits until process `pid` ends: its exit code, or none when it cannot be watched.
pub(crate) fn wait_for_exit(pid: u32) -> Option<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, WaitForSingleObject, INFINITE,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    };
    // SAFETY: the handle is checked and closed.
    unsafe {
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        let handle = OpenProcess(access, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut code = 0u32;
        let ended = WaitForSingleObject(handle, INFINITE) == WAIT_OBJECT_0
            && GetExitCodeProcess(handle, &mut code) != 0;
        CloseHandle(handle);
        ended.then_some(code)
    }
}

#[cfg(test)]
mod tests {
    use super::command_line;

    #[test]
    fn a_command_line_quotes_what_windows_would_split() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(command_line(&args(&["--fast", "-x"])), "--fast -x");
        assert_eq!(
            command_line(&args(&[r"C:\Games\My Game\", "", r#"say "hi""#])),
            r#""C:\Games\My Game\\" "" "say \"hi\"""#
        );
        assert_eq!(command_line(&args(&[r"a\\b"])), r"a\\b");
    }
}
