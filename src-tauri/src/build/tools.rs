// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Git, Rust (cargo) and the build tools that building a project needs:
//! found on the `PATH` or in the folders their installers use (a `PATH`
//! changed after the launcher started does not reach programs started before
//! it), and put on this PC with the system's own installer when the player
//! asks: winget on Windows, Xcode Command Line Tools and rustup on macOS.
//! Elsewhere the player installs them with the system's package manager.

use crate::platform;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

#[derive(Clone, Default, Debug)]
pub struct Tools {
    pub git: Option<PathBuf>,
    pub cargo: Option<PathBuf>,
    /// The C++ build tools (MSVC) on Windows, Xcode Command Line Tools on
    /// macOS, the system C compiler elsewhere. Rust needs their linker.
    pub clt: bool,
}

impl Tools {
    pub fn ready(&self) -> bool {
        self.git.is_some() && self.cargo.is_some() && self.clt
    }

    /// What is missing, for people.
    pub fn missing(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if !self.clt {
            missing.push(BUILD_TOOLS);
        }
        if self.git.is_none() {
            missing.push("Git");
        }
        if self.cargo.is_none() {
            missing.push("Rust");
        }
        missing
    }
}

/// What the build tools are called on this system: what Rust links with.
#[cfg(windows)]
pub const BUILD_TOOLS: &str = msg_str!("C++ build tools");
#[cfg(target_os = "macos")]
pub const BUILD_TOOLS: &str = msg_str!("Xcode Command Line Tools");
#[cfg(all(unix, not(target_os = "macos")))]
pub const BUILD_TOOLS: &str = msg_str!("C compiler");

/// The last look, shared with the build commands.
static FOUND: Mutex<Option<Tools>> = Mutex::new(None);

/// A Cargo folder of the launcher's own, used in place of `~/.cargo` when Windows refuses
/// access to that one's downloads (#246). Set for the rest of the session once needed.
static CARGO_HOME: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Builds from now on keep Cargo's downloads in `dir` (see [`CARGO_HOME`]).
pub fn use_cargo_home(dir: PathBuf) {
    *CARGO_HOME.lock().unwrap() = Some(dir);
}

/// The Cargo folder the launcher's builds use instead of the player's, if any.
pub fn cargo_home_override() -> Option<PathBuf> {
    CARGO_HOME.lock().unwrap().clone()
}

/// The player's own Cargo folder: `CARGO_HOME`, else `~/.cargo`.
pub fn player_cargo_home() -> Option<PathBuf> {
    env_path("CARGO_HOME").or_else(|| {
        env_path(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(|home| home.join(".cargo"))
    })
}

/// Whether the launcher can write in Cargo's download folders under `cargo_home`
/// (`registry`, its `index` and `cache` folders and the first few folders in them; made
/// when missing). A folder made by another account, or by an installer run as
/// administrator, can refuse it (#246).
pub fn cargo_home_writable(cargo_home: &Path) -> bool {
    /// How many folders in `index` and in `cache` are tried.
    const FOLDERS_TRIED: usize = 4;
    let registry = cargo_home.join("registry");
    let mut folders = vec![registry.clone()];
    for sub in ["index", "cache"] {
        let dir = registry.join(sub);
        if let Ok(entries) = std::fs::read_dir(&dir) {
            folders.extend(
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| path.is_dir())
                    .take(FOLDERS_TRIED),
            );
        }
        folders.push(dir);
    }
    folders.iter().all(|dir| {
        let probe = dir.join(".romevi-write-probe");
        let ok = std::fs::create_dir_all(dir).is_ok() && std::fs::write(&probe, b"probe").is_ok();
        let _ = std::fs::remove_file(&probe);
        ok
    })
}

