// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Why a build failed, in words the player can act on: a known cause per check, the Windows-only
//! hint, and a full drive.

use crate::app::job::Job;
use crate::fix::fixers::disk::free_bytes;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
/// A failed build's error, or what to do when its log shows a known cause: the linker could
/// not find the Windows SDK's `kernel32.lib` (LNK1181), so the SDK is not installed (#87).
pub(crate) fn explain_build_failure(job: &Arc<Mutex<Job>>, error: String) -> String {
    let log = &job.lock().unwrap().state.log;
    build_failure_hint(log).map_or(error, str::to_owned)
}

/// What to do about a failed build whose log shows a cause the player can act on.
pub(crate) fn build_failure_hint(log: &[String]) -> Option<&'static str> {
    CAUSES
        .iter()
        .find(|(shows, _)| shows(log))
        .map(|(_, hint)| *hint)
}

/// The causes a failed build's log can show and what the player can do about each, in the
/// order they are checked: the drive and the tools on this PC first, the project's own code
/// last.
#[allow(clippy::type_complexity)]
const CAUSES: &[(fn(&[String]) -> bool, &str)] = &[
    // The drive dropped out under the build (an external one, mid-build): every write after
    // fails, with Windows' "device does not exist", "not connected" or "not ready".
    (drive_dropped, msg_str!("The drive with the install folder stopped responding or was disconnected during the build, so the build could not write its files. This is the drive, not the project: check its cable and power (an external drive works best plugged straight into the PC), let Windows scan and repair it, or move the install folder to an internal drive in Settings › Storage. Then press Install again.")),
    // The drive filled up while the build wrote its files or Cargo its downloads (#310).
    (drive_full, msg_str!("The drive is full, so the build could not write its files. Free space on the drive with the install folder (Settings › Storage) and on the one with your user folder, where Rust keeps its downloads: a build needs several GB. Then press Install again.")),
    (windows_sdk_missing, msg_str!("The Windows SDK is missing or incomplete, so Rust cannot link the program (LNK1181: a Windows library such as kernel32.lib or dbghelp.lib was not found). Press Fix and verify to install the C++ build tools with it, or add the Windows 11 SDK in the Visual Studio Installer (Modify, Individual components), then press Install again.")),
    // Smart App Control or an organisation's App Control (WDAC) policy refuses programs it
    // does not know, and every build makes new ones (#209, #211, #220).
    (app_control_blocked, msg_str!("Windows blocked the programs the build makes (os error 4551: an Application Control policy). Smart App Control, or a policy set by your school or workplace, refuses new unsigned programs, and building a project from source makes many. Check Windows Security, App & browser control, Smart App Control: while it is On, projects cannot be built on this PC. Turning it off is your choice; on some Windows versions it cannot be turned back on without resetting Windows. On a managed PC, ask its administrator. Antivirus exclusions do not change this policy.")),
    // Cargo's download folder belongs to another account or refuses writing (#246).
    (cargo_folder_denied, msg_str!("Windows refused access to Rust's download folder (.cargo), so Cargo could not keep the project's libraries. The launcher tried its own Cargo folder too. Antivirus may be holding the files: allow the launcher's install folder and the .cargo folder in your user folder, or delete the .cargo\\registry folder there, then press Install again.")),
    // A MinGW (-gnu) Rust toolchain linking through a clang without MinGW's libgcc (#166).
    (mingw_libgcc_missing, msg_str!("Rust is set up for MinGW (the -gnu toolchain), and its linker cannot find MinGW's libgcc. The launcher builds with Visual C++ instead when the C++ build tools are installed: press Fix and verify to install them, then press Install again. Or run `rustup default stable-msvc` in a terminal.")),
    // A MinGW (-gnu) Rust toolchain without MinGW's own tools: no gcc for build scripts, no
    // dlltool for the windows crates (#277).
    (mingw_tools_missing, msg_str!("Rust is set up for MinGW (the -gnu toolchain), and MinGW's tools (gcc, dlltool) are not on this PC. The launcher builds with Visual C++ instead when the C++ build tools are installed: press Fix and verify to install them, then press Install again. Or run `rustup default stable-msvc` in a terminal.")),
    // The C++ build tools' linker without their C runtime libraries (#268).
    (cpp_libraries_missing, msg_str!("The C++ build tools are missing their libraries, so Rust cannot link the program (LNK1104: msvcrt.lib). Press Fix and verify to add them, or add the MSVC C++ x64/x86 build tools and a Windows SDK in the Visual Studio Installer (Modify, Individual components), then press Install again.")),
    // The project's build compiles its own shaders with dxc, and dxc refused one (#377).
    (shader_source_refused, msg_str!("The project's own shader code (its .hlsl files) did not compile. The shader compiler on this PC (dxc, from the Windows SDK) refused it: this is a problem in the project's code, which the launcher cannot change. Tell the project's makers, and press Update once they have fixed it.")),
    // The project's build compiles its shaders with dxc, and this PC has none (#422: larp on
    // Linux, where no Windows SDK brings it).
    (shader_compiler_missing, msg_str!("This project compiles its shaders with Microsoft's shader compiler (dxc), and this PC has none. On Windows it comes with the Windows SDK. Elsewhere, download it from github.com/microsoft/DirectXShaderCompiler/releases (the linux_dxc archive on Linux) and put its bin folder on the PATH, or set DXC to the dxc program, then press Install again.")),
    // macOS: the C compiler found no SDK, so a crate's C code (cc-rs) stopped at its first
    // system header (#450: blake3, "'assert.h' file not found").
    (macos_c_headers_missing, msg_str!("The C compiler could not find macOS's C headers (such as assert.h), so a library the project uses could not be built. The Xcode Command Line Tools are missing or incomplete, which can happen after a macOS update. In Terminal run xcode-select --install; if it says they are already installed, install the Command Line Tools update that System Settings › General › Software Update offers. Then press Install again.")),
    // Last, as the causes on this PC above come first: the project's own code.
    (project_code_broken, PROJECT_CODE_BROKEN),
];

