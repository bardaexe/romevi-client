// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Visual Studio's build tools and the Windows SDK: found, checked and their environment.

use crate::platform::hide_window;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Git for Windows' choice of Windows' own TLS (schannel), which trusts Windows' certificate
/// store, in place of its own OpenSSL list (see `git_system_certificates`).
pub(crate) const GIT_SYSTEM_CERTIFICATES: [&str; 2] = ["-c", "http.sslBackend=schannel"];

/// Every Visual Studio install folder: the installer's own list, else the usual folders.
fn vs_roots() -> Vec<PathBuf> {
    fn env_path(var: &str) -> Option<PathBuf> {
        std::env::var_os(var).map(PathBuf::from)
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(program_files_x86) = env_path("ProgramFiles(x86)") {
        let vswhere = program_files_x86
            .join("Microsoft Visual Studio")
            .join("Installer")
            .join("vswhere.exe");
        if vswhere.is_file() {
            let mut command = Command::new(vswhere);
            // Preview installs too (`Insiders`), which vswhere leaves out unless asked.
            command.args([
                "-all",
                "-prerelease",
                "-products",
                "*",
                "-property",
                "installationPath",
            ]);
            hide_window(&mut command);
            if let Ok(output) = command.output() {
                roots.extend(
                    String::from_utf8_lossy(&output.stdout)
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
        let studio_folder = base.join("Microsoft Visual Studio");
        for year in std::fs::read_dir(&studio_folder)
            .into_iter()
            .flatten()
            .flatten()
        {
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
        .any(|v| msvc_version_ready(&v.path(), false))
}

/// Whether one MSVC version folder (`VC\Tools\MSVC\<version>`) has the 64-bit linker and,
/// when `libraries`, the C runtime's 64-bit libraries (`lib\x64\msvcrt.lib`) beside it.
/// An install can have the linker without them, and then every Rust build fails with
/// LNK1104 "cannot open file 'msvcrt.lib'" (#268).
fn msvc_version_ready(version: &Path, libraries: bool) -> bool {
    let linker = version
        .join("bin")
        .join("Hostx64")
        .join("x64")
        .join("link.exe");
    linker.is_file() && (!libraries || version.join("lib").join("x64").join("msvcrt.lib").is_file())
}

/// Whether a Visual Studio install has the linker and the C runtime's libraries.
fn has_cpp_tools(root: &Path) -> bool {
    std::fs::read_dir(root.join("VC").join("Tools").join("MSVC"))
        .into_iter()
        .flatten()
        .flatten()
        .any(|v| msvc_version_ready(&v.path(), true))
}

/// Whether the Windows SDK's 64-bit libraries are on this PC (`kernel32.lib` and `dbghelp.lib`
/// in `Windows Kits\10\Lib\<version>\um\x64`). Visual Studio can have the C++ linker without
/// them, and then every Rust build fails with LNK1181 "cannot open input file 'kernel32.lib'"
/// (or 'dbghelp.lib' from an incomplete SDK, #311).
fn windows_sdk_installed() -> bool {
    !sdk_versions_with_libs().is_empty()
}

/// The Windows SDK versions (`10.0.22621.0`) whose 64-bit libraries are on this PC
/// (`kernel32.lib` and `dbghelp.lib` in `Lib\<version>\um\x64`), newest first.
fn sdk_versions_with_libs() -> Vec<String> {
    // Where the SDK's installer says it put it (another drive, #303), and the usual folders.
    let registered = kits_root().map(|root| root.join("Lib"));
    let mut versions: Vec<String> = [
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
    .chain(registered)
    .flat_map(|lib| std::fs::read_dir(lib).into_iter().flatten().flatten())
    .filter(|version| {
        let libs = version.path().join("um").join("x64");
        ["kernel32.lib", "dbghelp.lib"]
            .iter()
            .all(|lib| libs.join(lib).is_file())
    })
    .filter_map(|v| v.file_name().to_str().map(str::to_owned))
    .collect();
    newest_first(&mut versions);
    versions
}

/// Sorts SDK versions (`10.0.26100.0`) newest first, number by number, without repeats.
fn newest_first(versions: &mut Vec<String>) {
    let key = |v: &String| -> Vec<u64> { v.split('.').map(|n| n.parse().unwrap_or(0)).collect() };
    versions.sort_by_key(|v| std::cmp::Reverse(key(v)));
    versions.dedup();
}

/// The Windows 10/11 SDK's folder as its installer registered it (`KitsRoot10`).
fn kits_root() -> Option<PathBuf> {
    let mut command = Command::new("reg");
    command.args([
        "query",
        r"HKLM\SOFTWARE\Microsoft\Windows Kits\Installed Roots",
        "/v",
        "KitsRoot10",
    ]);
    hide_window(&mut command);
    let output = command.output().ok()?;
    kits_root_from(&String::from_utf8_lossy(&output.stdout))
}

/// `KitsRoot10` from `reg query`'s output: `    KitsRoot10    REG_SZ    D:\Windows Kits\10\`.
fn kits_root_from(text: &str) -> Option<PathBuf> {
    text.lines().find_map(|line| {
        let (_, value) = line.trim().split_once("REG_SZ")?;
        line.trim()
            .starts_with("KitsRoot10")
            .then(|| PathBuf::from(value.trim()))
            .filter(|path| !path.as_os_str().is_empty())
    })
}

/// Whether a Visual Studio install (any edition, Build Tools too) has the
/// 64-bit C++ linker and the C runtime's libraries, and the Windows SDK it links against
/// is there.
pub(crate) fn build_tools_installed() -> bool {
    build_tools_missing().is_empty()
}

/// What Rust still needs of the C++ build tools, by the names the Visual Studio Installer
/// shows them under (Individual components): empty when nothing is missing. A Visual Studio
/// can be installed with some of them (#303: "the MSVC component is installed").
pub(crate) fn build_tools_missing() -> Vec<&'static str> {
    let roots = vs_roots();
    let mut missing = Vec::new();
    if !roots.iter().any(|root| has_linker(root)) {
        missing.push("MSVC C++ x64/x86 build tools");
    } else if !roots.iter().any(|root| has_cpp_tools(root)) {
        missing.push("the C runtime libraries of the MSVC C++ x64/x86 build tools (msvcrt.lib)");
    }
    if !windows_sdk_installed() {
        missing.push("a Windows 11 SDK");
    } else if !developer_lib_links() {
        // #208: the SDK version vcvars64.bat picks has no libraries (LNK1181 'kernel32.lib').
        missing.push("the libraries of a Windows 11 SDK (kernel32.lib)");
    }
    missing
}

/// The Visual Studio Installer and its command line that add the C++ tools (the 64-bit
/// compiler, linker and libraries) and a Windows SDK to a Visual Studio install already on
/// this PC. winget cannot: for an installed Build Tools it reports that nothing is to be
/// installed, and the missing parts stay missing (#268, #87). None when no install is there.
pub(crate) fn build_tools_modify() -> Option<(PathBuf, String)> {
    let installer = PathBuf::from(std::env::var_os("ProgramFiles(x86)")?)
        .join("Microsoft Visual Studio")
        .join("Installer");
    let setup = ["setup.exe", "vs_installer.exe"]
        .into_iter()
        .map(|name| installer.join(name))
        .find(|path| path.is_file())?;
    let root = vs_roots()
        .into_iter()
        .find(|root| root.join("VC").is_dir() || root.join("Common7").is_dir())?;
    let major = vs_major(&root);
    Some((setup, modify_arguments(&root, major)))
}

/// The major version of the Visual Studio install at `root` (16 is 2019, 17 is 2022, 18 is
/// 2026), as vswhere reports it. An install in a folder of the player's choosing
/// (`E:\c++studios`, #342) has no version in its path.
fn vs_major(root: &Path) -> Option<u32> {
    let vswhere = PathBuf::from(std::env::var_os("ProgramFiles(x86)")?)
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("vswhere.exe");
    if !vswhere.is_file() {
        return None;
    }
    let mut command = Command::new(vswhere);
    command
        .arg("-path")
        .arg(root)
        .args(["-property", "installationVersion"]);
    hide_window(&mut command);
    let output = command.output().ok()?;
    major_of(&String::from_utf8_lossy(&output.stdout))
}

/// The major version in vswhere's `installationVersion` (`17.14.36310.24` is 17).
fn major_of(text: &str) -> Option<u32> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?
        .split('.')
        .next()?
        .parse()
        .ok()
}

/// Visual Studio 2019's major version.
const VS_2019_MAJOR: u32 = 16;

/// Visual Studio 2026's major version (it installs under a folder named `18`).
const VS_2026_MAJOR: u32 = 18;

/// The Visual Studio Installer's `modify` command line for the install at `root`: the C++
/// tools for x64 and the Windows SDK of that Visual Studio version (the 2022 one has the
/// Windows 11 SDK, the 2019 one the Windows 10 SDK). `major` is the version vswhere gave;
/// without it the version is read from the folder's name.
fn modify_arguments(root: &Path, major: Option<u32>) -> String {
    let version = |name: &str| root.components().any(|c| c.as_os_str() == name);
    let major = major.or(if version("2019") {
        Some(VS_2019_MAJOR)
    } else if version("18") {
        Some(VS_2026_MAJOR)
    } else {
        None
    });
    // Visual Studio 2026 installs under `18` and offers the 26100 SDK, not 22621 (#303).
    let sdk = match major {
        Some(found) if found <= VS_2019_MAJOR => {
            "Microsoft.VisualStudio.Component.Windows10SDK.19041"
        }
        Some(found) if found >= VS_2026_MAJOR => {
            "Microsoft.VisualStudio.Component.Windows11SDK.26100"
        }
        _ => "Microsoft.VisualStudio.Component.Windows11SDK.22621",
    };
    format!(
        "modify --installPath \"{}\" --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add {sdk} --passive --norestart",
        root.display()
    )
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
    let links = lib_has(lib_of(&vars), "kernel32.lib");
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
pub(crate) fn msvc_env() -> Option<Vec<(String, String)>> {
    let mut cached = MSVC_ENV.lock().unwrap();
    if let Some(env) = cached.as_ref() {
        return env.clone();
    }
    // The first install whose vcvars64.bat runs: a broken one does not hide a working one.
    let roots: Vec<PathBuf> = vs_roots()
        .into_iter()
        .filter(|root| has_linker(root) && vcvars(root).is_file())
        .collect();
    let mut env = roots
        .iter()
        .find_map(|root| read_vcvars(&vcvars(root), None));
    // vcvars64.bat picks the newest Windows SDK folder, also one without its libraries, while
    // an older version has them (#208, #342: "everything is installed and it asks again").
    // Name the version that has them, so the build links.
    if env
        .as_ref()
        .is_some_and(|vars| !lib_has(lib_of(vars), "kernel32.lib"))
    {
        let versions = sdk_versions_with_libs();
        if let Some(linking) = roots.iter().find_map(|root| {
            versions.iter().find_map(|version| {
                read_vcvars(&vcvars(root), Some(version))
                    .filter(|vars| lib_has(lib_of(vars), "kernel32.lib"))
            })
        }) {
            env = Some(linking);
        }
    }
    *cached = Some(env.clone());
    env
}

/// The `LIB` of a developer environment.
fn lib_of(vars: &[(String, String)]) -> &str {
    vars.iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("LIB"))
        .map(|(_, value)| value.as_str())
        .unwrap_or("")
}

/// Reads [`msvc_env`] again next time: the C++ tools or the Windows SDK were installed
/// (or removed) since. Without it, tools installed while the launcher runs stay unseen
/// by every build until it restarts: no linker on the PATH (#61), or a LIB without the
/// SDK's folders, so LNK1181 'kernel32.lib' (#87, #208).
pub(crate) fn forget_msvc_env() {
    *MSVC_ENV.lock().unwrap() = None;
}

/// The environment `bat` sets, with the Windows SDK `sdk` (`10.0.22621.0`) when given: vcvarsall's
/// `winsdk_version` argument. A version it does not know makes it fail, and then None.
fn read_vcvars(bat: &Path, sdk: Option<&str>) -> Option<Vec<(String, String)>> {
    use std::os::windows::process::CommandExt;
    // Only a version made of digits and dots reaches the command line.
    let sdk = match sdk {
        Some(version)
            if !version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.') =>
        {
            format!(" {version}")
        }
        Some(_) => return None,
        None => String::new(),
    };
    let mut command = Command::new("cmd");
    command
        .raw_arg(format!(
            "/d /c \"call \"{}\"{sdk} >nul && set\"",
            bat.display()
        ))
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    hide_window(&mut command);
    let output = command.output().ok()?;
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

/// Unused on Windows but kept so both modules have the same helpers.
#[allow(dead_code)]
pub(super) fn silence(command: &mut Command) {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
}

#[cfg(test)]
mod build_tools_tests {
    use super::*;

    #[test]
    fn the_linker_without_the_c_runtime_libraries_is_not_enough() {
        // #268: link.exe was there, msvcrt.lib was not.
        let root = std::env::temp_dir().join(format!("vil-msvc-{}", std::process::id()));
        let version = root.join("14.44.35207");
        let bin = version.join("bin").join("Hostx64").join("x64");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("link.exe"), b"").unwrap();
        assert!(msvc_version_ready(&version, false));
        assert!(!msvc_version_ready(&version, true));
        let lib = version.join("lib").join("x64");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("msvcrt.lib"), b"").unwrap();
        assert!(msvc_version_ready(&version, true));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sdk_versions_sort_newest_first_by_number() {
        let mut versions = vec![
            "10.0.19041.0".to_string(),
            "10.0.26100.0".to_string(),
            "10.0.22621.0".to_string(),
            "10.0.22621.0".to_string(),
        ];
        newest_first(&mut versions);
        assert_eq!(versions, ["10.0.26100.0", "10.0.22621.0", "10.0.19041.0"]);
    }

    #[test]
    fn the_installer_adds_the_cpp_tools_and_the_sdk_of_that_version() {
        let args = modify_arguments(
            Path::new(r"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools"),
            None,
        );
        assert!(args.starts_with(
            r#"modify --installPath "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools""#
        ));
        assert!(args.contains("--add Microsoft.VisualStudio.Component.VC.Tools.x86.x64"));
        assert!(args.contains("Windows11SDK"));
        assert!(args.contains("--passive"));
        let old = modify_arguments(
            Path::new(r"C:\Program Files (x86)\Microsoft Visual Studio\2019\Community"),
            None,
        );
        assert!(old.contains("Windows10SDK"));
        // #303: Visual Studio 2026 installs under `18` and has the 26100 SDK.
        let vs2026 = modify_arguments(
            Path::new(r"C:\Program Files\Microsoft Visual Studio\18\Community"),
            None,
        );
        assert!(vs2026.contains("Windows11SDK.26100"));
        // #342: an install in a folder of the player's choosing; vswhere gives the version.
        let own = modify_arguments(Path::new(r"E:\c++studios"), Some(VS_2026_MAJOR));
        assert!(own.contains(r#"--installPath "E:\c++studios""#));
        assert!(own.contains("Windows11SDK.26100"));
        assert!(
            modify_arguments(Path::new(r"E:\c++studios"), Some(VS_2019_MAJOR))
                .contains("Windows10SDK")
        );
        assert!(modify_arguments(Path::new(r"E:\c++studios"), None).contains("Windows11SDK.22621"));
        assert_eq!(major_of("17.14.36310.24\r\n"), Some(17));
        assert_eq!(major_of(""), None);
    }

    #[test]
    fn the_sdk_folder_is_read_from_its_registry_entry() {
        let output = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows Kits\\Installed Roots\r\n    KitsRoot10    REG_SZ    D:\\Windows Kits\\10\\\r\n\r\n";
        assert_eq!(
            kits_root_from(output),
            Some(PathBuf::from(r"D:\Windows Kits\10\"))
        );
        assert_eq!(
            kits_root_from(
                "ERROR: The system was unable to find the specified registry key or value."
            ),
            None
        );
        assert_eq!(
            kits_root_from("    KitsRoot81    REG_SZ    C:\\Kits\\8.1\\"),
            None
        );
    }

    #[test]
    fn this_pc_s_build_tools_answer_with_their_missing_parts() {
        // Whatever this PC has: installed exactly when nothing is missing.
        assert_eq!(build_tools_installed(), build_tools_missing().is_empty());
    }

    #[test]
    fn a_lib_path_without_kernel32_does_not_link() {
        let dir = std::env::temp_dir().join(format!("vil-lib-{}", std::process::id()));
        let user_mode = dir.join("um");
        std::fs::create_dir_all(&user_mode).unwrap();
        let lib = format!("{};{};", dir.join("ucrt").display(), user_mode.display());
        assert!(!lib_has(&lib, "kernel32.lib"));
        std::fs::write(user_mode.join("kernel32.lib"), b"").unwrap();
        assert!(lib_has(&lib, "kernel32.lib"));
        assert!(!lib_has("", "kernel32.lib"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