pub fn current() -> Option<Tools> {
    FOUND.lock().unwrap().clone()
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

fn answers(program: &Path) -> bool {
    let mut probe = Command::new(program);
    probe
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    platform::hide_window(&mut probe);
    probe.status().map(|s| s.success()).unwrap_or(false)
}

/// `name` on the PATH, else the first of `places` that exists and answers.
fn find(name: &str, places: &[Option<PathBuf>]) -> Option<PathBuf> {
    if answers(Path::new(name)) {
        return Some(PathBuf::from(name));
    }
    places
        .iter()
        .flatten()
        .find(|p| p.is_file() && answers(p))
        .cloned()
}

/// Where Git's installers put it, for when it is not on the `PATH`.
fn git_places() -> Vec<Option<PathBuf>> {
    #[cfg(windows)]
    {
        let program_files = env_path("ProgramFiles");
        let program_files_x86 = env_path("ProgramFiles(x86)");
        let local = env_path("LOCALAPPDATA");
        vec![
            program_files.map(|p| p.join("Git").join("cmd").join("git.exe")),
            program_files_x86.map(|p| p.join("Git").join("cmd").join("git.exe")),
            local.map(|p| p.join("Programs").join("Git").join("cmd").join("git.exe")),
        ]
    }
    #[cfg(not(windows))]
    {
        vec![
            Some(PathBuf::from("/opt/homebrew/bin/git")),
            Some(PathBuf::from("/usr/local/bin/git")),
            Some(PathBuf::from("/usr/bin/git")),
        ]
    }
}

/// rustup's folder (`CARGO_HOME`, else `~/.cargo`), which a desktop session's
/// `PATH` often lacks, then Homebrew's on macOS.
fn cargo_places(program: &str) -> Vec<Option<PathBuf>> {
    let name = platform::exe_name(program);
    let home = env_path(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    let mut places = vec![
        env_path("CARGO_HOME").map(|p| p.join("bin").join(&name)),
        home.map(|p| p.join(".cargo").join("bin").join(&name)),
    ];
    if cfg!(target_os = "macos") {
        places.push(Some(PathBuf::from("/opt/homebrew/bin").join(&name)));
    }
    places
}

/// Looks for the tools now.
pub fn detect() -> Tools {
    let tools = Tools {
        git: find("git", &git_places()),
        cargo: find("cargo", &cargo_places("cargo")),
        clt: platform::build_tools_installed(),
    };
    let mut found = FOUND.lock().unwrap();
    // The C++ tools or the Windows SDK came (or went) since the last look: builds read the
    // developer environment again instead of the one from before (#61, #208).
    if found.as_ref().is_some_and(|before| before.clt != tools.clt) {
        platform::forget_msvc_env();
        platform::forget_build_env();
    }
    *found = Some(tools.clone());
    tools
}

/// A command for a tool, by the path it was found at, with the tools'
/// folders first on its PATH (cargo runs rustc and git from there).
fn command(path: Option<PathBuf>, name: &str) -> Command {
    let program = path.unwrap_or_else(|| PathBuf::from(name));
    let mut tool = Command::new(&program);
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(tools) = current() {
        for path in [tools.git, tools.cargo].into_iter().flatten() {
            if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
                dirs.push(dir.to_path_buf());
            }
        }
    }
    // The found tools first, then whatever the system had, then the standard
    // tool folders (macOS needs the last: a GUI app inherits a short `PATH`).
    // On Windows with Visual Studio, the developer environment's own variables and PATH
    // (its linker folder, and the library folders in LIB) come first.
    let msvc = platform::msvc_env();
    if let Some(vars) = &msvc {
        for (key, value) in vars {
            if !key.eq_ignore_ascii_case("PATH") {
                tool.env(key, value);
            }
        }
    }
    let base_path = msvc
        .as_ref()
        .and_then(|vars| {
            vars.iter()
                .find(|(key, _)| key.eq_ignore_ascii_case("PATH"))
        })
        .map(|(_, value)| std::ffi::OsString::from(value))
        .or_else(|| std::env::var_os("PATH"));
    let mut value = if dirs.is_empty() {
        base_path
    } else {
        if let Some(path) = &base_path {
            dirs.extend(std::env::split_paths(path));
        }
        std::env::join_paths(dirs).ok()
    };
    value = platform::with_tool_dirs(value);
    if let Some(value) = value {
        tool.env("PATH", value);
    }
    // macOS: the SDK for C code a crate builds (#450).
    for (key, value) in platform::build_env() {
        tool.env(key, value);
    }
    if let Some(home) = cargo_home_override() {
        tool.env("CARGO_HOME", home);
    }
    tool
}

/// Git for the launcher's own folders. They are trusted whoever owns them: a workspace on
/// a drive that records no owner (exFAT, FAT32, some network shares) or one made by another
/// Windows account makes git refuse every command with "detected dubious ownership" and exit
/// code 128 (#323). `-c` reaches the git processes this one starts (submodules) too.
pub fn git() -> Command {
    let mut git = command(current().and_then(|t| t.git), "git");
    git.args(SAFE_DIRECTORY);
    if SYSTEM_CERTIFICATES.load(std::sync::atomic::Ordering::Relaxed) {
        git.args(platform::git_system_certificates());
    }
    git
}

/// The arguments every [`git`] command starts with: trust the folder it works in.
const SAFE_DIRECTORY: [&str; 2] = ["-c", "safe.directory=*"];

/// Whether git checks servers' certificates against the system's own store, for the rest of
/// this session (see [`use_system_certificates`]).
static SYSTEM_CERTIFICATES: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Makes every later [`git`] check certificates against the system's own store (Windows'
/// certificate store, through git's schannel backend), after a download failed with
/// [`certificate_problem`] (#360). Git for Windows otherwise uses its own list, which lacks the
/// root an antivirus or a company proxy that inspects secure connections adds to Windows.
/// `true` when this switched it on now; `false` when it was on already or the system has no
/// such choice (macOS and Linux git already use the system's list).
pub fn use_system_certificates() -> bool {
    !platform::git_system_certificates().is_empty()
        && !SYSTEM_CERTIFICATES.swap(true, std::sync::atomic::Ordering::Relaxed)
}

/// Whether a failed git download could not check the server's certificate: "SSL certificate
/// problem: unable to get local issuer certificate" (#360) and its kin. Usually an antivirus,
/// firewall or proxy that inspects secure connections with its own certificate.
pub fn certificate_problem<S: AsRef<str>>(lines: &[S]) -> bool {
    const NEEDLES: [&str; 5] = [
        "ssl certificate problem",
        "server certificate verification failed",
        "certificate verify failed",
        // Windows' own backend (schannel) on a root it does not trust.
        "certgetcertificatechain trust error",
        "sec_e_untrusted_root",
    ];
    lines.iter().any(|line| {
        let line = line.as_ref().to_ascii_lowercase();
        NEEDLES.iter().any(|needle| line.contains(needle))
    })
}

pub fn cargo() -> Command {
    command(current().and_then(|t| t.cargo), "cargo")
}

/// Cargo for building the project in `workspace`. A project that pins its Rust version in
/// `rust-toolchain.toml` (or `rust-toolchain`) is built with rustup's own cargo, which reads
/// that file and fetches the pinned version, and without an inherited `RUSTUP_TOOLCHAIN`,
/// which would win over the file. A cargo found first on the PATH can be another install that
/// ignores the pin and builds with an older Rust than the project needs (#196).
pub fn cargo_for(workspace: &Path) -> Command {
    let proxy = if pins_toolchain(workspace) {
        rustup().and_then(|rustup| rustup_cargo(&rustup))
    } else {
        None
    };
    let pinned = proxy.is_some();
    let mut cargo = command(proxy.or_else(|| current().and_then(|t| t.cargo)), "cargo");
    if pinned {
        cargo.env_remove("RUSTUP_TOOLCHAIN");
    }
    cargo
}

/// Whether `dir` or a folder above it pins the Rust toolchain, as rustup looks for it.
pub(crate) fn pins_toolchain(dir: &Path) -> bool {
    dir.ancestors()
        .any(|d| d.join("rust-toolchain.toml").is_file() || d.join("rust-toolchain").is_file())
}

/// The cargo rustup installs beside itself (its proxy, which honours a toolchain file).
fn rustup_cargo(rustup: &Path) -> Option<PathBuf> {
    let dir = match rustup.parent().filter(|d| !d.as_os_str().is_empty()) {
        Some(dir) => dir.to_path_buf(),
        // Found by name on the PATH: its usual folder is where the proxies are.
        None => cargo_places("rustup")
            .into_iter()
            .flatten()
            .find(|p| p.is_file())?
            .parent()?
            .to_path_buf(),
    };
    let cargo = dir.join(platform::exe_name("cargo"));
    cargo.is_file().then_some(cargo)
}

/// `rustc`, from the folder cargo (else rustup) was found in: rustup's proxies sit side by
/// side.
pub fn rustc() -> Command {
    let beside = current()
        .and_then(|t| t.cargo)
        .or_else(rustup)
        .map(|found| found.with_file_name(platform::exe_name("rustc")));
    command(beside, "rustc")
}

/// What is wrong with the Rust toolchain, from rustup's or rustc's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolchainProblem {
    /// rustup is installed but no toolchain is its default (#183, and rustup from a Linux
    /// package manager, #189).
    NoDefault,
    /// The toolchain's files are incomplete, from an interrupted install (#163).
    Broken(String),
    /// The toolchain a project asks for (rust-toolchain.toml) is not installed.
    NotInstalled(String),
}