/// Whether a line of `log` contains `needle`.
fn has(log: &[String], needle: &str) -> bool {
    log.iter().any(|line| line.contains(needle))
}

/// The drive filled up while the build wrote its files or Cargo its downloads.
fn drive_full(log: &[String]) -> bool {
    log.iter().any(|line| crate::build::tools::disk_full(line))
}

/// Windows' App Control (Smart App Control or a WDAC policy) refused a program the build made.
fn app_control_blocked(log: &[String]) -> bool {
    has(log, "os error 4551") || has(log, "Application Control policy has blocked")
}

/// Windows refused Cargo's download folder.
fn cargo_folder_denied(log: &[String]) -> bool {
    has(log, "Access is denied. (os error 5)") && (has(log, ".cargo") || has(log, "cargo-home"))
}

/// A MinGW Rust toolchain linked through a clang without MinGW's libgcc.
fn mingw_libgcc_missing(log: &[String]) -> bool {
    has(log, "unable to find library -lgcc") || has(log, "cannot find -lgcc")
}

/// macOS: the C compiler found no SDK headers.
fn macos_c_headers_missing(log: &[String]) -> bool {
    cfg!(target_os = "macos") && c_headers_missing(log)
}

/// What an Install or Update does after its build failed.
#[derive(Debug, PartialEq)]
pub(crate) enum FailedBuild {
    /// The update's code does not build, and the build it replaced was put back: that one stays.
    KeepOld,
    /// The maker's release is installed instead when it has a download for this PC, whatever
    /// stopped the build. The text says why, for the log.
    TryRelease(&'static str),
    /// The build's error is the answer: the release was already looked for.
    Stop,
}

/// What follows a failed build whose error (after [`explain_build_failure`]) is `error`:
/// `old_back` when the update's earlier build was put back, `looked_before` when the release
/// was already looked for because the source was found unbuildable before the build.
pub(crate) fn failed_build(
    error: &str,
    old_back: bool,
    looked_before: bool,
    log: &[String],
) -> FailedBuild {
    // The project's own code does not build (#361, #363, #374, #379): its maker's to fix.
    let broken = error == PROJECT_CODE_BROKEN;
    // An update that does not build leaves the build it replaced, which still plays.
    if broken && old_back {
        return FailedBuild::KeepOld;
    }
    if looked_before {
        return FailedBuild::Stop;
    }
    if broken {
        return FailedBuild::TryRelease("The project's own code does not build right now; its GitHub release is installed instead when it has a download for this PC.");
    }
    // Tauri's build missing the files only its release has.
    if crate::build::release::build_needs_release(log) {
        return FailedBuild::TryRelease(
            "The build needs files that come only with the maker's release.",
        );
    }
    // A cause on this PC (missing tools, a full drive): the release needs no build, so it is
    // installed instead too. The cause stays in the log, and is the answer without a release.
    FailedBuild::TryRelease("The build failed on this PC; its GitHub release is installed instead when it has a download for this PC.")
}

/// A failed build whose log shows a mistake in the project's own code (#361, #374, #379).
pub(crate) const PROJECT_CODE_BROKEN: &str = msg_str!("This project's own code does not build right now. The build stopped on a mistake in the project itself, not on something missing from this PC, so only the project's maker can fix it. Try again after the project's next update, or pick another project.");

/// The same, for an update whose build failed while the build it replaced was put back.
pub(crate) const UPDATE_CODE_BROKEN: &str = msg_str!("This update of the project does not build. The build stopped on a mistake in the project's own code, not on something missing from this PC, so only the project's maker can fix it. Your earlier version is still installed and plays as before.");

/// Rust's error codes for a build folder or a toolchain this PC has (a crate made by another
/// Rust version, a missing standard library, a feature the installed Rust does not offer):
/// not the project's code.
pub(crate) const TOOLCHAIN_ERRORS: [&str; 5] = ["E0460", "E0463", "E0514", "E0658", "E0786"];

/// Whether clang stopped at a C standard header it could not find ("fatal error: 'assert.h'
/// file not found"): no SDK reached the compiler (#450).
pub(crate) fn c_headers_missing(log: &[String]) -> bool {
    const HEADERS: [&str; 10] = [
        "assert.h", "stdio.h", "stdlib.h", "string.h", "stddef.h", "stdint.h", "stdarg.h",
        "limits.h", "errno.h", "unistd.h",
    ];
    log.iter().any(|line| {
        line.contains("file not found")
            && HEADERS
                .iter()
                .any(|header| line.contains(&format!("fatal error: '{header}' file not found")))
    })
}

/// Whether a failed build's log shows a mistake in the project's own code: a Rust compile
/// error (`error[E0425]`, #361), the linker's unresolved symbols (LNK2019 / LNK1120, #374: a
/// Windows library the project does not link), or the project's own build script stopping
/// (#379: an input file the repo lacks). A build script in Cargo's download folder (a
/// dependency looking for something on this PC) is not counted, nor a Windows-only project
/// built off Windows.
/// Whether a build script could not start the shader compiler dxc (larp's build.rs: "dxc (dxc)
/// did not start: No such file or directory (os error 2); name the compiler in DXC").
pub(crate) fn shader_compiler_missing(log: &[String]) -> bool {
    log.iter()
        .any(|line| line.contains("did not start") && line.contains("name the compiler in DXC"))
}

pub(crate) fn project_code_broken(log: &[String]) -> bool {
    if log
        .iter()
        .any(|line| line == WINDOWS_ONLY_PROJECT || line == WINDOWS_ONLY_ON_LINUX)
    {
        return false;
    }
    let compile_error = |line: &str| {
        line.match_indices("error[E").any(|(at, _)| {
            let code = &line[at + "error[".len()..];
            !TOOLCHAIN_ERRORS.iter().any(|known| code.starts_with(known))
        })
    };
    let link_error = |line: &str| {
        line.contains("unresolved external symbol")
            || line.contains("LNK2019")
            || line.contains("LNK1120")
    };
    let script_failed = log
        .iter()
        .any(|line| line.contains("failed to run custom build command for"));
    let own_script_panicked = |line: &str| {
        script_failed
            && line.contains("panicked at")
            && ![".cargo", "cargo-home", "registry", "checkouts"]
                .iter()
                .any(|folder| line.contains(folder))
    };
    log.iter()
        .any(|line| compile_error(line) || link_error(line) || own_script_panicked(line))
}

/// Whether a build log has dxc's error for one of the project's own `.hlsl` files
/// (`<file>.hlsl:199:25: error: ...`), which its build script compiles (#377).
pub(crate) fn shader_source_refused(log: &[String]) -> bool {
    log.iter().any(|line| {
        let line = line.to_ascii_lowercase();
        [".hlsl:", ".hlsli:"].iter().any(|ext| {
            line.split(ext)
                .nth(1)
                .is_some_and(|rest| rest.contains(": error:"))
        })
    })
}

/// Whether a build log shows the drive going away: Windows' codes for a device that no longer
/// exists (433), is not connected (1167) or not ready (21), and I/O or hardware errors (1117,
/// 483). The codes, unlike their text, are the same in every language of Windows.
pub(crate) fn drive_dropped(log: &[String]) -> bool {
    log.iter().any(|line| {
        [
            "(os error 433)",
            "(os error 1167)",
            "(os error 21)",
            "(os error 1117)",
            "(os error 483)",
        ]
        .iter()
        .any(|code| line.contains(code))
    })
}

/// Whether a build log shows a MinGW toolchain whose gcc or dlltool is not installed (#277).
pub(crate) fn mingw_tools_missing(log: &[String]) -> bool {
    log.iter().any(|line| {
        let line = line.to_ascii_lowercase();
        (line.contains("failed to find tool") && line.contains("gcc"))
            || line.contains("error calling dlltool")
            || (line.contains("dlltool") && line.contains("program not found"))
    })
}

/// Whether a build log has the linker's LNK1104 error for a library of the C++ build tools'
/// C runtime (`msvcrt.lib`, `vcruntime.lib`, `libcmt.lib`, `msvcprt.lib`) (#268).
pub(crate) fn cpp_libraries_missing(log: &[String]) -> bool {
    log.iter().any(|line| {
        let line = line.to_ascii_lowercase();
        line.contains("lnk1104")
            && ["msvcrt.lib", "vcruntime.lib", "libcmt.lib", "msvcprt.lib"]
                .iter()
                .any(|lib| line.contains(lib))
    })
}

/// Whether a failed build's log shows Windows refusing Cargo's download folder (#246).
pub(crate) fn cargo_folder_refused(log: &[String]) -> bool {
    log.iter().any(|line| {
        (line.contains("Access is denied. (os error 5)")
            || line.contains("Permission denied (os error 13)"))
            && (line.contains(".cargo") || line.contains("registry"))
    })
}

/// How many of the job log's last lines are looked at for a full drive.
const FULL_DRIVE_LINES: usize = 40;
/// Bytes in a gigabyte (GiB), as the message counts them.
const BYTES_PER_GB: f64 = 1_073_741_824.0;

/// Whether the last lines of the job's log say the drive is full.
pub(crate) fn job_log_shows_full_drive(job: &Arc<Mutex<Job>>) -> bool {
    let job = job.lock().unwrap();
    job.state
        .log
        .iter()
        .rev()
        .take(FULL_DRIVE_LINES)
        .any(|line| crate::build::tools::disk_full(line))
}

/// What to do when rustup could not unpack Rust for want of space: the drive with rustup's
/// folder (`.rustup`, or `RUSTUP_HOME`) is named, with the space left on it (#310).
pub(crate) fn rust_drive_full() -> String {
    let home = crate::build::tools::rustup_home();
    let free = home
        .as_deref()
        .and_then(|home| {
            // The folder itself, else the nearest one above it that exists.
            home.ancestors().find(|dir| dir.is_dir())
        })
        .and_then(free_bytes);
    rust_drive_full_text(home.as_deref(), free)
}

/// [`rust_drive_full`]'s message for rustup's folder `home` with `free` bytes left on its drive.
pub(crate) fn rust_drive_full_text(home: Option<&Path>, free: Option<u64>) -> String {
    let folder = home.map_or_else(|| ".rustup".to_owned(), |home| home.display().to_string());
    match free {
        Some(bytes) => {
            let free = format!("{:.1} GB", bytes as f64 / BYTES_PER_GB);
            msg!(
                "The drive with Rust's folder ({folder}) is full: rustup could not unpack the Rust toolchain this project needs, and only {free} is free there. A toolchain takes about 1.5 GB, and the build needs several more. Free at least 5 GB on that drive, then press Install again."
            )
        }
        None => msg!(
            "The drive with Rust's folder ({folder}) is full: rustup could not unpack the Rust toolchain this project needs. A toolchain takes about 1.5 GB, and the build needs several more. Free at least 5 GB on that drive, then press Install again."
        ),
    }
}

/// Libraries of the Windows SDK (`Windows Kits\10\Lib\<version>\um\x64`) that Rust programs
/// and their build scripts link: std links kernel32, ntdll, ws2_32, bcrypt and others, and
/// a build script dbghelp (#311).
pub(crate) const WINDOWS_SDK_LIBS: &[&str] = &[
    "kernel32.lib",
    "dbghelp.lib",
    "advapi32.lib",
    "ntdll.lib",
    "ws2_32.lib",
    "bcrypt.lib",
    "userenv.lib",
    "user32.lib",
    "gdi32.lib",
    "ole32.lib",
    "oleaut32.lib",
    "shell32.lib",
    "uuid.lib",
    "synchronization.lib",
    "crypt32.lib",
    "secur32.lib",
    "winmm.lib",
    "d3d12.lib",
    "dxgi.lib",
    "dxguid.lib",
];

/// Whether a build log has the linker's LNK1181 error for a library of the Windows SDK.
pub(crate) fn windows_sdk_missing(log: &[String]) -> bool {
    log.iter().any(|line| {
        let line = line.to_ascii_lowercase();
        line.contains("lnk1181") && WINDOWS_SDK_LIBS.iter().any(|lib| line.contains(lib))
    })
}

/// Why a VIctory project, or another one whose code needs Windows' own libraries, cannot be
/// built on a Mac: the games are Windows-only.
pub(crate) const WINDOWS_ONLY_PROJECT: &str = msg_str!("This project's code uses Windows-only libraries (windows_sys), so it cannot be built on this system. VIctory games are Windows-only: build and play them on Windows.");

/// On Linux, where VIctory builds are built for Windows and played through Proton: another
/// project whose code needs Windows' own libraries.
pub(crate) const WINDOWS_ONLY_ON_LINUX: &str = msg_str!("This project's code uses Windows-only libraries (windows_sys), so it cannot be built on Linux. The launcher builds VIctory projects for Windows and plays them through Proton, but this one is not a VIctory build.");

/// The line the log gets when a build failed because the project's code uses a crate
/// that only builds for Windows (`windows_sys`, `windows`, `winapi`): the games are
/// Windows-only, so the project cannot be built on this system. None on Windows, or when
/// the log does not show that error.
pub(crate) fn windows_only_hint(lines: &[String], windows: bool) -> Option<&'static str> {
    if windows {
        return None;
    }
    let text = if cfg!(target_os = "linux") {
        WINDOWS_ONLY_ON_LINUX
    } else {
        WINDOWS_ONLY_PROJECT
    };
    lines
        .iter()
        .any(|line| names_missing_windows_crate(line) || configured_out_off_windows(line))
        .then_some(text)
}

