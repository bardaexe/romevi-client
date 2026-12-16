// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Updating a build found on this PC (Add a build › On this PC, `found_programs`) from its
//! GitHub release, where it is.
//!
//! A release folder the player unpacked themselves says its version in the program's version
//! resource (or a `*launcher*` program's beside it), else in the first `## x.y.z` heading of the
//! CHANGELOG.md beside it ([`version_of`]). When that is known and the repo's latest release
//! is newer ([`is_newer`]), the window offers Update. With no version there is no claim.
//!
//! Update downloads the release's ZIP, checks it against GitHub's checksum and the release's
//! `SHA256SUMS.txt`, and unpacks it over the folder ([`extract_over`]): nothing is deleted;
//! the player's saves and caches (`data`, `cache`, `crashes`) and settings (`*.ini`, `*.cfg`)
//! that are already there stay as they are; other files of the release replace the folder's,
//! and a `*.json` replaced is copied first to `.romevi-backup-<date>` beside the folder.

use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// Top folders of a build whose files the player made: never replaced.
const PLAYER_FOLDERS: &[&str] = &["data", "cache", "crashes", "saves"];
/// Settings the player may have edited: kept when already there.
const SETTINGS: &[&str] = &["ini", "cfg"];
/// Files that may hold the player's choices: copied to the backup before they are replaced.
const BACKED_UP: &[&str] = &["ini", "cfg", "json"];
/// The largest program read for its version.
const MAX_PROGRAM: u64 = 512 * 1024 * 1024;

/// `x.y.z` (or `x.y`) at the start of `text`, a leading `v` allowed; what follows a `-` or
/// a space is ignored.
pub(crate) fn semver(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim();
    let text = text
        .strip_prefix('v')
        .or_else(|| text.strip_prefix('V'))
        .unwrap_or(text);
    let end = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let mut parts = text[..end].trim_end_matches('.').split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = match parts.next() {
        Some(part) => part.parse().ok()?,
        None => 0,
    };
    Some((major, minor, patch))
}

/// Whether the release `latest` is newer than the `installed` version. False when either is
/// not a version.
pub(crate) fn is_newer(latest: &str, installed: &str) -> bool {
    matches!((semver(latest), semver(installed)), (Some(l), Some(i)) if l > i)
}

/// The version in a Windows program's fixed version resource (its product version, else its
/// file version): `0.4.15` for 0.4.15.0. None when it has none, or 0.0.0.
pub(crate) fn program_version(bytes: &[u8]) -> Option<String> {
    // VS_FIXEDFILEINFO: signature 0xFEEF04BD, struct version 1.0, then the file version and
    // the product version, each as two little-endian u32 (major<<16|minor, patch<<16|build).
    const SIGNATURE: [u8; 4] = [0xBD, 0x04, 0xEF, 0xFE];
    /// The bytes of one of the structure's `u32`s.
    const WORD_BYTES: usize = 4;
    /// Where the structure's version is, after the signature, and the version it must be (1.0).
    const STRUCT_VERSION_AT: usize = 4;
    const STRUCT_VERSION_1_0: u32 = 0x0001_0000;
    /// Where the file version and the product version start (each two `u32`s: high, low).
    const FILE_VERSION_AT: usize = 8;
    const PRODUCT_VERSION_AT: usize = 16;
    /// A version `u32` holds two numbers: the first in its high 16 bits, the second in its low.
    const HALF_BITS: u32 = 16;
    const LOW_HALF: u32 = 0xFFFF;
    let word = |at: usize| -> Option<u32> {
        bytes
            .get(at..at + WORD_BYTES)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let pair = |at: usize| -> Option<(u32, u32)> { Some((word(at)?, word(at + WORD_BYTES)?)) };
    let mut from = 0;
    while let Some(found) = bytes[from..]
        .windows(SIGNATURE.len())
        .position(|w| w == SIGNATURE)
    {
        let at = from + found;
        from = at + SIGNATURE.len();
        if word(at + STRUCT_VERSION_AT) != Some(STRUCT_VERSION_1_0) {
            continue;
        }
        let version =
            |(high, low): (u32, u32)| (high >> HALF_BITS, high & LOW_HALF, low >> HALF_BITS);
        let file = version(pair(at + FILE_VERSION_AT)?);
        let product = version(pair(at + PRODUCT_VERSION_AT)?);
        return [product, file]
            .into_iter()
            .find(|v| *v != (0, 0, 0))
            .map(|(a, b, c)| format!("{a}.{b}.{c}"));
    }
    None
}

/// The first `## x.y.z` heading of a changelog.
pub(crate) fn changelog_version(text: &str) -> Option<String> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("## "))
        .find_map(|heading| {
            let heading = heading.trim().trim_start_matches('[');
            semver(heading).map(|(a, b, c)| format!("{a}.{b}.{c}"))
        })
}

