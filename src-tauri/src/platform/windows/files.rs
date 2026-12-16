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

/// A junction from `link` to the folder `target` (`mklink /J`, no administrator rights needed).
pub(crate) fn create_junction(
    target: &std::path::Path,
    link: &std::path::Path,
) -> Result<(), String> {
    let mut c = Command::new("cmd");
    c.args(["/D", "/C", "mklink", "/J"]).arg(link).arg(target);
    hide_window(&mut c);
    let out = c.output().map_err(|error| error.to_string())?;
    if out.status.success() && link.is_dir() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// Free bytes on the volume holding `dir`, read with `fsutil`.
pub(crate) fn free_bytes(dir: &Path) -> Option<u64> {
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

/// Whether a drive of this `GetDriveTypeW` kind is searched for the game: 2 (removable),
/// 3 (fixed) or 6 (RAM disk). Not 4 (network), 5 (CD/DVD), 0 or 1 (unknown, no root).
fn searchable_drive(kind: u32) -> bool {
    matches!(kind, 2 | 3 | 6)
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
        Some(Component::Prefix(_)) => dir.components().take(2).collect::<PathBuf>().exists(),
        _ => true,
    }
}

#[cfg(test)]
mod game_search_tests {
    use super::searchable_drive;

    #[test]
    fn only_local_drives_are_searched_for_the_game() {
        assert!(searchable_drive(3)); // fixed
        assert!(searchable_drive(2)); // removable (a USB disk)
        assert!(!searchable_drive(4)); // network
        assert!(!searchable_drive(5)); // CD/DVD
        assert!(!searchable_drive(1)); // no root
        assert!(!searchable_drive(0)); // unknown
    }
}