/// Whether a compiler message (rendered whole, as Cargo's JSON gives it) says the code uses an
/// item that exists only on Windows: rustc's "found an item that was configured out" with the
/// `#[cfg(windows)]` (or `target_os = "windows"`) that gates it (#439).
pub(crate) fn configured_out_off_windows(message: &str) -> bool {
    message.contains("configured out")
        && (message.contains("cfg(windows)") || message.contains("target_os = \"windows\""))
}

/// Whether a compiler error line says a Windows crate, or a path in one, is not there:
/// "cannot find module or crate `windows_sys`", "unresolved import `windows::Win32`",
/// "failed to resolve: use of undeclared crate or module `winapi`" (#255, #263), "use of
/// unresolved module or unlinked crate `windows_sys`", or the standard library's own Windows
/// part, "unresolved import `std::os::windows`" (#439).
pub(crate) fn names_missing_windows_crate(line: &str) -> bool {
    const CRATES: [&str; 4] = ["windows_sys", "windows", "winapi", "windows_core"];
    const STD_WINDOWS: [&str; 2] = ["std::os::windows", "core::os::windows"];
    const MISSING: [&str; 6] = [
        "cannot find",
        "could not find",
        "unresolved",
        "undeclared",
        "failed to resolve",
        "unlinked crate",
    ];
    if !MISSING.iter().any(|needle| line.contains(needle)) {
        return false;
    }
    // Each `quoted` name in the line, and the crate it starts with.
    line.split('`').skip(1).step_by(2).any(|name| {
        CRATES.contains(&name.split("::").next().unwrap_or_default())
            || STD_WINDOWS.iter().any(|path| {
                name.strip_prefix(path)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
            })
    })
}