/// The text between the quotes after `marker` in `text`: `'name'`, `` `name` `` or `"name"`.
fn quoted_after(text: &str, marker: &str) -> Option<String> {
    let quotes = ['\'', '`', '"'];
    let rest = &text[text.find(marker)? + marker.len()..];
    let rest = rest.trim_start().strip_prefix(quotes)?;
    let end = rest.find(quotes)?;
    Some(rest[..end].trim().to_owned()).filter(|name| !name.is_empty())
}

/// The toolchain problem `output` (rustup's or rustc's text) shows, if any.
pub fn toolchain_problem(output: &str) -> Option<ToolchainProblem> {
    let lower = output.to_ascii_lowercase();
    if lower.contains("missing manifest in toolchain") {
        let name = quoted_after(output, "missing manifest in toolchain")
            .unwrap_or_else(|| "stable".into());
        return Some(ToolchainProblem::Broken(name));
    }
    if lower.contains("no default is configured")
        || lower.contains("no default toolchain")
        || lower.contains("could not choose a version of")
    {
        return Some(ToolchainProblem::NoDefault);
    }
    // A toolchain without one of its parts (an install cut short): "the 'cargo.exe' binary,
    // normally provided by the 'cargo' component, is not applicable to the '1.98.1-…'
    // toolchain" (#321), or "is not installed for the toolchain '…'". Installed again whole.
    if lower.contains("is not applicable to the") {
        if let Some(name) = quoted_after(output, "is not applicable to the") {
            return Some(ToolchainProblem::Broken(name));
        }
    }
    if lower.contains("is not installed for the toolchain") {
        if let Some(name) = quoted_after(output, "is not installed for the toolchain") {
            return Some(ToolchainProblem::Broken(name));
        }
    }
    if lower.contains("is not installed") {
        if let Some(name) = quoted_after(output, "toolchain") {
            return Some(ToolchainProblem::NotInstalled(name));
        }
    }
    None
}

/// The rustup commands that repair `problem`, in order. A broken toolchain is removed and
/// installed again: `rustup toolchain install` alone keeps the damaged files.
pub fn toolchain_repair(problem: &ToolchainProblem) -> Vec<Vec<String>> {
    let args = |list: &[&str]| list.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    match problem {
        ToolchainProblem::NoDefault => vec![args(&["default", "stable"])],
        ToolchainProblem::Broken(name) => vec![
            args(&["toolchain", "uninstall", name]),
            args(&["toolchain", "install", name]),
        ],
        ToolchainProblem::NotInstalled(name) => vec![args(&["toolchain", "install", name])],
    }
}

