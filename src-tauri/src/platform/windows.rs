//! Windows: console hiding, `taskkill`/`tasklist`, drive letters, `fsutil`.

use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

pub(crate) fn is_reparse_point(metadata: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & 0x400 != 0
}

/// Runs a program without its console window flashing up.
pub(super) fn hide_window(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    c.creation_flags(CREATE_NO_WINDOW);
}

/// Opens a web link in the default browser with ShellExecuteW, the way the shell opens one.
/// `explorer.exe <link>` took a link it could not read as one (a long one, say) for a folder
/// and opened Documents (issue #104). The call runs on its own thread, set up for COM as
/// ShellExecute asks, and waits for the answer.
pub(super) fn open_url(url: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, file) = (wide("open"), wide(url));
    std::thread::spawn(move || {
        // SAFETY: both strings are NUL-terminated and outlive the call; COM is set up and
        // torn down on this thread alone.
        let code = unsafe {
            let com = CoInitializeEx(
                std::ptr::null(),
                (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            );
            let result = ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            ) as isize;
            if com >= 0 {
                CoUninitialize();
            }
            result
        };
        // Above 32 is success; the rest are error codes.
        if code > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecute error {code}"))
        }
    })
    .join()
    .unwrap_or_else(|_| Err("ShellExecute stopped".to_string()))
}

/// The commit limit and the commit in use, from GetPerformanceInfo (psapi.dll).
pub(super) fn commit_charge() -> Option<super::CommitCharge> {
    use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    let mut info: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32;
    info.cb = size;
    if unsafe { GetPerformanceInfo(&mut info, size) } == 0 {
        return None;
    }
    super::commit_from_pages(info.CommitLimit, info.CommitTotal, info.PageSize)
}

/// The main display's size in real pixels. Read from its display mode, which does not depend on
/// whether this process is DPI aware: the window is, but `--fix` runs without one, and there
/// `GetSystemMetrics` would give a scaled size (2560x1440 for a 4K screen at 150%).
pub(super) fn primary_screen() -> Option<(u32, u32)> {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS,
    };
    // SAFETY: DEVMODEW is plain data; dmSize tells the call which version of it is passed, and a
    // null device name means the display the system calls primary.
    let mode = unsafe {
        let mut mode: DEVMODEW = std::mem::zeroed();
        mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        (EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut mode) != 0)
            .then_some(mode)
    }?;
    let (width, height) = (mode.dmPelsWidth, mode.dmPelsHeight);
    (width > 0 && height > 0).then_some((width, height))
}

/// Free bytes on the volume holding `dir`, read with `fsutil`.
pub(super) fn free_bytes(dir: &Path) -> Option<u64> {
    let drive: String = dir
        .components()
        .take(2)
        .collect::<PathBuf>()
        .display()
        .to_string();
    let mut c = Command::new("fsutil");
    c.args(["volume", "diskfree", &drive]);
    hide_window(&mut c);
    let output = c.output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let after = text.lines().next()?.split(':').nth(1)?;
    let digits: String = after
        .split('(')
        .next()?
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

/// See `platform::run_setup`. ERROR_ELEVATION_REQUIRED (740) means the setup's manifest asks
/// for administrator rights, which CreateProcess cannot give: PowerShell's `Start-Process
/// -Verb RunAs` asks the player through the system's prompt and waits. The program and its
/// command line reach PowerShell as environment variables, never inside its script.
pub(super) fn run_setup(program: &Path, arguments: &str) -> Result<i32, String> {
    use std::os::windows::process::CommandExt;
    let mut direct = Command::new(program);
    direct.raw_arg(arguments);
    match direct.status() {
        Ok(status) => Ok(status.code().unwrap_or(-1)),
        Err(error) if error.raw_os_error() == Some(740) => {
            let mut shell = Command::new("powershell");
            shell.args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$p = Start-Process -FilePath $env:VILAUNCHER_SETUP -ArgumentList $env:VILAUNCHER_SETUP_ARGS -Verb RunAs -Wait -PassThru; exit $p.ExitCode",
            ]);
            shell
                .env("VILAUNCHER_SETUP", program)
                .env("VILAUNCHER_SETUP_ARGS", arguments);
            hide_window(&mut shell);
            shell
                .status()
                .map(|status| status.code().unwrap_or(-1))
                .map_err(|error| error.to_string())
        }
        Err(error) => Err(error.to_string()),
    }
}

