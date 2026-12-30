// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Replacing a saved file while another program (an antivirus, a backup or indexing program,
//! the running game) has the old one open for a moment.
//!
//! The launcher saves a file by writing a new one beside it and renaming that over the old one.
//! On Windows the rename fails while another program holds either file open without sharing
//! deletes; such a hold lasts a moment, so [`rename_when_free`] tries again a few times.

use std::io;
use std::path::Path;

/// How often a rename another program's hold on the file is in the way of is tried.
const RENAME_TRIES: u32 = 3;
/// The wait between two tries of the rename.
const RENAME_WAIT: std::time::Duration = std::time::Duration::from_millis(50);

/// Renames `from` over `to`, trying again while another program has one of them open (see
/// [`in_use`]). Any other error, or the last try's, is returned.
pub(crate) fn rename_when_free(from: &Path, to: &Path) -> io::Result<()> {
    rename_with(
        || std::fs::rename(from, to),
        || std::thread::sleep(RENAME_WAIT),
    )
}

/// The tries of [`rename_when_free`]: `rename` up to [`RENAME_TRIES`] times while it fails
/// with the file in use, `wait` between two tries.
fn rename_with(
    mut rename: impl FnMut() -> io::Result<()>,
    mut wait: impl FnMut(),
) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match rename() {
            Ok(()) => return Ok(()),
            Err(error) => {
                tries += 1;
                if tries >= RENAME_TRIES || !in_use(&error) {
                    return Err(error);
                }
                wait();
            }
        }
    }
}

/// Whether an error is another program having the file open (Windows' sharing violation, or
/// access denied while it is opened without sharing deletes).
fn in_use(error: &std::io::Error) -> bool {
    // Windows' system error codes (the "System Error Codes" page of the Windows docs).
    /// `ERROR_ACCESS_DENIED`.
    const ACCESS_DENIED: i32 = 5;
    /// `ERROR_SHARING_VIOLATION`.
    const SHARING_VIOLATION: i32 = 32;
    /// `ERROR_LOCK_VIOLATION`.
    const LOCK_VIOLATION: i32 = 33;
    matches!(
        error.raw_os_error(),
        Some(ACCESS_DENIED | SHARING_VIOLATION | LOCK_VIOLATION)
    ) || error.kind() == std::io::ErrorKind::PermissionDenied
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows' `ERROR_SHARING_VIOLATION`, as a rename returns it while the file is held.
    const SHARING_VIOLATION: i32 = 32;

    /// A rename that fails with each of `errors` in turn, then succeeds; with the counts of
    /// renames and waits it saw.
    fn run(errors: Vec<io::Error>) -> (io::Result<()>, usize, usize) {
        let mut errors = errors.into_iter();
        let mut renames = 0;
        let mut waits = 0;
        let result = rename_with(
            || {
                renames += 1;
                errors.next().map_or(Ok(()), Err)
            },
            || waits += 1,
        );
        (result, renames, waits)
    }

    fn held() -> io::Error {
        io::Error::from_raw_os_error(SHARING_VIOLATION)
    }

    #[test]
    fn a_file_held_for_a_moment_is_replaced_after_waiting() {
        let (result, renames, waits) = run(vec![held(), held()]);
        assert!(result.is_ok());
        assert_eq!((renames, waits), (3, 2));
    }

    #[test]
    fn another_error_is_not_tried_again() {
        let (result, renames, waits) = run(vec![io::Error::from(io::ErrorKind::NotFound)]);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!((renames, waits), (1, 0));
    }

    #[test]
    fn a_file_still_held_after_every_try_gives_the_error() {
        let tries = RENAME_TRIES as usize;
        let (result, renames, waits) = run((0..tries).map(|_| held()).collect());
        assert_eq!(result.unwrap_err().raw_os_error(), Some(SHARING_VIOLATION));
        assert_eq!((renames, waits), (tries, tries - 1));
    }

    #[test]
    fn a_rename_replaces_the_old_file() {
        let dir = std::env::temp_dir().join(format!("romevi-replace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (new, old) = (dir.join("a.json.tmp"), dir.join("a.json"));
        std::fs::write(&old, "old").unwrap();
        std::fs::write(&new, "new").unwrap();
        rename_when_free(&new, &old).unwrap();
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "new");
        assert!(!new.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
