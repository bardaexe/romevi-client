// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows files and drives: reparse points and junctions, free space, the drives a game is looked
//! for on.

use crate::platform::hide_window;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

pub(crate) fn is_reparse_point(metadata: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & 0x400 != 0
}

/// See [`crate::platform::lock_whole`]. The range is all there can be, as Rust's own file locks take
/// it, so the two keep each other out.
pub(crate) fn lock_whole(path: &Path) -> std::io::Result<Option<std::fs::File>> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{ERROR_IO_PENDING, ERROR_LOCK_VIOLATION};
    use windows_sys::Win32::Storage::FileSystem::{
        LockFileEx, LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY,
    };
    let file = std::fs::File::open(path)?;
    // SAFETY: the handle is the open file's, and `from` (its beginning) lives through the call.
    let locked = unsafe {
        let mut from = std::mem::zeroed();
        let how = LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY;
        LockFileEx(file.as_raw_handle(), how, 0, u32::MAX, u32::MAX, &mut from)
    };
    if locked != 0 {
        return Ok(Some(file));
    }
    let error = std::io::Error::last_os_error();
    let taken = [ERROR_LOCK_VIOLATION, ERROR_IO_PENDING].map(|code| Some(code as i32));
    if taken.contains(&error.raw_os_error()) {
        Ok(None)
    } else {
        Err(error)
    }
}

/// A junction from `link` to the folder `target` (`mklink /J`, no administrator rights needed).
pub(crate) fn create_junction(
    target: &std::path::Path,
    link: &std::path::Path,
) -> Result<(), String> {
    let mut command = Command::new("cmd");
    command
        .args(["/D", "/C", "mklink", "/J"])
        .arg(link)
        .arg(target);
    hide_window(&mut command);
    let out = command.output().map_err(|error| error.to_string())?;
    if out.status.success() && link.is_dir() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// A path's drive root, in components: its letter (`D:`) and the root folder.
const DRIVE_ROOT_COMPONENTS: usize = 2;

/// Free bytes on the volume holding `dir`, read with `fsutil`.
pub(crate) fn free_bytes(dir: &Path) -> Option<u64> {
    let drive: String = dir
        .components()
        .take(DRIVE_ROOT_COMPONENTS)
        .collect::<PathBuf>()
        .display()
        .to_string();
    let mut command = Command::new("fsutil");
    command.args(["volume", "diskfree", &drive]);
    hide_window(&mut command);
    let output = command.output().ok()?;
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

/// Every connected fixed or removable drive, C: to Z:. Not network drives or CDs, which would
/// make the walk slow.
pub(crate) fn game_search_roots() -> Vec<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    (b'C'..=b'Z')
        .map(|letter| format!("{}:\\", letter as char))
        .filter(|root| {
            let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call.
            searchable_drive(unsafe { GetDriveTypeW(wide.as_ptr()) })
        })
        .map(PathBuf::from)
        .filter(|root| root.is_dir())
        .collect()
}

/// `GetDriveTypeW`'s kinds of drive.
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
#[cfg(test)]
const DRIVE_REMOTE: u32 = 4;
#[cfg(test)]
const DRIVE_CDROM: u32 = 5;
const DRIVE_RAMDISK: u32 = 6;

/// Whether a drive of this `GetDriveTypeW` kind is searched for the game: removable, fixed or
/// a RAM disk. Not a network drive, a CD/DVD, 0 or 1 (unknown, no root).
fn searchable_drive(kind: u32) -> bool {
    matches!(kind, DRIVE_REMOVABLE | DRIVE_FIXED | DRIVE_RAMDISK)
}

/// The same folder on another drive (an external SSD that came back as F:
/// instead of E:), for a folder whose drive letter changed.
pub(crate) fn moved_folder_candidates(_saved: &Path, tail: &Path) -> Vec<PathBuf> {
    (b'A'..=b'Z')
        .map(|letter| PathBuf::from(format!("{}:\\", letter as char)))
        .map(|root| root.join(tail))
        .collect()
}

/// Whether the drive a folder is on is connected. A folder without a drive
/// letter counts as connected.
pub(crate) fn drive_connected(dir: &Path) -> bool {
    match dir.components().next() {
        Some(Component::Prefix(_)) => dir
            .components()
            .take(DRIVE_ROOT_COMPONENTS)
            .collect::<PathBuf>()
            .exists(),
        _ => true,
    }
}

/// Windows' data protection (DPAPI) over `data`, for this user on this PC, without any prompt:
/// wrapped (`protect`), or unwrapped.
pub(crate) fn data_protection(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(data.len()).ok()?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: `input` names `data`, which is only read; Windows allocates `output`, copied and
    // freed below.
    unsafe {
        let done = if protect {
            CryptProtectData(&input, null(), null(), null(), null(), flags, &mut output)
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                flags,
                &mut output,
            )
        };
        if done == 0 || output.pbData.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Some(bytes)
    }
}

#[cfg(test)]
mod game_search_tests {
    use super::{searchable_drive, DRIVE_CDROM, DRIVE_FIXED, DRIVE_REMOTE, DRIVE_REMOVABLE};

    #[test]
    fn only_local_drives_are_searched_for_the_game() {
        assert!(searchable_drive(DRIVE_FIXED));
        assert!(searchable_drive(DRIVE_REMOVABLE)); // a USB disk
        assert!(!searchable_drive(DRIVE_REMOTE)); // network
        assert!(!searchable_drive(DRIVE_CDROM)); // CD/DVD
        assert!(!searchable_drive(1)); // no root
        assert!(!searchable_drive(0)); // unknown
    }
}