/// Ends every process whose program lives under `dir` (the game and the runner).
pub(super) fn stop_programs_under(dir: &Path) {
    let folder = dir.display().to_string().replace('\'', "''");
    let script = format!(
        "Get-Process | Where-Object {{ $_.Path -and $_.Path.StartsWith('{folder}', [StringComparison]::OrdinalIgnoreCase) }} | Stop-Process -Force -ErrorAction SilentlyContinue"
    );
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    hide_window(&mut c);
    let _ = c.status();
}

/// A window close first, so the game can save; forced only if it is still
/// running a few seconds later.
pub(super) fn stop_program(pid: u32) {
    std::thread::spawn(move || {
        let pid = pid.to_string();
        let mut close = Command::new("taskkill");
        close.args(["/PID", &pid, "/T"]);
        hide_window(&mut close);
        let _ = close.status();
        std::thread::sleep(std::time::Duration::from_secs(8));
        let mut force = Command::new("taskkill");
        force.args(["/PID", &pid, "/T", "/F"]);
        hide_window(&mut force);
        let _ = force.status();
    });
}

/// Whether a VILauncher other than `me` runs, from tasklist's CSV output.
pub(super) fn other_launcher_running(me: u32) -> Result<bool, String> {
    let mut command = Command::new("tasklist");
    command.args(["/FI", "IMAGENAME eq VILauncher.exe", "/FO", "CSV", "/NH"]);
    hide_window(&mut command);
    let output = command.output().map_err(|_| {
        "could not check whether VILauncher is running (tasklist failed), so Fix was not started"
            .to_string()
    })?;
    if !output.status.success() {
        return Err("could not check whether VILauncher is running (tasklist failed), so Fix was not started".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text
        .lines()
        .filter_map(|line| line.split(',').nth(1))
        .filter_map(|pid| pid.trim().trim_matches('"').parse::<u32>().ok())
        .any(|pid| pid != me))
}

/// The command line (cli.rs): the release build is a GUI-subsystem program, so a terminal that
/// starts it gives it no stdout. Attaches to the parent's console and points the missing
/// standard handles at it. Handles that go somewhere already (the agent tool's pipe, a file,
/// the debug build's own console) are left alone.
pub(super) fn attach_console() {
    use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, GetFileType, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_UNKNOWN,
        OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Console::{
        AttachConsole, GetStdHandle, SetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE,
        STD_HANDLE, STD_OUTPUT_HANDLE,
    };
    // SAFETY: plain Win32 calls on this process's own standard handles.
    let missing = |id: STD_HANDLE| unsafe {
        let handle = GetStdHandle(id);
        handle.is_null()
            || handle == INVALID_HANDLE_VALUE
            || GetFileType(handle) == FILE_TYPE_UNKNOWN
    };
    let ids = [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];
    if !ids.iter().any(|&id| missing(id)) {
        return;
    }
    // SAFETY: as above; a process without a parent console just gets 0 back.
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } == 0 {
        return;
    }
    let name: Vec<u16> = "CONOUT$".encode_utf16().chain([0]).collect();
    // SAFETY: `name` is a NUL-terminated wide string that outlives the call.
    let console = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if console == INVALID_HANDLE_VALUE {
        return;
    }
    for id in ids {
        if missing(id) {
            // SAFETY: `console` is a valid handle this process keeps open until it exits.
            unsafe { SetStdHandle(id, console) };
        }
    }
}

/// Every connected drive, C: to Z:.
pub(super) fn game_search_roots() -> Vec<PathBuf> {
    (b'C'..=b'Z')
        .map(|letter| PathBuf::from(format!("{}:\\", letter as char)))
        .filter(|root| root.is_dir())
        .collect()
}

/// The same folder on another drive (an external SSD that came back as F:
/// instead of E:), for a folder whose drive letter changed.
pub(super) fn moved_folder_candidates(_saved: &Path, tail: &Path) -> Vec<PathBuf> {
    (b'A'..=b'Z')
        .map(|letter| PathBuf::from(format!("{}:\\", letter as char)))
        .map(|root| root.join(tail))
        .collect()
}