/// rustup's own folder, where it unpacks toolchains: `RUSTUP_HOME`, else `~/.rustup`.
pub fn rustup_home() -> Option<PathBuf> {
    env_path("RUSTUP_HOME").or_else(|| {
        env_path(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(|home| home.join(".rustup"))
    })
}

/// rustup's toolchains folder: `RUSTUP_HOME`, else `~/.rustup`.
pub fn rustup_toolchains() -> Option<PathBuf> {
    rustup_home().map(|home| home.join("toolchains"))
}

/// Whether a tool's output says the drive is full: Windows' "There is not enough space on the
/// disk" (os error 112) or "disk full" (os error 39), and ENOSPC elsewhere ("No space left on
/// device", os error 28). The codes, unlike the text, are the same in every language (#310).
pub fn disk_full(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["(os error 112)", "(os error 39)", "no space left on device"]
        .iter()
        .any(|needle| lower.contains(needle))
        || (cfg!(unix) && lower.contains("(os error 28)"))
        || lower.contains("not enough space on the disk")
}

/// Whether rustup's output says a download failed on the way (#416: "could not download file
/// from 'https://static.rust-lang.org/…': error sending request … forcibly closed by the remote
/// host (os error 10054)"): the network, not a damaged toolchain. rustup writes these words in
/// English in every language.
pub fn download_failed(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "could not download file",
        "error downloading file",
        "error sending request for url",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// The host triple in `rustc -vV`'s answer (`host: x86_64-pc-windows-msvc`).
pub fn rustc_host(version_output: &str) -> Option<&str> {
    version_output
        .lines()
        .find_map(|line| line.trim().strip_prefix("host:"))
        .map(str::trim)
}

/// Whether a Windows toolchain links with MinGW (`-gnu`, `-gnullvm`) instead of the
/// Visual C++ linker the launcher sets up. Such a toolchain needs MinGW's libgcc, and a
/// clang without it fails with "unable to find library -lgcc" (#166).
pub fn is_windows_gnu(triple: &str) -> bool {
    triple.contains("-windows-gnu")
}

/// The MSVC twin of a Windows GNU toolchain name: `stable-x86_64-pc-windows-gnu` and
/// `nightly-2025-01-01-x86_64-pc-windows-gnullvm` become their `-pc-windows-msvc` name.
/// A name without a host gets this PC's (`stable` to `stable-x86_64-pc-windows-msvc`).
pub fn msvc_toolchain(name: &str) -> String {
    for gnu in ["-pc-windows-gnullvm", "-pc-windows-gnu"] {
        if let Some(stem) = name.strip_suffix(gnu) {
            return format!("{stem}-pc-windows-msvc");
        }
    }
    if name.contains("-pc-windows-") {
        return name.to_owned();
    }
    let arch = if std::env::consts::ARCH == "aarch64" {
        "aarch64"
    } else {
        "x86_64"
    };
    format!("{name}-{arch}-pc-windows-msvc")
}

/// Whether a failed git download looks passing: a server's 5xx or 429, a dropped or reset
/// connection, a timeout or a failed name lookup (#191, #224). A missing repository or a
/// refused login is not, so it is not tried again.
pub fn transient_network_error<S: AsRef<str>>(lines: &[S]) -> bool {
    const PASSING: [&str; 19] = [
        "returned error: 500",
        "returned error: 502",
        "returned error: 503",
        "returned error: 504",
        "returned error: 429",
        "recv failure",
        "connection was reset",
        "connection reset",
        "connection timed out",
        "operation timed out",
        "could not resolve host",
        "failed to connect to",
        "early eof",
        "rpc failed",
        "unexpected disconnect",
        "the remote end hung up unexpectedly",
        "ssl_read",
        "schannel: failed to receive",
        "http/2 stream",
    ];
    lines.iter().any(|line| {
        let line = line.as_ref().to_ascii_lowercase();
        PASSING.iter().any(|needle| line.contains(needle))
    })
}

/// Why a git download can never work: the host took the repository down or it is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepoGone {
    /// Taken down after a legal notice (GitHub's "unavailable due to DMCA takedown", HTTP 451).
    TakenDown,
    /// Not found, disabled, or refused (HTTP 404 or 403): removed, made private or blocked.
    Removed,
}

/// Whether a failed git download says the repository itself is gone (#282). Read before
/// [`transient_network_error`] matters: none of these is passing, so none is tried again.
pub fn repository_gone<S: AsRef<str>>(lines: &[S]) -> Option<RepoGone> {
    const TAKEN_DOWN: [&str; 3] = [
        "dmca",
        "unavailable for legal reasons",
        "returned error: 451",
    ];
    const REMOVED: [&str; 5] = [
        "repository not found",
        "repository unavailable",
        "access to this repository has been disabled",
        "returned error: 404",
        "returned error: 403",
    ];
    let lower: Vec<String> = lines
        .iter()
        .map(|line| line.as_ref().to_ascii_lowercase())
        .collect();
    let has = |needles: &[&str]| {
        lower
            .iter()
            .any(|line| needles.iter().any(|needle| line.contains(needle)))
    };
    if has(&TAKEN_DOWN) {
        Some(RepoGone::TakenDown)
    } else if has(&REMOVED)
        || lower
            .iter()
            .any(|line| line.starts_with("fatal: repository '") && line.ends_with("' not found"))
    {
        Some(RepoGone::Removed)
    } else {
        None
    }
}

/// Whether the launcher can install the tools here: winget on Windows,
/// Apple's installer and rustup on macOS, rustup on Linux (for the player's own
/// account, no root needed). Git and the C compiler come from the Linux system's
/// package manager, which the player runs (see [`by_hand_hint`]).
pub fn has_manager() -> bool {
    #[cfg(windows)]
    {
        answers(Path::new("winget"))
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// What the player installs with the Linux system's package manager: Git and a C
/// compiler, which the launcher cannot install without root (#79).
pub const LINUX_PACKAGES_HINT: &str = msg_str!("Install Git and a C compiler with the system's package manager, then press Fix and verify again: on Debian and Ubuntu `sudo apt install git build-essential curl`, on Fedora `sudo dnf install git gcc curl`, on Arch `sudo pacman -S git base-devel curl`.");

/// The official rustup installer, downloaded with `downloader` (`curl`, else `wget`)
/// first (into the launcher's own folder, not the temporary one all accounts share), then run.
#[cfg(not(windows))]
fn rustup_steps(downloader: &'static str) -> Vec<Step> {
    let script = crate::core::dirs::settings_folder().join("rustup-init.sh");
    let download: Vec<String> = if downloader.ends_with("wget") {
        vec![
            "--https-only".into(),
            "-q".into(),
            "-O".into(),
            script.display().to_string(),
            "https://sh.rustup.rs".into(),
        ]
    } else {
        vec![
            "--proto".into(),
            "=https".into(),
            "--tlsv1.2".into(),
            "-sSfL".into(),
            "https://sh.rustup.rs".into(),
            "-o".into(),
            script.display().to_string(),
        ]
    };
    vec![
        Step {
            what: "Rust",
            program: downloader,
            args: download,
            opens_installer: false,
        },
        Step {
            what: "Rust",
            program: "/bin/sh",
            args: vec![script.display().to_string(), "-y".into()],
            opens_installer: false,
        },
    ]
}

/// The rustup program, when it is on the `PATH` or in its usual folder.
pub fn rustup() -> Option<PathBuf> {
    find("rustup", &cargo_places("rustup"))
}

/// What the player does for the tools still missing after Fix: each one's install page.
pub fn by_hand_hint(missing: &[&str]) -> String {
    if cfg!(all(unix, not(target_os = "macos"))) && missing.iter().any(|what| *what != "Rust") {
        return LINUX_PACKAGES_HINT.to_string();
    }
    let steps: Vec<String> = missing
        .iter()
        .map(|what| format!("{what} from {}", manual_install_page(what)))
        .collect();
    let winget = if cfg!(windows) {
        " A winget install can report success while the tool does not run."
    } else {
        ""
    };
    format!(
        "Install {} by hand, then press Fix again.{winget}",
        steps.join("; ")
    )
}

/// Where to get a tool by hand when winget cannot install it.
pub fn manual_install_page(what: &str) -> &'static str {
    match what {
        "Git" => "https://git-scm.com/download/win",
        "Rust" => "https://rustup.rs",
        _ => "https://visualstudio.microsoft.com/visual-cpp-build-tools/",
    }
}

/// What a failed winget install (or the installer it ran) means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WingetOutcome {
    /// The package is already there: "no newer version" (0x8A15002B, #6, #8), "already
    /// installed" (0x8A150061, 0x8A15010D). The look-again decides.
    AlreadyInstalled,
    /// Installed; Windows wants a restart to finish (0x8A150109, 3010, 1641, 0x8A15010B).
    /// The tools usually answer before it; the look-again decides.
    RestartToFinish,
    /// The player said no to Windows' permission prompt, or cancelled the installer
    /// (0x8A15010C, 1602, 1223). Trying again would only ask again.
    Cancelled,
    /// Another installation is running (0x8A150102, 1618), or Windows needs a restart before
    /// it installs anything (0x8A15010A).
    Blocked,
    /// Anything else: worth a refreshed package list and one more try.
    Failed,
}

/// The exit code in a "\"winget\" ended with exit code: 0x8a15002b" (or "...: 3010") error.
fn exit_code(error: &str) -> Option<u32> {
    let lower = error.to_ascii_lowercase();
    let rest = lower[lower.find("exit code")? + "exit code".len()..].trim_start_matches([':', ' ']);
    if let Some(hex) = rest.strip_prefix("0x") {
        let hex: String = hex.chars().take_while(char::is_ascii_hexdigit).collect();
        return u32::from_str_radix(&hex, 16).ok();
    }
    let digits: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    // Windows' exit codes are unsigned; a negative one is the same 32 bits.
    digits
        .parse::<u32>()
        .ok()
        .or_else(|| digits.parse::<i32>().ok().map(|code| code as u32))
}

/// winget: no newer version of the package is available.
const WINGET_NO_NEWER_VERSION: u32 = 0x8A15_002B;
/// winget: the package is already installed.
const WINGET_ALREADY_INSTALLED: u32 = 0x8A15_0061;
/// winget's installer: another version of the program is already installed.
const WINGET_OTHER_VERSION_INSTALLED: u32 = 0x8A15_010D;
/// winget's installer: restart the PC to finish the install.
const WINGET_RESTART_TO_FINISH: u32 = 0x8A15_0109;
/// winget's installer: the PC restarts to finish the install.
const WINGET_RESTART_STARTED: u32 = 0x8A15_010B;
/// Windows Installer: done, a restart is needed (`ERROR_SUCCESS_REBOOT_REQUIRED`).
const INSTALLER_RESTART_REQUIRED: u32 = 3010;
/// Windows Installer: done, a restart was started (`ERROR_SUCCESS_REBOOT_INITIATED`).
const INSTALLER_RESTART_STARTED: u32 = 1641;
/// winget's installer: the player cancelled the install.
const WINGET_CANCELLED: u32 = 0x8A15_010C;
/// Windows Installer: the player cancelled the install (`ERROR_INSTALL_USEREXIT`).
const INSTALLER_CANCELLED: u32 = 1602;
/// Windows: the player said no (`ERROR_CANCELLED`).
const WINDOWS_CANCELLED: u32 = 1223;
/// winget's installer: another installation is running.
const WINGET_OTHER_INSTALL_RUNNING: u32 = 0x8A15_0102;
/// winget's installer: Windows needs a restart before it installs anything.
const WINGET_RESTART_FIRST: u32 = 0x8A15_010A;
/// Windows Installer: another installation is running (`ERROR_INSTALL_ALREADY_RUNNING`).
const INSTALLER_OTHER_INSTALL_RUNNING: u32 = 1618;

/// Reads a failed winget install's error (see [`WingetOutcome`]).
pub fn winget_outcome(error: &str) -> WingetOutcome {
    match exit_code(error) {
        Some(
            WINGET_NO_NEWER_VERSION | WINGET_ALREADY_INSTALLED | WINGET_OTHER_VERSION_INSTALLED,
        ) => WingetOutcome::AlreadyInstalled,
        Some(
            WINGET_RESTART_TO_FINISH
            | WINGET_RESTART_STARTED
            | INSTALLER_RESTART_REQUIRED
            | INSTALLER_RESTART_STARTED,
        ) => WingetOutcome::RestartToFinish,
        Some(WINGET_CANCELLED | INSTALLER_CANCELLED | WINDOWS_CANCELLED) => {
            WingetOutcome::Cancelled
        }
        Some(
            WINGET_OTHER_INSTALL_RUNNING | WINGET_RESTART_FIRST | INSTALLER_OTHER_INSTALL_RUNNING,
        ) => WingetOutcome::Blocked,
        _ => WingetOutcome::Failed,
    }
}

/// Whether a winget error means the package is already installed (see [`WingetOutcome`]).
pub fn winget_already_installed(error: &str) -> bool {
    winget_outcome(error) == WingetOutcome::AlreadyInstalled
}

/// One install step: what it is for, the program, and its arguments.
pub struct Step {
    pub what: &'static str,
    pub program: &'static str,
    pub args: Vec<String>,
    /// The program only opens an installer window and returns; the caller waits
    /// for the tool to answer instead (Apple's Command Line Tools).
    pub opens_installer: bool,
}

/// The installs for what `tools` lacks, run in this order.
pub fn install_steps(tools: &Tools) -> Vec<Step> {
    #[cfg(windows)]
    {
        let common = [
            "--exact",
            "--source",
            "winget",
            "--accept-package-agreements",
            "--accept-source-agreements",
        ];
        let mut steps = Vec::new();
        let mut step = |what: &'static str, id: &str, extra: &[&str]| {
            let mut args: Vec<String> = vec!["install".into(), "--id".into(), id.into()];
            args.extend(common.iter().map(|s| s.to_string()));
            args.extend(extra.iter().map(|s| s.to_string()));
            steps.push(Step {
                what,
                program: "winget",
                args,
                opens_installer: false,
            });
        };
        if tools.git.is_none() {
            step("Git", "Git.Git", &["--silent"]);
        }
        if !tools.clt {
            step(
                BUILD_TOOLS,
                "Microsoft.VisualStudio.2022.BuildTools",
                // The recommended parts of VCTools include the Windows SDK, without which Rust
                // cannot link (LNK1181 kernel32.lib, #87). `--norestart`: a passive install
                // would otherwise restart the PC by itself when it wants to.
                &[
                    "--override",
                    "--wait --passive --norestart --add Microsoft.VisualStudio.Workload.VCTools --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --includeRecommended",
                ],
            );
        }
        // An installed rustup without a working toolchain is repaired with rustup itself
        // (the caller runs it), not installed again.
        if tools.cargo.is_none() && rustup().is_none() {
            step("Rust", "Rustlang.Rustup", &["--silent"]);
        }
        steps
    }
    #[cfg(target_os = "macos")]
    {
        let mut steps = Vec::new();
        if !tools.clt {
            // Apple's installer window opens; the caller waits for the tools to answer.
            steps.push(Step {
                what: BUILD_TOOLS,
                program: "/usr/bin/xcode-select",
                args: vec!["--install".into()],
                opens_installer: true,
            });
        }
        if tools.git.is_none() && answers(Path::new("/opt/homebrew/bin/brew")) {
            steps.push(Step {
                what: "Git",
                program: "/opt/homebrew/bin/brew",
                args: vec!["install".into(), "git".into()],
                opens_installer: false,
            });
        }
        if tools.cargo.is_none() && rustup().is_none() {
            steps.extend(rustup_steps("/usr/bin/curl"));
        }
        steps
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // Rust only: Git and the C compiler need the system's package manager (and root),
        // so the player is told what to run (`LINUX_PACKAGES_HINT`). Never winget. A rustup
        // that is already there (a distribution's package, #189) is used as it is: the
        // caller sets up its stable toolchain.
        if tools.cargo.is_some() || rustup().is_some() {
            return Vec::new();
        }
        let downloader = ["curl", "wget"]
            .into_iter()
            .find(|program| answers(Path::new(program)));
        match downloader {
            Some(downloader) => rustup_steps(downloader),
            None => Vec::new(),
        }
    }
}