fn read_version_of(program: &Path) -> Option<String> {
    let size = std::fs::metadata(program).ok()?.len();
    if size > MAX_PROGRAM {
        return None;
    }
    program_version(&std::fs::read(program).ok()?)
}

/// The version of the release folder that `exe`, the program Play starts, is in: the program's
/// own, else a `*launcher*` program's beside it, else its CHANGELOG.md's. None when not told.
pub(crate) fn version_of(exe: &Path) -> Option<String> {
    let folder = exe.parent()?;
    if let Some(version) = read_version_of(exe) {
        return Some(version);
    }
    let mut launchers: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path != exe
                && path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_ascii_lowercase())
                    .is_some_and(|name| name.contains("launcher") && name.ends_with(".exe"))
        })
        .collect();
    launchers.sort();
    if let Some(version) = launchers.iter().find_map(|path| read_version_of(path)) {
        return Some(version);
    }
    ["CHANGELOG.md", "changelog.md", "CHANGELOG.MD"]
        .iter()
        .find_map(|name| std::fs::read_to_string(folder.join(name)).ok())
        .and_then(|text| changelog_version(&text))
}

/// Whether a release's `SHA256SUMS.txt` agrees with `hex` for `name`: None when it does not list it.
pub(crate) fn sums_agree(sums: &str, name: &str, hex: &str) -> Option<bool> {
    sums.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        let sum = words.next()?;
        let file = words.next()?.trim_start_matches('*');
        let file = file.rsplit(['/', '\\']).next().unwrap_or(file);
        (file == name).then(|| sum.eq_ignore_ascii_case(hex))
    })
}

/// The SHA-256 of a file, in lowercase hex.
pub(crate) fn sha256_of(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    /// How much of the file is read at a time: 1 MiB.
    const READ_BUFFER: usize = 1 << 20;
    let mut buffer = vec![0u8; READ_BUFFER];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => digest.update(&buffer[..read]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(digest
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// What [`extract_over`] did.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Placed {
    /// Files written (new or replacing the folder's).
    pub written: usize,
    /// The folder's files left as they were (saves, caches, settings), relative.
    pub kept: Vec<String>,
    /// The folder's files copied to the backup before they were replaced, relative.
    pub backed_up: Vec<String>,
}

/// `folder/../.romevi-backup-<stamp>/<folder's name>`: where replaced files are copied.
pub(crate) fn backup_dir(folder: &Path, stamp: &str) -> PathBuf {
    let name = folder.file_name().map_or_else(
        || "build".into(),
        |name| name.to_string_lossy().into_owned(),
    );
    folder
        .parent()
        .unwrap_or(folder)
        .join(format!(".romevi-backup-{stamp}"))
        .join(name)
}

/// Today's date and time as `YYYYMMDD-HHMMSS` (UTC), for a backup folder's name.
pub(crate) fn stamp_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let (days, rest) = (secs.div_euclid(SECS_PER_DAY), secs.rem_euclid(SECS_PER_DAY));
    // Howard Hinnant's civil_from_days.
    let days_from_era_start = days + DAYS_TO_EPOCH;
    let era = days_from_era_start.div_euclid(DAYS_PER_ERA);
    let day_of_era = days_from_era_start - era * DAYS_PER_ERA;
    let year_of_era = (day_of_era - day_of_era / (DAYS_PER_FOUR_YEARS - 1)
        + day_of_era / DAYS_PER_CENTURY
        - day_of_era / (DAYS_PER_ERA - 1))
        / DAYS_PER_YEAR;
    let day_of_year = day_of_era
        - (DAYS_PER_YEAR * year_of_era + year_of_era / LEAP_EVERY
            - year_of_era / YEARS_PER_CENTURY);
    let month_from_march = (MONTHS_PER_GROUP * day_of_year + 2) / DAYS_PER_FIVE_MONTHS;
    let day = day_of_year - (DAYS_PER_FIVE_MONTHS * month_from_march + 2) / MONTHS_PER_GROUP + 1;
    let month = if month_from_march < MARCH_TO_DECEMBER {
        month_from_march + MARCH
    } else {
        month_from_march + MARCH - MONTHS_PER_YEAR
    };
    let year = year_of_era + era * YEARS_PER_ERA + i64::from(month <= FEBRUARY);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rest / SECS_PER_HOUR,
        rest % SECS_PER_HOUR / SECS_PER_MINUTE,
        rest % SECS_PER_MINUTE
    )
}