/// Whether the drive a folder is on is connected. A folder without a drive
/// letter counts as connected.
pub(super) fn drive_connected(dir: &Path) -> bool {
    match dir.components().next() {
        Some(Component::Prefix(_)) => dir.components().take(2).collect::<PathBuf>().exists(),
        _ => true,
    }
}

/// Every Visual Studio install folder: the installer's own list, else the usual folders.
fn vs_roots() -> Vec<PathBuf> {
    fn env_path(var: &str) -> Option<PathBuf> {
        std::env::var_os(var).map(PathBuf::from)
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(pf86) = env_path("ProgramFiles(x86)") {
        let vswhere = pf86
            .join("Microsoft Visual Studio")
            .join("Installer")
            .join("vswhere.exe");
        if vswhere.is_file() {
            let mut c = Command::new(vswhere);
            c.args(["-all", "-products", "*", "-property", "installationPath"]);
            hide_window(&mut c);
            if let Ok(o) = c.output() {
                roots.extend(
                    String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(PathBuf::from),
                );
            }
        }
    }
    for base in [env_path("ProgramFiles"), env_path("ProgramFiles(x86)")]
        .into_iter()
        .flatten()
    {
        let vs = base.join("Microsoft Visual Studio");
        for year in std::fs::read_dir(&vs).into_iter().flatten().flatten() {
            for edition in std::fs::read_dir(year.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                roots.push(edition.path());
            }
        }
    }
    roots
}

/// Whether a Visual Studio install has the 64-bit C++ linker in it.
fn has_linker(root: &Path) -> bool {
    std::fs::read_dir(root.join("VC").join("Tools").join("MSVC"))
        .into_iter()
        .flatten()
        .flatten()
        .any(|v| {
            v.path()
                .join("bin")
                .join("Hostx64")
                .join("x64")
                .join("link.exe")
                .is_file()
        })
}

/// Whether the Windows SDK's 64-bit libraries are on this PC (`kernel32.lib` in
/// `Windows Kits\10\Lib\<version>\um\x64`). Visual Studio can have the C++ linker without
/// them, and then every Rust build fails with LNK1181 "cannot open input file 'kernel32.lib'".
fn windows_sdk_installed() -> bool {
    [
        std::env::var_os("ProgramFiles(x86)"),
        std::env::var_os("ProgramFiles"),
    ]
    .into_iter()
    .flatten()
    .map(|base| {
        PathBuf::from(base)
            .join("Windows Kits")
            .join("10")
            .join("Lib")
    })
    .flat_map(|lib| std::fs::read_dir(lib).into_iter().flatten().flatten())
    .any(|v| {
        v.path()
            .join("um")
            .join("x64")
            .join("kernel32.lib")
            .is_file()
    })
}

/// Whether a Visual Studio install (any edition, Build Tools too) has the
/// 64-bit C++ linker, and the Windows SDK it links against is there.
pub(super) fn build_tools_installed() -> bool {
    vs_roots().iter().any(|root| has_linker(root))
        && windows_sdk_installed()
        && developer_lib_links()
}

/// Whether the developer environment builds use (see [`msvc_env`]) finds `kernel32.lib` in
/// its LIB folders. vcvars64.bat can pick a Windows SDK version without its libraries while
/// another version has them, and then every build failed with LNK1181 although the tools
/// looked ready (#208). An environment that fails is read again at the next look, so an SDK
/// installed meanwhile counts. True when there is no such environment to check.
fn developer_lib_links() -> bool {
    let Some(vars) = msvc_env() else {
        return true;
    };
    let lib = vars
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("LIB"))
        .map(|(_, value)| value.as_str())
        .unwrap_or("");
    let links = lib_has(lib, "kernel32.lib");
    if !links {
        forget_msvc_env();
    }
    links
}

/// Whether one of the `;`-separated folders in `lib` holds `file`.
pub(super) fn lib_has(lib: &str, file: &str) -> bool {
    lib.split(';')
        .map(str::trim)
        .filter(|dir| !dir.is_empty())
        .any(|dir| Path::new(dir).join(file).is_file())
}

/// The `vcvars64.bat` of a Visual Studio install.
fn vcvars(root: &Path) -> PathBuf {
    root.join("VC")
        .join("Auxiliary")
        .join("Build")
        .join("vcvars64.bat")
}