#[cfg(test)]
mod windows_only_hint_tests {
    use super::windows_only_hint;

    #[test]
    fn a_windows_only_crate_error_explains_the_failed_build_off_windows() {
        // The log from the Linux reports: the project uses windows_sys without a Windows guard.
        let lines = vec![
            "error[E0433]: cannot find module or crate `windows_sys` in this scope".to_string(),
            "error: could not compile `victory-loader` (lib) due to 8 previous errors".to_string(),
        ];
        assert!(windows_only_hint(&lines, false).is_some());
        // On Windows the same text is not a hint; the build fails for another reason.
        assert!(windows_only_hint(&lines, true).is_none());
        // An ordinary build failure gets no hint.
        let other = vec!["error[E0425]: cannot find function `host_resource`".to_string()];
        assert!(windows_only_hint(&other, false).is_none());
        // #255: other rustc wordings, and the `windows` crate.
        for line in [
            "error[E0432]: unresolved import `windows_sys`",
            "error[E0432]: unresolved import `windows::Win32::Graphics::Direct3D12`",
            "error[E0433]: failed to resolve: use of undeclared crate or module `windows_sys`",
            "error[E0433]: failed to resolve: use of unresolved module or unlinked crate `windows`",
            "error[E0433]: failed to resolve: could not find `Win32` in `windows_sys`",
        ] {
            assert!(
                windows_only_hint(&[line.to_string()], false).is_some(),
                "{line}"
            );
        }
        // A crate whose name only starts like one of them is not one.
        let similar = vec!["error[E0432]: unresolved import `windows_shim`".to_string()];
        assert!(windows_only_hint(&similar, false).is_none());
        // Naming the crate without an error is not one either.
        let fine = vec!["   Compiling windows-sys v0.59.0 (`windows_sys`)".to_string()];
        assert!(windows_only_hint(&fine, false).is_none());
    }