/// Seconds in a day, an hour and a minute.
const SECS_PER_DAY: i64 = 86_400;
const SECS_PER_HOUR: i64 = 3600;
const SECS_PER_MINUTE: i64 = 60;
/// Days from 0000-03-01, where the algorithm's eras start, to 1970-01-01.
const DAYS_TO_EPOCH: i64 = 719_468;
/// Days in an era: the 400 years after which the Gregorian calendar repeats.
const DAYS_PER_ERA: i64 = 146_097;
/// Years in an era.
const YEARS_PER_ERA: i64 = 400;
/// Days in a century without its fourth-century leap day.
const DAYS_PER_CENTURY: i64 = 36_524;
/// Days in four years with their leap day.
const DAYS_PER_FOUR_YEARS: i64 = 1461;
/// Days in a common year.
const DAYS_PER_YEAR: i64 = 365;
/// Every this many years is a leap year...
const LEAP_EVERY: i64 = 4;
/// ...except every century.
const YEARS_PER_CENTURY: i64 = 100;
/// The days of five months from March (March to July, and again August to December).
const DAYS_PER_FIVE_MONTHS: i64 = 153;
/// The months in a group of [`DAYS_PER_FIVE_MONTHS`].
const MONTHS_PER_GROUP: i64 = 5;
/// The algorithm's year starts in March: months March to December come first.
const MARCH_TO_DECEMBER: i64 = 10;
/// March's month number.
const MARCH: i64 = 3;
/// Months in a year.
const MONTHS_PER_YEAR: i64 = 12;
/// February's month number: January and February belong to the next calendar year.
const FEBRUARY: i64 = 2;

fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Unpacks the release ZIP `zip` over `folder`, which holds the program named `program`. The
/// ZIP's folder that holds that program is what goes into `folder` (a ZIP that wraps its files
/// in a top folder is unpacked from inside it); files elsewhere in the ZIP are left out. Errs,
/// changing nothing, when the ZIP has no `program`. Nothing in `folder` is deleted; see the
/// module's notes for what is kept and what is copied to `backup` first.
pub(crate) fn extract_over(
    zip: &Path,
    folder: &Path,
    program: &str,
    backup: &Path,
) -> Result<Placed, String> {
    let file = std::fs::File::open(zip).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|error| format!("The release download is not a ZIP that opens: {error}"))?;
    // Where the program sits in the ZIP: its folder is the build's top.
    let mut top: Option<PathBuf> = None;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|error| error.to_string())?;
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        if entry.is_file()
            && path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(program))
        {
            let parent = path.parent().map(Path::to_path_buf).unwrap_or_default();
            // The shallowest one, should a copy sit deeper too.
            if top
                .as_ref()
                .is_none_or(|t| parent.components().count() < t.components().count())
            {
                top = Some(parent);
            }
        }
    }
    let Some(top) = top else {
        return Err(format!(
            "The release has no {program}, the program this build plays, so it was not unpacked over the folder."
        ));
    };
    let mut placed = Placed::default();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| error.to_string())?;
        if !entry.is_file() {
            continue;
        }
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        let Ok(relative) = path.strip_prefix(&top) else {
            continue;
        };
        if relative.as_os_str().is_empty()
            || relative
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            continue;
        }
        let relative = relative.to_path_buf();
        let shown = relative.to_string_lossy().replace('\\', "/");
        let to = folder.join(&relative);
        let first = relative
            .components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let nested = relative.components().count() > 1;
        let extension = extension_of(&relative);
        if to.exists() {
            if to.is_dir() {
                placed.kept.push(shown);
                continue;
            }
            if (nested && PLAYER_FOLDERS.contains(&first.as_str()))
                || SETTINGS.contains(&extension.as_str())
            {
                placed.kept.push(shown);
                continue;
            }
            if BACKED_UP.contains(&extension.as_str()) {
                let copy = backup.join(&relative);
                if let Some(parent) = copy.parent() {
                    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
                }
                std::fs::copy(&to, &copy).map_err(|error| {
                    format!("Could not back up {shown} before replacing it: {error}")
                })?;
                placed.backed_up.push(shown.clone());
            }
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        // Through a side file, so a stop half-way never leaves a cut-off program.
        let mut side = to.clone().into_os_string();
        side.push(".romevi-new");
        let side = PathBuf::from(side);
        let written = (|| {
            let mut out = std::fs::File::create(&side)?;
            std::io::copy(&mut entry, &mut out)?;
            out.sync_all()?;
            drop(out);
            std::fs::rename(&side, &to)
        })();
        if let Err(error) = written {
            let _ = std::fs::remove_file(&side);
            return Err(format!("Could not write {shown}: {error}"));
        }
        placed.written += 1;
    }
    Ok(placed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn versions_are_read_with_or_without_a_v() {
        assert_eq!(semver("v0.5.4"), Some((0, 5, 4)));
        assert_eq!(semver("0.4.15"), Some((0, 4, 15)));
        assert_eq!(semver("1.2"), Some((1, 2, 0)));
        assert_eq!(semver("v1.2.4-linux"), Some((1, 2, 4)));
        assert_eq!(semver("nightly"), None);
        assert_eq!(semver(""), None);
    }

    #[test]
    fn a_newer_release_is_told_by_its_numbers_not_its_text() {
        assert!(is_newer("v0.5.4", "0.4.15"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(!is_newer("v0.4.15", "0.4.15"));
        assert!(!is_newer("v0.4.14", "0.4.15"));
        assert!(!is_newer("nightly", "0.4.15"));
        assert!(!is_newer("v0.5.4", "unknown"));
    }

    #[test]
    fn the_changelog_tells_the_version_from_its_first_heading() {
        let text = "# vodka\n\n## 0.4.15 — Fixed v0.4.14 Package\n\n## 0.4.14\n";
        assert_eq!(changelog_version(text).as_deref(), Some("0.4.15"));
        assert_eq!(
            changelog_version("## [1.3.0] - 2026-12-01").as_deref(),
            Some("1.3.0")
        );
        assert_eq!(
            changelog_version("## Unreleased\n## 2.0.1").as_deref(),
            Some("2.0.1")
        );
        assert_eq!(changelog_version("# Nothing"), None);
    }

    fn fixed_info(file: (u32, u32), product: (u32, u32)) -> Vec<u8> {
        let mut bytes = b"MZ padding VS_VERSION_INFO\0\0".to_vec();
        // A stray signature with the wrong struct version is passed over.
        bytes.extend([0xBD, 0x04, 0xEF, 0xFE, 9, 9, 9, 9]);
        bytes.extend([0xBD, 0x04, 0xEF, 0xFE]);
        for word in [0x0001_0000, file.0, file.1, product.0, product.1] {
            bytes.extend(u32::to_le_bytes(word));
        }
        bytes
    }

    #[test]
    fn a_programs_version_resource_gives_its_version() {
        // 0.4.15.0
        assert_eq!(
            program_version(&fixed_info((4, 15 << 16), (4, 15 << 16))).as_deref(),
            Some("0.4.15")
        );
        // Product 0.0.0: the file version is taken.
        assert_eq!(
            program_version(&fixed_info(((1 << 16) | 2, 3 << 16), (0, 0))).as_deref(),
            Some("1.2.3")
        );
        assert_eq!(program_version(&fixed_info((0, 0), (0, 0))), None);
        assert_eq!(program_version(b"MZ no resource"), None);
    }

    #[test]
    fn sha256sums_are_matched_by_file_name() {
        let sums = "abc123  vodka-win64.zip\nDEF  *other.zip\n";
        assert_eq!(sums_agree(sums, "vodka-win64.zip", "ABC123"), Some(true));
        assert_eq!(sums_agree(sums, "other.zip", "abc"), Some(false));
        assert_eq!(sums_agree(sums, "missing.zip", "abc"), None);
    }

    fn zip_of(path: &Path, files: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn an_update_unpacks_over_the_folder_and_keeps_the_players_files() {
        let root = std::env::temp_dir().join(format!(
            "vil-found-update-{}-{}",
            std::process::id(),
            stamp_now()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("vodka");
        std::fs::create_dir_all(folder.join("data")).unwrap();
        std::fs::write(folder.join("vodka.exe"), "old program").unwrap();
        std::fs::write(folder.join("data/save.dat"), "my save").unwrap();
        std::fs::write(folder.join("bindings.ini"), "jump=space # edited").unwrap();
        std::fs::write(folder.join("RTXMFG-Universal.json"), "{\"mine\":true}").unwrap();
        std::fs::write(folder.join("quit1.png"), "only mine").unwrap();
        let zip = root.join("vodka-win64.zip");
        zip_of(
            &zip,
            &[
                ("vodka-win64/vodka.exe", "new program"),
                ("vodka-win64/bindings.ini", "jump=w"),
                ("vodka-win64/data/save.dat", "a default save"),
                ("vodka-win64/RTXMFG-Universal.json", "{\"mine\":false}"),
                ("vodka-win64/SDL3.dll", "new dll"),
                ("vodka-win64/licenses/sdl.txt", "license"),
                ("README.txt", "outside the build's folder"),
            ],
        );
        let backup = backup_dir(&folder, "20261210-000000");
        let placed = extract_over(&zip, &folder, "vodka.exe", &backup).unwrap();

        let read = |p: &str| std::fs::read_to_string(folder.join(p)).unwrap();
        assert_eq!(read("vodka.exe"), "new program");
        assert_eq!(read("SDL3.dll"), "new dll");
        assert_eq!(read("licenses/sdl.txt"), "license");
        // The player's save, settings and own files are as they were.
        assert_eq!(read("data/save.dat"), "my save");
        assert_eq!(read("bindings.ini"), "jump=space # edited");
        assert_eq!(read("quit1.png"), "only mine");
        // A replaced settings file is in the backup beside the folder.
        assert_eq!(read("RTXMFG-Universal.json"), "{\"mine\":false}");
        assert_eq!(
            std::fs::read_to_string(backup.join("RTXMFG-Universal.json")).unwrap(),
            "{\"mine\":true}"
        );
        assert!(backup.starts_with(&root));
        assert!(!folder.join("README.txt").exists());
        assert!(!root.join("README.txt").exists());
        assert_eq!(placed.written, 4);
        assert_eq!(placed.backed_up, vec!["RTXMFG-Universal.json".to_string()]);
        assert_eq!(
            placed.kept,
            vec!["bindings.ini".to_string(), "data/save.dat".to_string()]
        );
        // No side files are left.
        assert!(std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .all(|e| !e.file_name().to_string_lossy().ends_with(".romevi-new")));

        // A ZIP without the build's program changes nothing.
        let other = root.join("other.zip");
        zip_of(&other, &[("something.exe", "x")]);
        assert!(extract_over(&other, &folder, "vodka.exe", &backup).is_err());
        assert_eq!(read("vodka.exe"), "new program");
        assert!(!folder.join("something.exe").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_without_a_version_makes_no_update_claim() {
        let root = std::env::temp_dir().join(format!("vil-found-version-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("vodka.exe");
        std::fs::write(&exe, "no resource").unwrap();
        assert_eq!(version_of(&exe), None);
        std::fs::write(
            root.join("vodka-launcher.exe"),
            fixed_info((4, 15 << 16), (0, 0)),
        )
        .unwrap();
        assert_eq!(version_of(&exe).as_deref(), Some("0.4.15"));
        std::fs::remove_file(root.join("vodka-launcher.exe")).unwrap();
        std::fs::write(root.join("CHANGELOG.md"), "## 0.4.15 — Fixed\n").unwrap();
        assert_eq!(version_of(&exe).as_deref(), Some("0.4.15"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
