// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files and folders: links, free space, where games are found, program kinds and their
//! quarantine.

#[cfg(windows)]
use crate::platform::is_reparse_point;
use std::path::{Path, PathBuf};

#[cfg(not(windows))]
pub(crate) fn is_reparse_point(_: &std::fs::Metadata) -> bool {
    false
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
        super::windows::create_junction(target, link)
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link).map_err(|error| error.to_string())
    }
}

/// Opens a program to read it. While the file is held nobody can write to it or replace it on
/// Windows, so what was checked is what then runs; elsewhere it is only opened.
pub(crate) fn open_unchanging(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    options.open(path)
}

/// Locks the file at `path` for this program alone, until the file given back is closed or the program
/// ends; none while another has it locked. It is only opened to read, and never made. Windows only.
pub(crate) fn lock_whole(path: &Path) -> std::io::Result<Option<std::fs::File>> {
    #[cfg(windows)]
    {
        super::windows::lock_whole(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(std::io::ErrorKind::Unsupported.into())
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

/// Free bytes on the disk holding `dir`. `None` when it cannot be read.
pub(crate) fn free_bytes(dir: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        super::windows::free_bytes(dir)
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::free_bytes(dir)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = dir;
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
        super::windows::game_search_roots()
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::game_search_roots()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        super::linux::game_search_roots()
    }
}

/// Where a saved folder may be if its drive letter or volume name changed.
pub(crate) fn moved_folder_candidates(saved: &Path, tail: &Path) -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        super::windows::moved_folder_candidates(saved, tail)
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::moved_folder_candidates(saved, tail)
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
        super::windows::drive_connected(dir)
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::drive_connected(dir)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        super::linux::drive_connected(dir)
    }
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
    let mut magic = [0u8; MAGIC_LEN];
    let read = file.read(&mut magic).unwrap_or(0);
    if read >= WINDOWS_PROGRAM_MAGIC.len() && magic.starts_with(WINDOWS_PROGRAM_MAGIC) {
        return Binary::Windows;
    }
    if read >= SCRIPT_MAGIC.len() && magic.starts_with(SCRIPT_MAGIC) {
        return Binary::Script;
    }
    if read == MAGIC_LEN {
        let big_endian = u32::from_be_bytes(magic);
        if MACH_O_MAGICS.contains(&big_endian) {
            return Binary::Native;
        }
    }
    if read == MAGIC_LEN {
        let little_endian = u32::from_le_bytes(magic);
        if MACH_O_THIN_MAGICS.contains(&little_endian) {
            return Binary::Native;
        }
    }
    Binary::Unknown
}

/// The bytes [`binary_kind`] reads from a file's start.
const MAGIC_LEN: usize = 4;
/// How a Windows program starts.
const WINDOWS_PROGRAM_MAGIC: &[u8] = b"MZ";
/// How a script with an interpreter line starts.
const SCRIPT_MAGIC: &[u8] = b"#!";
/// Mach-O thin images (32 and 64 bit), also looked for read little-endian.
const MACH_O_THIN_MAGICS: [u32; 2] = [0xfeed_face, 0xfeed_facf];
/// Mach-O thin (both byte orders, 32 and 64 bit) and universal ("fat") images, read
/// big-endian.
const MACH_O_MAGICS: [u32; 6] = [
    0xfeed_face,
    0xfeed_facf,
    0xcefa_edfe,
    0xcffa_edfe,
    0xcafe_babe,
    0xbeba_feca,
];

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

/// Whether `path` is something that can be started: a file, or a `.app` bundle.
pub(crate) fn is_program(path: &Path) -> bool {
    path.is_file() || (path.extension().is_some_and(|ext| ext == "app") && path.is_dir())
}

/// Writes a file only this user may read (Linux and macOS; on Windows it is in their own profile).
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(bytes)
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, bytes)
    }
}

/// A file that only one program holds at a time: whose turn it is. Given back when dropped, or by
/// Windows when the program ends. Elsewhere nobody shares one yet, and every turn is granted.
pub(crate) struct Turn {
    _file: std::fs::File,
}

impl Turn {
    /// How often a taken turn is asked for again.
    const AGAIN: std::time::Duration = std::time::Duration::from_millis(50);

    /// The turn of `path`, waited for as long as `wait`.
    pub(crate) fn take(path: &Path, wait: std::time::Duration) -> Option<Self> {
        let until = std::time::Instant::now() + wait;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(false);
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0);
        loop {
            if let Ok(file) = options.open(path) {
                return Some(Self { _file: file });
            }
            if std::time::Instant::now() >= until {
                return None;
            }
            std::thread::sleep(Self::AGAIN);
        }
    }
}

/// `secret` as only this user of this PC can read it back ([`unseal`]): wrapped by Windows (DPAPI).
/// None where the system has no such thing, or could not.
pub(crate) fn seal(secret: &[u8]) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        super::windows::data_protection(secret, true)
    }
    #[cfg(not(windows))]
    {
        let _ = secret;
        None
    }
}

/// What [`seal`] wrapped; None for another user's, another PC's or a changed one.
pub(crate) fn unseal(sealed: &[u8]) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        super::windows::data_protection(sealed, false)
    }
    #[cfg(not(windows))]
    {
        let _ = sealed;
        None
    }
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
        super::macos::clear_quarantine(path)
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
        super::macos::is_quarantined(path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        false
    }
}