    #[test]
    fn current_rustc_wordings_of_windows_only_code_get_the_hint() {
        // #439: rustc 1.85 and later name a missing crate "unresolved module or unlinked
        // crate", and code using the standard library's Windows part or an item gated on
        // Windows fails without naming a Windows crate at all.
        for line in [
            "error[E0433]: failed to resolve: use of unresolved module or unlinked crate `windows_sys`",
            "error[E0433]: failed to resolve: use of unresolved module or unlinked crate `winapi`\n  = help: if you wanted to use a crate named `winapi`, use `cargo add winapi` to add it to your `Cargo.toml`",
            "error[E0432]: unresolved import `windows_core`",
            "error[E0432]: unresolved import `std::os::windows`",
            "error[E0432]: unresolved import `std::os::windows::io::AsRawHandle`",
            "error[E0433]: failed to resolve: could not find `windows` in `os`",
            "error[E0425]: cannot find function `map_view` in module `pe`\n  --> crates/victory-pe/src/lib.rs:40:9\nnote: found an item that was configured out\n  --> crates/victory-pe/src/pe.rs:12:8\n   |\n11 | #[cfg(windows)]\n   |       ------- the item is gated here",
            "error[E0412]: cannot find type `Device` in module `d3d`\nnote: found an item that was configured out\n   |\n 3 | #[cfg(target_os = \"windows\")]",
        ] {
            assert!(
                windows_only_hint(&[line.to_string()], false).is_some(),
                "{line}"
            );
            assert!(windows_only_hint(&[line.to_string()], true).is_none(), "{line}");
        }
        // Another standard library module, or an item configured out for another reason, is
        // not one.
        for line in [
            "error[E0432]: unresolved import `std::os::windowsx`",
            "error[E0432]: unresolved import `std::os::unix::fs::PermissionsExt`",
            "error[E0425]: cannot find function `trace` in module `log`\nnote: found an item that was configured out\n   |\n 3 | #[cfg(feature = \"trace\")]",
        ] {
            assert!(
                windows_only_hint(&[line.to_string()], false).is_none(),
                "{line}"
            );
        }
    }