/// The last [`msvc_env`] answer; `None` until read, and again after [`forget_msvc_env`].
type MsvcEnv = Option<Vec<(String, String)>>;
static MSVC_ENV: std::sync::Mutex<Option<MsvcEnv>> = std::sync::Mutex::new(None);

/// The environment of a developer prompt for the 64-bit C++ tools (`vcvars64.bat`),
/// read once until [`forget_msvc_env`]. Rust links through `link.exe` on the `PATH` and
/// needs the Windows SDK's library folders in `LIB`; a program started from a plain shell
/// has neither, so the build fails with "linker `link.exe` not found" even though Visual
/// Studio is there.
pub(super) fn msvc_env() -> Option<Vec<(String, String)>> {
    let mut cached = MSVC_ENV.lock().unwrap();
    if let Some(env) = cached.as_ref() {
        return env.clone();
    }
    // The first install whose vcvars64.bat runs: a broken one does not hide a working one.
    let env = vs_roots()
        .into_iter()
        .filter(|root| has_linker(root) && vcvars(root).is_file())
        .find_map(|root| read_vcvars(&vcvars(&root)));
    *cached = Some(env.clone());
    env
}

/// Reads [`msvc_env`] again next time: the C++ tools or the Windows SDK were installed
/// (or removed) since. Without it, tools installed while the launcher runs stay unseen
/// by every build until it restarts: no linker on the PATH (#61), or a LIB without the
/// SDK's folders, so LNK1181 'kernel32.lib' (#87, #208).
pub(super) fn forget_msvc_env() {
    *MSVC_ENV.lock().unwrap() = None;
}

fn read_vcvars(bat: &Path) -> Option<Vec<(String, String)>> {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new("cmd");
    c.raw_arg(format!("/d /c \"call \"{}\" >nul && set\"", bat.display()))
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    hide_window(&mut c);
    let output = c.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let vars: Vec<(String, String)> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| !key.is_empty() && !key.starts_with('='))
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    (vars.iter().any(|(k, _)| k.eq_ignore_ascii_case("PATH"))).then_some(vars)
}

/// The Visual Studio Installer, which adds components to an install that is already there.
fn vs_installer() -> Option<PathBuf> {
    let setup = PathBuf::from(std::env::var_os("ProgramFiles(x86)")?)
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("setup.exe");
    setup.is_file().then_some(setup)
}

/// The Visual Studio Installer's arguments that add the C++ tools and the Windows SDK to the
/// install at `root`. Build Tools has the "C++ build tools" workload, the other editions
/// "Desktop development with C++"; their recommended parts include the Windows SDK, which
/// Rust links against (`kernel32.lib`). `--norestart` keeps a passive install from
/// restarting the PC by itself.
pub(super) fn cpp_modify_args(root: &Path) -> Vec<String> {
    let workload = if is_build_tools(root) {
        "Microsoft.VisualStudio.Workload.VCTools"
    } else {
        "Microsoft.VisualStudio.Workload.NativeDesktop"
    };
    [
        "modify",
        "--installPath",
        &root.display().to_string(),
        "--add",
        workload,
        "--add",
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
        "--includeRecommended",
        "--passive",
        "--norestart",
    ]
    .iter()
    .map(|arg| arg.to_string())
    .collect()
}

/// Whether the install at `root` is Visual Studio Build Tools (`...\2022\BuildTools`).
fn is_build_tools(root: &Path) -> bool {
    root.file_name()
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("BuildTools"))
}

/// A PowerShell line that starts `program` with `args` as administrator (Windows asks for
/// permission), waits for it and exits with its exit code.
pub(super) fn elevated_script(program: &Path, args: &[String]) -> String {
    let quote = |text: &str| format!("'{}'", text.replace('\'', "''"));
    // Start-Process joins the list with spaces: an argument with a space keeps its quotes.
    let list: Vec<String> = args
        .iter()
        .map(|arg| {
            if arg.contains(' ') {
                quote(&format!("\"{arg}\""))
            } else {
                quote(arg)
            }
        })
        .collect();
    format!(
        "$p = Start-Process -FilePath {} -ArgumentList @({}) -Verb RunAs -Wait -PassThru; exit $p.ExitCode",
        quote(&program.display().to_string()),
        list.join(",")
    )
}

