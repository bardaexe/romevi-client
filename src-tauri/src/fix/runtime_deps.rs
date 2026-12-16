// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! Developer mode: what a build needs around it to run on this PC, each part found or not.
//! On macOS that is the runner (CrossOver, or Wine / Game Porting Toolkit), its bottles,
//! D3DMetal, MoltenVK, Rosetta and MetalFX's files; on Linux the Vulkan loader and drivers,
//! glibc and WebKitGTK; on Windows the Direct3D 12, Vulkan and Visual C++ runtimes. With a
//! build, also the libraries its program links (`otool -L` on macOS, `ldd` on Linux).
//!
//! Looked at only when asked (Settings › Developer, `--runtime-deps`, the agent tool's `deps`):
//! the checks start programs. Paths are scrubbed by the caller where they leave the PC.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Serialize, Debug)]
pub(crate) struct Dep {
    /// Stable id, for the window's text and for agents.
    pub id: &'static str,
    /// The part's own name (not translated).
    pub name: &'static str,
    pub found: bool,
    /// A version, a count or a path.
    pub detail: Option<String>,
    /// Builds cannot run without it on this system.
    pub required: bool,
}

#[derive(Serialize, Debug)]
pub(crate) struct Library {
    pub name: String,
    /// Where it resolves; None when the system cannot find it.
    pub path: Option<String>,
}

#[derive(Serialize, Debug)]
pub(crate) struct Report {
    pub system: &'static str,
    pub deps: Vec<Dep>,
    /// The build's program, when one was asked about and found.
    pub program: Option<String>,
    /// What kind of program it is: "windows" (runs through a runner off Windows), "native".
    pub program_kind: Option<&'static str>,
    pub libraries: Vec<Library>,
    pub notes: Vec<String>,
}

/// The first line a program prints, or None when it cannot run.
fn first_line(program: &str, args: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    crate::platform::hide_window(&mut command);
    let out = command
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

fn output_of(program: &str, args: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    crate::platform::hide_window(&mut command);
    let out = command.output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn dep(
    id: &'static str,
    name: &'static str,
    found: bool,
    detail: Option<String>,
    required: bool,
) -> Dep {
    Dep {
        id,
        name,
        found,
        detail,
        required,
    }
}

/// The value of `key` in an Info.plist's XML (`<key>K</key><string>V</string>`).
fn plist_string(text: &str, key: &str) -> Option<String> {
    let at = text.find(&format!("<key>{key}</key>"))?;
    let rest = &text[at..];
    let start = rest.find("<string>")? + "<string>".len();
    let end = rest[start..].find("</string>")?;
    Some(rest[start..start + end].trim().to_string())
}

/// `ldconfig -p` knows a library whose name starts with `stem`.
fn ldconfig_has(cache: &str, stem: &str) -> Option<String> {
    cache
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with(stem))
        .and_then(|line| line.split("=>").nth(1))
        .map(|path| path.trim().to_string())
}

/// The Vulkan drivers (ICD files) the loader would find.
fn vulkan_icds() -> Vec<String> {
    let mut dirs: Vec<PathBuf> = vec!["/usr/share/vulkan/icd.d".into(), "/etc/vulkan/icd.d".into()];
    if let Some(data) = std::env::var_os("XDG_DATA_DIRS") {
        dirs.extend(std::env::split_paths(&data).map(|dir| dir.join("vulkan/icd.d")));
    }
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(Path::new(&home).join(".local/share/vulkan/icd.d"));
    }
    let mut out: Vec<String> = dirs
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".json"))
        .collect();
    out.sort();
    out.dedup();
    out
}

