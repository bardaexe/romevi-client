// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The build tools: Git's certificates, Visual Studio's tools and their environment.

use std::path::PathBuf;

/// The git settings that make it check a server's certificate against the system's own store
/// (#360): on Windows, git's schannel backend, which reads Windows' certificate store, where an
/// antivirus or company proxy that inspects secure connections puts its root. Git on macOS and
/// Linux uses the system's list already: nothing to add there.
pub(crate) fn git_system_certificates() -> &'static [&'static str] {
    #[cfg(windows)]
    {
        &super::windows::GIT_SYSTEM_CERTIFICATES
    }
    #[cfg(not(windows))]
    {
        &[]
    }
}

/// Whether the C++ build tools (Windows), Xcode Command Line Tools (macOS)
/// or the system C compiler (Linux) are installed: Rust needs their linker.
pub(crate) fn build_tools_installed() -> bool {
    #[cfg(windows)]
    {
        super::windows::build_tools_installed()
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::build_tools_installed()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        super::linux::build_tools_installed()
    }
}

/// What Rust still needs of the C++ build tools on Windows, by the Visual Studio Installer's
/// names for them; empty when nothing is missing, and always elsewhere.
pub(crate) fn build_tools_missing() -> Vec<&'static str> {
    #[cfg(windows)]
    {
        super::windows::build_tools_missing()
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
        super::windows::msvc_env()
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
    super::windows::forget_msvc_env();
}

/// Variables a build's C compiler needs that the launcher's `PATH` can leave out (macOS:
/// `SDKROOT`, the SDK `xcrun` names). Programs found before `/usr/bin` (the Command Line
/// Tools' own `cc`, Homebrew's) do not ask `xcrun` for the SDK, so a crate's C code
/// (cc-rs) failed with "'assert.h' file not found" (#450). Empty when `SDKROOT` is set
/// already, when no SDK is found, and on other systems.
pub(crate) fn build_env() -> Vec<(String, String)> {
    #[cfg(target_os = "macos")]
    {
        super::macos::build_env()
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
    super::macos::forget_build_env();
}

/// The Visual Studio Installer and its command line (for [`run_setup`]) that add the C++
/// tools and the Windows SDK to a Visual Studio install already on this PC (Windows). None
/// elsewhere, and on Windows when no Visual Studio install is there.
pub(crate) fn build_tools_modify() -> Option<(PathBuf, String)> {
    #[cfg(windows)]
    {
        super::windows::build_tools_modify()
    }
    #[cfg(not(windows))]
    {
        None
    }
}