/// The command that adds the C++ tools and the Windows SDK to a Visual Studio install that
/// is already there (Build Tools first), as administrator. winget cannot: for an installed
/// package it answers "no newer version" (0x8A15002B) and never passes the components on,
/// so the SDK stayed missing (#87, #208). None without an install or its installer.
pub(super) fn add_cpp_tools_command() -> Option<Command> {
    let setup = vs_installer()?;
    // A Visual Studio install has Common7; the folder walk also finds the Installer's own.
    let mut roots: Vec<PathBuf> = vs_roots()
        .into_iter()
        .filter(|root| root.join("Common7").is_dir())
        .collect();
    roots.dedup();
    let root = roots
        .iter()
        .find(|root| is_build_tools(root))
        .or_else(|| roots.first())?
        .clone();
    let script = elevated_script(&setup, &cpp_modify_args(&root));
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut c = Command::new(crate::system::windows::powershell());
    c.args([
        "-NoLogo",
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-EncodedCommand",
        &crate::system::windows::base64(&utf16),
    ]);
    Some(c)
}

/// Unused on Windows but kept so both modules have the same helpers.
#[allow(dead_code)]
pub(super) fn silence(c: &mut Command) {
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
}

/// A game's memory, sampled: the peak working set of its process (kept open, so the peak can
/// still be read once it exited) and of the processes it started, and the dedicated video
/// memory Windows' `GPU Process Memory` counters give them.
pub(super) struct ProcessProbe {
    pid: u32,
    handle: windows_sys::Win32::Foundation::HANDLE,
    /// The PDH query and its counter; 0 when the counters cannot be read.
    query: isize,
    counter: isize,
}

impl ProcessProbe {
    pub(super) fn new(pid: u32) -> Self {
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
            }
        }
    }

    pub(super) fn sample(&mut self) -> super::ProcessPeak {
        let tree = super::process_tree(self.pid, &process_parents());
        let mut ram = peak_working_set(self.handle);
        for pid in tree.iter().skip(1) {
            ram = ram.max(peak_working_set_of(*pid));
        }
        super::ProcessPeak {
            ram_bytes: ram,
            vram_bytes: super::gpu_memory_of(&tree, &self.gpu_memory()),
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
            let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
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
fn process_parents() -> Vec<(u32, u32)> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_tools_get_their_workload_and_other_editions_the_desktop_one() {
        let args = cpp_modify_args(Path::new(
            r"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools",
        ));
        assert_eq!(args[0], "modify");
        assert!(args.contains(&"Microsoft.VisualStudio.Workload.VCTools".to_string()));
        assert!(args.contains(&"--includeRecommended".to_string()));
        assert!(args.contains(&"--norestart".to_string()));
        let args = cpp_modify_args(Path::new(
            r"C:\Program Files\Microsoft Visual Studio\18\Community",
        ));
        assert!(args.contains(&"Microsoft.VisualStudio.Workload.NativeDesktop".to_string()));
        assert!(!args.contains(&"Microsoft.VisualStudio.Workload.VCTools".to_string()));
    }

    #[test]
    fn the_elevated_line_keeps_a_path_with_spaces_in_one_argument() {
        let line = elevated_script(
            Path::new(r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\setup.exe"),
            &[
                "modify".into(),
                "--installPath".into(),
                r"C:\Program Files\Visual Studio's\Community".into(),
            ],
        );
        assert!(line.starts_with(
            r"$p = Start-Process -FilePath 'C:\Program Files (x86)\Microsoft Visual Studio\Installer\setup.exe'"
        ));
        assert!(
            line.contains(
                r#"-ArgumentList @('modify','--installPath','"C:\Program Files\Visual Studio''s\Community"')"#
            ),
            "{line}"
        );
        assert!(line.contains("-Verb RunAs -Wait -PassThru; exit $p.ExitCode"));
    }

    #[test]
    fn a_lib_path_without_kernel32_does_not_link() {
        let dir = std::env::temp_dir().join(format!("vil-lib-{}", std::process::id()));
        let um = dir.join("um");
        std::fs::create_dir_all(&um).unwrap();
        let lib = format!("{};{};", dir.join("ucrt").display(), um.display());
        assert!(!lib_has(&lib, "kernel32.lib"));
        std::fs::write(um.join("kernel32.lib"), b"").unwrap();
        assert!(lib_has(&lib, "kernel32.lib"));
        assert!(!lib_has("", "kernel32.lib"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