fn macos_deps(notes: &mut Vec<String>) -> Vec<Dep> {
    let mut deps = Vec::new();
    deps.push(dep(
        "macos",
        "macOS",
        true,
        first_line("sw_vers", &["-productVersion"]),
        true,
    ));
    let arm = first_line("sysctl", &["-n", "hw.optional.arm64"]).as_deref() == Some("1");
    if arm {
        let rosetta = Command::new("/usr/bin/arch")
            .args(["-x86_64", "/usr/bin/true"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        deps.push(dep("rosetta", "Rosetta 2", rosetta, None, true));
        if !rosetta {
            notes.push("Windows builds run through an x86-64 Wine: install Rosetta with `softwareupdate --install-rosetta --agree-to-license`.".into());
        }
    }
    let crossover = crate::play::runner::crossover_wine();
    let app = crossover.as_deref().and_then(|wine| {
        wine.ancestors()
            .find(|folder| {
                folder
                    .extension()
                    .is_some_and(|extension| extension == "app")
            })
            .map(Path::to_path_buf)
    });
    let version = app
        .as_ref()
        .and_then(|bundle| std::fs::read_to_string(bundle.join("Contents/Info.plist")).ok())
        .and_then(|plist| plist_string(&plist, "CFBundleShortVersionString"));
    deps.push(dep(
        "crossover",
        "CrossOver",
        crossover.is_some(),
        version,
        false,
    ));
    let bottles = crate::play::runner::bottles();
    deps.push(dep(
        "bottles",
        "CrossOver bottles",
        !bottles.is_empty(),
        (!bottles.is_empty()).then(|| bottles.join(", ")),
        false,
    ));
    let wine = crate::play::runner::found_wine();
    deps.push(dep(
        "wine",
        "Wine / Game Porting Toolkit",
        wine.is_some(),
        wine.as_ref().map(|path| path.display().to_string()),
        false,
    ));
    let support = app
        .as_ref()
        .map(|bundle| bundle.join("Contents/SharedSupport/CrossOver"));
    let d3dmetal = support
        .as_ref()
        .map(|shared| shared.join("lib64/apple_gptk/external/D3DMetal.framework"))
        .filter(|path| path.exists());
    deps.push(dep("d3dmetal", "D3DMetal", d3dmetal.is_some(), None, false));
    let moltenvk = [
        support
            .as_ref()
            .map(|shared| shared.join("lib64/libMoltenVK.dylib")),
        Some(PathBuf::from("/opt/homebrew/lib/libMoltenVK.dylib")),
        Some(PathBuf::from("/usr/local/lib/libMoltenVK.dylib")),
    ]
    .into_iter()
    .flatten()
    .find(|path| path.is_file());
    deps.push(dep("moltenvk", "MoltenVK", moltenvk.is_some(), None, false));
    deps.push(dep(
        "metalfx",
        "MetalFX (Streamline files)",
        crate::play::runner::metalfx_dir().is_some(),
        None,
        false,
    ));
    let runner = crate::play::runner::current();
    deps.push(dep(
        "runner",
        "Runner in use",
        runner.is_some(),
        runner.map(|found| found.describe()),
        true,
    ));
    if crossover.is_none() && wine.is_none() {
        notes.push("No runner found: Windows builds need CrossOver or Wine / Game Porting Toolkit on a Mac (Settings › Game and tools).".into());
    }
    deps
}

fn linux_deps(notes: &mut Vec<String>) -> Vec<Dep> {
    let mut deps = Vec::new();
    deps.push(dep(
        "glibc",
        "glibc",
        true,
        first_line("getconf", &["GNU_LIBC_VERSION"]),
        true,
    ));
    let cache = output_of("ldconfig", &["-p"])
        .or_else(|| output_of("/sbin/ldconfig", &["-p"]))
        .unwrap_or_default();
    let loader = ldconfig_has(&cache, "libvulkan.so.1");
    deps.push(dep(
        "vulkan",
        "Vulkan loader (libvulkan.so.1)",
        loader.is_some(),
        loader.clone(),
        true,
    ));
    let icds = vulkan_icds();
    deps.push(dep(
        "vulkan_icd",
        "Vulkan drivers (ICDs)",
        !icds.is_empty(),
        (!icds.is_empty()).then(|| icds.join(", ")),
        true,
    ));
    let gpus = output_of("vulkaninfo", &["--summary"]).map(|summary| {
        summary
            .lines()
            .filter_map(|line| {
                line.trim()
                    .strip_prefix("deviceName")
                    .map(|rest| rest.trim_start_matches([' ', '=']).trim().to_string())
            })
            .collect::<Vec<_>>()
            .join(", ")
    });
    deps.push(dep(
        "vulkaninfo",
        "vulkaninfo (vulkan-tools)",
        gpus.is_some(),
        gpus.filter(|names| !names.is_empty()),
        false,
    ));
    let webkit = ldconfig_has(&cache, "libwebkit2gtk-4.1.so");
    let appimage = std::env::var_os("APPIMAGE").is_some();
    deps.push(dep(
        "webkit",
        "WebKitGTK 4.1",
        webkit.is_some() || appimage,
        if appimage {
            Some("bundled in the AppImage".into())
        } else {
            webkit
        },
        true,
    ));
    let wine = first_line("wine", &["--version"]);
    deps.push(dep("wine", "Wine", wine.is_some(), wine, false));
    notes.push("On Linux the launcher runs native builds only: it does not start Windows programs through Wine or Proton.".into());
    if loader.is_none() || icds.is_empty() {
        notes.push("Install the Vulkan loader and your GPU's Vulkan driver: on Debian and Ubuntu `sudo apt install libvulkan1 mesa-vulkan-drivers vulkan-tools`, on Fedora `sudo dnf install vulkan-loader mesa-vulkan-drivers vulkan-tools`, on Arch `sudo pacman -S vulkan-icd-loader vulkan-tools` and your driver.".into());
    }
    deps
}

fn windows_deps() -> Vec<Dep> {
    let system = std::env::var_os("SystemRoot")
        .map(|root| Path::new(&root).join("System32"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32"));
    let has = |dll: &str| system.join(dll).is_file();
    vec![
        dep(
            "d3d12",
            "Direct3D 12 (d3d12.dll)",
            has("d3d12.dll"),
            None,
            true,
        ),
        dep("dxgi", "DXGI (dxgi.dll)", has("dxgi.dll"), None, true),
        dep(
            "vcruntime",
            "Visual C++ runtime (vcruntime140.dll)",
            has("vcruntime140.dll"),
            None,
            true,
        ),
        dep(
            "vulkan",
            "Vulkan loader (vulkan-1.dll)",
            has("vulkan-1.dll"),
            None,
            false,
        ),
    ]
}

/// The libraries `program` links and where each resolves. Native programs only.
fn libraries(program: &Path) -> Vec<Library> {
    let path = program.display().to_string();
    if cfg!(target_os = "macos") {
        let text = output_of("otool", &["-L", &path]).unwrap_or_default();
        text.lines()
            .skip(1)
            .filter_map(|line| line.trim().split(" (").next().map(str::to_string))
            .filter(|name| !name.is_empty())
            .map(|name| {
                let found = !name.starts_with('/')
                    || Path::new(&name).exists()
                    || name.starts_with("/System/")
                    || name.starts_with("/usr/lib/");
                Library {
                    path: found.then(|| name.clone()),
                    name,
                }
            })
            .collect()
    } else if cfg!(windows) {
        Vec::new()
    } else {
        let text = output_of("ldd", &[&path]).unwrap_or_default();
        parse_ldd(&text)
    }
}

fn parse_ldd(text: &str) -> Vec<Library> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let (name, rest) = line
                .split_once("=>")
                .map_or((line, ""), |(left, right)| (left.trim(), right.trim()));
            let name = name.split(" (").next()?.trim().to_string();
            if name.is_empty() || name.starts_with("linux-vdso") {
                return None;
            }
            let path = if rest.starts_with("not found") {
                None
            } else {
                Some(rest.split(" (").next().unwrap_or(&name).trim().to_string())
                    .filter(|path| !path.is_empty())
                    .or(Some(name.clone()))
            };
            Some(Library { name, path })
        })
        .collect()
}

/// The report for this PC, and for `program` when given.
pub(crate) fn report(program: Option<&Path>) -> Report {
    let mut notes = Vec::new();
    let (system, deps) = if cfg!(target_os = "macos") {
        ("macos", macos_deps(&mut notes))
    } else if cfg!(windows) {
        ("windows", windows_deps())
    } else {
        ("linux", linux_deps(&mut notes))
    };
    let program = program.filter(|path| path.is_file());
    let windows_program = program.is_some_and(|path| {
        matches!(
            crate::platform::binary_kind(path),
            crate::platform::Binary::Windows
        )
    });
    let libraries = match program {
        Some(path) if !windows_program => libraries(path),
        _ => Vec::new(),
    };
    if windows_program && !cfg!(windows) {
        notes.push("The build is a Windows program: it runs through the runner, so its libraries are the runner's.".into());
    }
    let missing = libraries
        .iter()
        .filter(|library| library.path.is_none())
        .count();
    if missing > 0 {
        notes.push(format!(
            "{missing} librar{} the program links cannot be found.",
            if missing == 1 { "y" } else { "ies" }
        ));
    }
    Report {
        system,
        deps,
        program: program.map(|path| path.display().to_string()),
        program_kind: program.map(|_| if windows_program { "windows" } else { "native" }),
        libraries,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ldd_output_marks_what_is_missing() {
        let text = "\tlinux-vdso.so.1 (0x00007ffd)\n\tlibvulkan.so.1 => not found\n\tlibc.so.6 => /lib/x86_64-linux-gnu/libc.so.6 (0x00007f)\n\t/lib64/ld-linux-x86-64.so.2 (0x00007f)\n";
        let libs = parse_ldd(text);
        assert_eq!(libs.len(), 3);
        assert_eq!(libs[0].name, "libvulkan.so.1");
        assert!(libs[0].path.is_none());
        assert_eq!(
            libs[1].path.as_deref(),
            Some("/lib/x86_64-linux-gnu/libc.so.6")
        );
        assert!(libs[2].path.is_some());
    }

    #[test]
    fn plist_versions_are_read() {
        let text = "<dict><key>CFBundleShortVersionString</key>\n<string>25.1.0</string></dict>";
        assert_eq!(
            plist_string(text, "CFBundleShortVersionString").as_deref(),
            Some("25.1.0")
        );
    }

    #[test]
    fn ldconfig_lines_resolve() {
        let cache = "\tlibvulkan.so.1 (libc6,x86-64) => /usr/lib/x86_64-linux-gnu/libvulkan.so.1\n";
        assert_eq!(
            ldconfig_has(cache, "libvulkan.so.1").as_deref(),
            Some("/usr/lib/x86_64-linux-gnu/libvulkan.so.1")
        );
        assert!(ldconfig_has(cache, "libwebkit").is_none());
    }
}