    #[test]
    fn vesper_s_failed_build_off_windows_gets_the_hint_and_on_windows_does_not() {
        // #345: Vesper's loader imports windows_sys unguarded, so off Windows (its report's
        // cargo is `<home>/.cargo/bin/cargo`, no `.exe`) the crate is missing and every
        // constant after it is too. The same lines on Windows would be another failure.
        let lines: Vec<String> = [
            "error[E0433]: failed to resolve: use of unresolved module or unlinked crate `windows_sys`",
            "  --> crates/vesper-loader/src/crash.rs:14:5",
            "error[E0408]: variable `PAGE_EXECUTE_READ` is not bound in all patterns",
            "    |         variable not in all patterns",
            "help: if you meant to match on a unit struct, unit variant or a `const` item, consider making the path in the pattern qualified: `path::to::ModOrType::PAGE_EXECUTE_READ`",
            "Some errors have detailed explanations: E0408, E0433.",
            "error: could not compile `vesper-loader` (lib) due to 16 previous errors",
        ]
        .map(str::to_string)
        .to_vec();
        assert!(windows_only_hint(&lines, false).is_some());
        assert!(windows_only_hint(&lines, true).is_none());
        // Only the E0408 tail, as the issue's last 16 lines show it, names no missing crate.
        assert!(windows_only_hint(&lines[2..], false).is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::source::from_release::same_version_as;

    #[test]
    fn a_missing_c_standard_header_is_found() {
        let log = |text: &str| text.lines().map(str::to_owned).collect::<Vec<_>>();
        assert!(c_headers_missing(&log(
            "  cargo:warning=c/blake3_impl.h:4:10: fatal error: 'assert.h' file not found
      cargo:warning=1 error generated."
        )));
        // A project's own missing header is the project's.
        assert!(!c_headers_missing(&log(
            "src/x.c:1:10: fatal error: 'blake3.h' file not found"
        )));
        assert!(!c_headers_missing(&log(
            "error[E0425]: cannot find value `x`"
        )));
    }

    #[test]
    fn a_full_drive_names_rusts_folder_and_its_free_space() {
        let home = Path::new("D:/rust/.rustup");
        let text = rust_drive_full_text(Some(home), Some(300 * 1024 * 1024));
        assert!(text.contains("D:/rust/.rustup"), "{text}");
        assert!(text.contains("0.3 GB"), "{text}");
        assert!(!text.contains("damaged"), "{text}");
        let unknown = rust_drive_full_text(None, None);
        assert!(
            unknown.contains(".rustup") && unknown.contains("is full"),
            "{unknown}"
        );
    }

    #[test]
    fn a_missing_windows_sdk_is_told_from_the_linker_error() {
        let log = vec![
            "error: linking with `link.exe` failed: exit code: 1181".to_string(),
            "  = note: LINK : fatal error LNK1181: cannot open input file 'kernel32.lib'"
                .to_string(),
        ];
        assert!(windows_sdk_missing(&log));
        let other = vec![
            "  = note: LINK : fatal error LNK1181: cannot open input file 'foo.lib'".to_string(),
        ];
        assert!(!windows_sdk_missing(&other));
        // #311: serde's build script could not link dbghelp.lib.
        let dbghelp = vec![
            "  = note: LINK : fatal error LNK1181: cannot open input file 'dbghelp.lib'"
                .to_string(),
            "error: could not compile `serde` (build script) due to 1 previous error".to_string(),
        ];
        assert!(windows_sdk_missing(&dbghelp));
        assert!(build_failure_hint(&dbghelp)
            .unwrap()
            .contains("Windows SDK"));
    }

    #[test]
    fn build_failures_with_a_known_cause_are_explained() {
        let lines = |text: &str| text.lines().map(str::to_owned).collect::<Vec<_>>();
        // #209, #211, #220
        let blocked = lines("error: failed to run custom build command for `quote v1.0.47`\nCaused by:\n  An Application Control policy has blocked this file. (os error 4551)");
        assert!(build_failure_hint(&blocked)
            .unwrap()
            .contains("Smart App Control"));
        // #246
        let denied = lines("error: failed to open `C:\\Users\\x\\.cargo\\registry\\cache\\index.crates.io-1949cf8c6b5b557f\\mimalloc-0.1.52.crate`\nCaused by:\n  Access is denied. (os error 5)");
        assert!(build_failure_hint(&denied).unwrap().contains(".cargo"));
        assert!(cargo_folder_refused(&lines(
            "warning: failed to write cache, path: C:\\Users\\x\\.cargo\\registry\\index\\i/mi, error: Access is denied. (os error 5)"
        )));
        assert!(!cargo_folder_refused(&lines(
            "Access is denied. (os error 5)"
        )));
        // #166
        let gnu = lines("  = note: lld: error: unable to find library -lgcc_eh\n          lld: error: unable to find library -lgcc");
        assert!(build_failure_hint(&gnu).unwrap().contains("MinGW"));
        // #277: MinGW's gcc and dlltool are not installed.
        let no_mingw = lines("  error occurred in cc-rs: failed to find tool \"gcc.exe\": program not found (see https://docs.rs/cc/latest/cc/#compile-time-requirements for help)\nwarning: build failed, waiting for other jobs to finish...\nerror: error calling dlltool 'dlltool.exe': program not found\nerror: could not compile `windows-sys` (lib) due to 1 previous error");
        assert!(build_failure_hint(&no_mingw).unwrap().contains("dlltool"));
        assert!(mingw_tools_missing(&lines(
            "error: error calling dlltool 'dlltool.exe': program not found"
        )));
        assert!(!mingw_tools_missing(&lines(
            "warning: unused variable: `gcc`"
        )));
        // #268: the linker without the C runtime's libraries.
        let no_crt = lines("  = note: some arguments are omitted. use `--verbose` to show all linker arguments\n  = note: LINK : fatal error LNK1104: cannot open file 'msvcrt.lib'");
        assert!(build_failure_hint(&no_crt).unwrap().contains("LNK1104"));
        // #377: CNF's replacement shaders, refused by the PC's dxc.
        let hlsl = lines("  C:\\ws\\repos\\git-c5\\apps\\larp\\..\\..\\shaders\\replace\\ecbdc68c0c21db6f.compute.hlsl:199:25: error: cannot refer to class template 'matrix' without a template argument list\n      float3 r2 = asfloat(matrix.Load3(min(mb + 32u, MAX_BYTE)));");
        assert!(build_failure_hint(&hlsl).unwrap().contains(".hlsl"));
        assert!(!shader_source_refused(&lines(
            "warning: shaders/replace/a.compute.hlsl: 2 warnings"
        )));
        // #422: a twin release of the same version is up to date; a newer version is not.
        assert_eq!(
            same_version_as(Some("v1.2.4-linux"), "v1.2.4".into()),
            "v1.2.4-linux"
        );
        assert_eq!(
            same_version_as(Some("v1.2.4-linux"), "v1.2.5".into()),
            "v1.2.5"
        );
        assert_eq!(same_version_as(None, "v1.2.5".into()), "v1.2.5");
        // #422: larp's build script found no dxc (Linux); not the project's code.
        let no_dxc = lines("error: failed to run custom build command for `larp v0.1.0 (/ws/repos/larpcity_larp/apps/larp)`\n  thread 'main' (89128) panicked at apps/larp/build.rs:155:5:\n  replacement shaders:\n  dxc (dxc) did not start: No such file or directory (os error 2); name the compiler in DXC");
        assert!(build_failure_hint(&no_dxc).unwrap().contains("(dxc)"));
        assert!(!cpp_libraries_missing(&lines(
            "LINK : fatal error LNK1104: cannot open file 'target\\release\\victory.exe'"
        )));
        // #208: the Windows SDK, in any language of the linker's text.
        let sdk = lines(
            "  = note: LINK : fatal error LNK1181: не удается открыть входной файл \"kernel32.lib\"",
        );
        assert!(build_failure_hint(&sdk).unwrap().contains("Windows SDK"));
        // #310: the drive filled up during the build.
        let full = lines("error: failed to write `C:\\x\\target\\release\\deps\\libserde.rlib`\nCaused by:\n  There is not enough space on the disk. (os error 112)");
        assert!(build_failure_hint(&full).unwrap().contains("drive is full"));
        let enospc = lines("error: could not write output to /x/target/release/deps/a.o: No space left on device (os error 28)");
        assert!(build_failure_hint(&enospc)
            .unwrap()
            .contains("drive is full"));
        assert_eq!(
            build_failure_hint(&lines("error[E0308]: mismatched types")),
            Some(PROJECT_CODE_BROKEN)
        );
        assert_eq!(
            build_failure_hint(&lines("warning: unused variable: `off`")),
            None
        );
    }

    #[test]
    fn a_build_that_stops_on_the_projects_own_code_says_its_maker_must_fix_it() {
        let lines = |text: &str| text.lines().map(str::to_owned).collect::<Vec<_>>();
        // #361, #363: VIctory-lap's victory-gpu at its upstream HEAD.
        let rustc = lines("error[E0425]: cannot find function `memo_line` in this scope\nFor more information about this error, try `rustc --explain E0425`.\nerror: could not compile `victory-gpu` (lib) due to 1 previous error; 2 warnings emitted");
        assert_eq!(build_failure_hint(&rustc), Some(PROJECT_CODE_BROKEN));
        // #374: PercyScarlett's d3d12_xs does not link user32.
        let linker = lines("          d3d12_xs.rcgu.o : error LNK2019: unresolved external symbol IsWindowVisible referenced in function cb\n          d3d12_xs.dll : fatal error LNK1120: 7 unresolved externals\nerror: could not compile `d3d12_xs` (lib) due to 1 previous error; 129 warnings emitted");
        assert_eq!(build_failure_hint(&linker), Some(PROJECT_CODE_BROKEN));
        // #379: xbox-emulator's own build script needs a file its repo does not have.
        let script = lines("error: failed to run custom build command for `connectedstorageservice_proxystub v0.1.0`\n  thread 'main' (2388) panicked at crates\\compat\\connectedstorageservice_proxystub\\build.rs:5:9:\n  missing input file data/proxy_19041.bin");
        assert_eq!(build_failure_hint(&script), Some(PROJECT_CODE_BROKEN));
        // A dependency's build script looking for something on this PC is not the project's code.
        let dependency = lines("error: failed to run custom build command for `openssl-sys v0.9.100`\n  thread 'main' panicked at C:\\Users\\<private>\\.cargo\\registry\\src\\index.crates.io-1\\openssl-sys-0.9.100\\build\\find_normal.rs:190:5:\n  Could not find directory of OpenSSL installation");
        assert_eq!(build_failure_hint(&dependency), None);
        // A panic outside a build script (the launcher's own tools) is not counted either.
        assert_eq!(
            build_failure_hint(&lines("thread 'main' panicked at src/main.rs:1:1")),
            None
        );
        // Errors from the Rust installed here, or a stale build folder, are not the project's.
        for line in [
            "error[E0463]: can't find crate for `std`",
            "error[E0514]: found crate `serde` compiled by an incompatible version of rustc",
            "error[E0658]: use of unstable library feature `let_chains`",
        ] {
            assert_eq!(build_failure_hint(&lines(line)), None, "{line}");
        }
        // A cause on this PC comes first: the SDK's missing kernel32.lib beside rustc's error.
        let sdk = lines("  = note: LINK : fatal error LNK1181: cannot open input file 'kernel32.lib'\nerror[E0425]: x");
        assert!(build_failure_hint(&sdk).unwrap().contains("Windows SDK"));
        // A Windows-only project built off Windows is told as that.
        let windows_only = vec![
            "error[E0433]: cannot find module or crate `windows_sys` in this scope".to_owned(),
            WINDOWS_ONLY_PROJECT.to_owned(),
        ];
        assert_eq!(build_failure_hint(&windows_only), None);
    }

    #[test]
    fn a_drive_dropping_out_mid_build_is_named() {
        let log: Vec<String> = [
            r"error: failed to load metadata for path `D:\x\target\p\release\.fingerprint\strsim-1\invoked.timestamp`",
            "Caused by:",
            "  A device which does not exist was specified. (os error 433)",
            "error: could not compile `syn` (lib) due to 1 previous error",
        ]
        .map(String::from)
        .to_vec();
        assert!(drive_dropped(&log));
        assert!(build_failure_hint(&log).unwrap().contains("disconnected"));
        // Path errors alone are not a drive going away.
        let other = vec!["The system cannot find the path specified. (os error 3)".to_owned()];
        assert!(!drive_dropped(&other));
        assert!(!drive_dropped(&["  (os error 4331)".to_owned()]));
    }
}