/// How often [`wait_until_installed`] looks for the tool again.
const TOOL_CHECK_GAP: std::time::Duration = std::time::Duration::from_millis(500);

/// Waits (up to `seconds`) for a just-started install to answer.
pub fn wait_until_installed(what: &str, seconds: u64) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    loop {
        let now = detect();
        let done = match what {
            "Rust" => now.cargo.is_some(),
            "Git" => now.git.is_some(),
            _ => now.clt,
        };
        if done {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(TOOL_CHECK_GAP);
    }
}

/// The version of the found git, for the log.
pub fn git_version() -> Option<String> {
    let tools = current()?;
    let mut git = command(tools.git, "git");
    git.arg("--version");
    let out = git.output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
#[cfg(test)]
mod tests {
    #[test]
    fn every_git_command_trusts_its_folder() {
        // Without it git exits 128 on a workspace whose drive records no owner (#323).
        let args: Vec<_> = super::git()
            .arg("status")
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        // (A test that switched on the system's certificates adds its two arguments after.)
        assert_eq!(args[..2], ["-c", "safe.directory=*"]);
        assert_eq!(args.last().map(String::as_str), Some("status"));
    }

    #[test]
    fn a_certificate_git_cannot_check_is_told_apart() {
        // #360: an antivirus or proxy inspecting secure connections, on Windows' own list only.
        assert!(super::certificate_problem(&[
            "Cloning into 'repos/monte-alt_vesper'...",
            "fatal: unable to access 'https://github.com/monte-alt/vesper.git/': SSL certificate problem: unable to get local issuer certificate",
        ]));
        assert!(super::certificate_problem(&[
            "fatal: unable to access 'https://github.com/a/b.git/': SSL certificate problem: self signed certificate in certificate chain",
        ]));
        // Linux git with GnuTLS.
        assert!(super::certificate_problem(&[
            "fatal: unable to access 'https://github.com/a/b.git/': server certificate verification failed. CAfile: none CRLfile: none",
        ]));
        // Network failures and a missing repository are not.
        assert!(!super::certificate_problem(&[
            "fatal: unable to access 'https://github.com/a/b.git/': schannel: failed to receive handshake, SSL/TLS connection failed",
        ]));
        assert!(!super::certificate_problem(&[
            "fatal: unable to access 'https://github.com/a/b.git/': Could not resolve host: github.com",
            "fatal: repository 'https://github.com/a/b.git/' not found",
        ]));
        assert!(!super::transient_network_error(&[
            "fatal: unable to access 'https://github.com/a/b.git/': SSL certificate problem: unable to get local issuer certificate",
        ]));
    }

    #[test]
    fn a_toolchain_file_in_the_workspace_or_above_pins_the_toolchain() {
        let root = std::env::temp_dir().join(format!("vil-pin-{}", std::process::id()));
        let workspace = root.join("repo").join("crates");
        std::fs::create_dir_all(&workspace).unwrap();
        assert!(!super::pins_toolchain(&workspace));
        let file = root.join("repo").join("rust-toolchain.toml");
        std::fs::write(&file, "[toolchain]\nchannel = \"1.98.1\"\n").unwrap();
        assert!(super::pins_toolchain(&workspace));
        assert!(super::pins_toolchain(&root.join("repo")));
        std::fs::remove_file(&file).unwrap();
        std::fs::write(workspace.join("rust-toolchain"), "1.98.1\n").unwrap();
        assert!(super::pins_toolchain(&workspace));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rustups_own_cargo_is_the_one_beside_it() {
        let dir = std::env::temp_dir().join(format!("vil-proxy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rustup = dir.join(super::platform::exe_name("rustup"));
        assert_eq!(super::rustup_cargo(&rustup), None);
        let cargo = dir.join(super::platform::exe_name("cargo"));
        std::fs::write(&cargo, b"").unwrap();
        assert_eq!(super::rustup_cargo(&rustup), Some(cargo));
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;

    #[test]
    fn a_missing_tool_is_named_with_its_install_page() {
        let hint = by_hand_hint(&["Rust"]);
        assert!(hint.contains("Rust from https://rustup.rs"), "{hint}");
        assert!(hint.contains("press Fix again"));
        // On Linux, Git comes from the system's package manager instead (#79).
        if !cfg!(all(unix, not(target_os = "macos"))) {
            assert!(by_hand_hint(&["Git", "Rust"]).contains("git-scm.com"));
        }
    }

    /// Where Visual Studio is installed, the developer environment puts the linker on the
    /// PATH and the Windows SDK's library folders in LIB. Without them cargo cannot link.
    #[cfg(windows)]
    #[test]
    fn the_developer_environment_puts_the_linker_on_the_path() {
        let Some(vars) = platform::msvc_env() else {
            return; // No Visual Studio on this PC: nothing to check.
        };
        let value = |name: &str| {
            vars.iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.to_lowercase())
                .unwrap_or_default()
        };
        assert!(
            value("path").contains("hostx64"),
            "PATH has no linker folder"
        );
        assert!(!value("lib").is_empty(), "LIB is not set");
    }

    #[test]
    fn linux_install_steps_get_rust_for_the_account() {
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let steps = install_steps(&Tools::default());
            if !steps.is_empty() {
                assert!(steps.iter().all(|step| step.what == "Rust"));
                assert!(steps[0].args.iter().any(|a| a == "https://sh.rustup.rs"));
                let script = Path::new(&steps[1].args[0]);
                let own = crate::core::dirs::settings_folder();
                assert_eq!(script.parent(), Some(own.as_path()));
            }
            assert_eq!(by_hand_hint(&["Git"]), LINUX_PACKAGES_HINT);
        }
    }

    #[test]
    fn a_failed_download_is_told_apart_from_a_damaged_toolchain() {
        // #416
        assert!(download_failed("info: syncing channel updates for 1.98.1-x86_64-pc-windows-msvc\nerror: could not download file from 'https://static.rust-lang.org/dist/channel-rust-1.98.1.toml.sha256' to 'C:\\x\\.rustup\\tmp\\i0e_file': error downloading file: error sending request for url (https://static.rust-lang.org/dist/channel-rust-1.98.1.toml.sha256): client error (Connect): An existing connection was forcibly closed by the remote host. (os error 10054)"));
        assert!(!download_failed(
            "error: missing manifest in toolchain 'stable-x86_64-pc-windows-msvc'"
        ));
    }

    #[test]
    fn toolchain_problems_are_read_from_rustups_answer() {
        // #163
        let broken = "error: process didn't exit successfully: `rustc -vV` (exit code: 1)\n--- stderr\nerror: missing manifest in toolchain 'stable-x86_64-pc-windows-msvc'\nhelp: this may happen if the toolchain installation was interrupted";
        assert_eq!(
            toolchain_problem(broken),
            Some(ToolchainProblem::Broken(
                "stable-x86_64-pc-windows-msvc".into()
            ))
        );
        assert_eq!(
            toolchain_repair(&ToolchainProblem::Broken(
                "stable-x86_64-pc-windows-msvc".into()
            )),
            vec![
                vec!["toolchain", "uninstall", "stable-x86_64-pc-windows-msvc"],
                vec!["toolchain", "install", "stable-x86_64-pc-windows-msvc"],
            ]
        );
        // #183
        let no_default = "error: rustup could not choose a version of cargo to run, because one wasn't specified explicitly, and no default is configured.\nhelp: run 'rustup default stable' to download the latest stable release of Rust and set it as your default toolchain.";
        assert_eq!(
            toolchain_problem(no_default),
            Some(ToolchainProblem::NoDefault)
        );
        assert_eq!(
            toolchain_repair(&ToolchainProblem::NoDefault),
            vec![vec!["default", "stable"]]
        );
        // A project's pinned toolchain that is not installed.
        assert_eq!(
            toolchain_problem(
                "error: toolchain 'nightly-2025-06-01-x86_64-pc-windows-msvc' is not installed"
            ),
            Some(ToolchainProblem::NotInstalled(
                "nightly-2025-06-01-x86_64-pc-windows-msvc".into()
            ))
        );
        assert_eq!(toolchain_problem("error[E0463]: can't find crate"), None);
        // #321: a pinned toolchain whose cargo is missing is installed again whole.
        let half = "error: the 'cargo.exe' binary, normally provided by the 'cargo' component, is not applicable to the '1.98.1-x86_64-pc-windows-msvc' toolchain";
        let pinned = ToolchainProblem::Broken("1.98.1-x86_64-pc-windows-msvc".into());
        assert_eq!(toolchain_problem(half), Some(pinned.clone()));
        assert_eq!(
            toolchain_repair(&pinned),
            vec![
                vec!["toolchain", "uninstall", "1.98.1-x86_64-pc-windows-msvc"],
                vec!["toolchain", "install", "1.98.1-x86_64-pc-windows-msvc"],
            ]
        );
        assert_eq!(
            toolchain_problem("error: the 'cargo' binary, normally provided by the 'cargo' component, is not installed for the toolchain 'stable-x86_64-unknown-linux-gnu'"),
            Some(ToolchainProblem::Broken("stable-x86_64-unknown-linux-gnu".into()))
        );
    }

    #[test]
    fn a_full_drive_is_told_from_the_error_code() {
        // #310: rustup could not unpack a toolchain.
        assert!(disk_full("error: failed to extract package: There is not enough space on the disk. (os error 112)"));
        assert!(disk_full("error: failed to extract package: Il n'y a pas assez d'espace sur le disque. (os error 112)"));
        assert!(disk_full(
            "error: failed to write: No space left on device (os error 28)"
        ));
        assert!(!disk_full(
            "error: failed to extract package: Access is denied. (os error 5)"
        ));
        assert!(!disk_full("error[E0308]: mismatched types"));
    }

    #[test]
    fn a_mingw_toolchain_gets_its_msvc_twin() {
        let version = "rustc 1.91.0 (f8297e351 2025-10-28)\nbinary: rustc\nhost: x86_64-pc-windows-gnu\nrelease: 1.91.0";
        let host = rustc_host(version).unwrap();
        assert_eq!(host, "x86_64-pc-windows-gnu");
        assert!(is_windows_gnu(host));
        assert!(is_windows_gnu("aarch64-pc-windows-gnullvm"));
        assert!(!is_windows_gnu("x86_64-pc-windows-msvc"));
        assert!(!is_windows_gnu("x86_64-unknown-linux-gnu"));
        assert_eq!(
            msvc_toolchain("stable-x86_64-pc-windows-gnu"),
            "stable-x86_64-pc-windows-msvc"
        );
        assert_eq!(
            msvc_toolchain("nightly-2025-01-01-x86_64-pc-windows-gnullvm"),
            "nightly-2025-01-01-x86_64-pc-windows-msvc"
        );
        assert_eq!(
            msvc_toolchain("stable-x86_64-pc-windows-msvc"),
            "stable-x86_64-pc-windows-msvc"
        );
        assert!(msvc_toolchain("1.85.0").starts_with("1.85.0-"));
        assert!(msvc_toolchain("1.85.0").ends_with("-pc-windows-msvc"));
    }

    #[test]
    fn passing_network_errors_are_told_from_lasting_ones() {
        // #191 and #224.
        assert!(transient_network_error(&[
            "fatal: unable to access 'https://codeberg.org/x/y/': The requested URL returned error: 504"
        ]));
        assert!(transient_network_error(&[
            "fatal: unable to access 'https://github.com/x/y.git/': Recv failure: Connection was reset"
        ]));
        assert!(transient_network_error(&[
            "error: RPC failed; curl 92 HTTP/2 stream 0 was not closed cleanly"
        ]));
        assert!(!transient_network_error(&[
            "remote: Repository not found.",
            "fatal: repository 'https://github.com/x/y.git/' not found"
        ]));
        assert!(!transient_network_error(&[
            "fatal: unable to access 'https://x/': The requested URL returned error: 403"
        ]));
    }

    #[test]
    fn a_taken_down_or_removed_repository_is_told_apart() {
        // The exact lines from #282.
        assert_eq!(
            repository_gone(&[
                "Cloning into '<private>\repos\trustno1-coder_VIctory-NVIDIA'...",
                "remote: Repository unavailable due to DMCA takedown.",
                "remote: See the takedown notice for more details:",
                "remote:   https://github.com/github/dmca/blob/master/2026/12/2026-12-01-take-two-2.md.",
                "fatal: unable to access 'https://github.com/trustno1-coder/VIctory-NVIDIA.git/': The requested URL returned error: 403",
            ]),
            Some(RepoGone::TakenDown)
        );
        assert_eq!(
            repository_gone(&[
                "fatal: unable to access 'https://x/y.git/': The requested URL returned error: 451"
            ]),
            Some(RepoGone::TakenDown)
        );
        assert_eq!(
            repository_gone(&[
                "remote: Repository not found.",
                "fatal: repository 'https://github.com/x/y.git/' not found"
            ]),
            Some(RepoGone::Removed)
        );
        assert_eq!(
            repository_gone(&["fatal: repository 'https://github.com/x/y.git/' not found"]),
            Some(RepoGone::Removed)
        );
        assert_eq!(
            repository_gone(&[
                "fatal: unable to access 'https://x/': The requested URL returned error: 403"
            ]),
            Some(RepoGone::Removed)
        );
        assert_eq!(
            repository_gone(&[
                "fatal: unable to access 'https://x/': The requested URL returned error: 504"
            ]),
            None
        );
        assert_eq!(repository_gone(&["error: some other failure"]), None);
    }

    #[test]
    fn a_cargo_folder_that_refuses_writing_is_found() {
        let root = std::env::temp_dir().join(format!("romevi-cargo-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert!(cargo_home_writable(&root));
        assert!(root.join("registry").join("cache").is_dir());
        // A file where the registry folder should be: nothing can be written under it.
        let blocked = root.join("blocked");
        std::fs::create_dir_all(&blocked).unwrap();
        std::fs::write(blocked.join("registry"), b"not a folder").unwrap();
        assert!(!cargo_home_writable(&blocked));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn winget_nothing_to_upgrade_counts_as_installed() {
        // The exact text from issues #6 and #8.
        assert!(winget_already_installed(
            "\"winget\" ended with exit code: 0x8a15002b"
        ));
        assert!(winget_already_installed("ended with exit code: 0x8A15002B"));
        // Other winget failures still stop the install.
        assert!(!winget_already_installed(
            "\"winget\" ended with exit code: 0x8a150011"
        ));
        assert!(!winget_already_installed("could not start winget"));
    }

    #[test]
    fn winget_results_are_read_from_the_exit_code() {
        use WingetOutcome::*;
        let ended = |code: &str| format!("\"winget\" ended with exit code: {code}");
        assert_eq!(winget_outcome(&ended("0x8a15002b")), AlreadyInstalled);
        assert_eq!(winget_outcome(&ended("0x8a150061")), AlreadyInstalled);
        assert_eq!(winget_outcome(&ended("0x8a15010d")), AlreadyInstalled);
        assert_eq!(winget_outcome(&ended("0x8a150109")), RestartToFinish);
        // The Visual Studio installer's own "restart needed", passed on by winget.
        assert_eq!(winget_outcome(&ended("3010")), RestartToFinish);
        assert_eq!(winget_outcome(&ended("0x8a15010c")), Cancelled);
        assert_eq!(winget_outcome(&ended("1223")), Cancelled);
        assert_eq!(winget_outcome(&ended("1618")), Blocked);
        assert_eq!(winget_outcome(&ended("0x8a150102")), Blocked);
        // A negative code is the same 32 bits as its hex form.
        assert_eq!(winget_outcome(&ended("-1978335189")), AlreadyInstalled);
        assert_eq!(winget_outcome(&ended("0x8a150011")), Failed);
        assert_eq!(winget_outcome(&ended("1")), Failed);
        assert_eq!(
            winget_outcome("could not start \"winget\": not found"),
            Failed
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_build_tools_install_adds_the_sdk_and_never_restarts_the_pc() {
        let steps = install_steps(&Tools {
            git: Some("git".into()),
            cargo: Some("cargo".into()),
            clt: false,
        });
        assert_eq!(steps.len(), 1);
        let override_args = steps[0]
            .args
            .iter()
            .skip_while(|arg| *arg != "--override")
            .nth(1)
            .expect("an --override");
        for part in [
            "--wait",
            "--norestart",
            "Microsoft.VisualStudio.Workload.VCTools",
            "--includeRecommended",
        ] {
            assert!(override_args.contains(part), "{override_args}");
        }
    }
}
