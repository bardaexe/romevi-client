// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

/// The most a save ZIP may hold, in bytes...
const MAX_BYTES: u64 = 128 * 1024 * 1024;
/// ...and in files.
const MAX_FILES: usize = 4096;
/// The longest file or folder name in a save, in bytes.
const MAX_COMPONENT_LEN: usize = 128;
/// The longest save name, in characters (the message says so).
const MAX_SAVE_NAME: usize = 60;
/// The most folders a save's files may sit in below `saves`.
const MAX_SAVE_DEPTH: usize = 12;
/// `COM1`..`COM9` and `LPT1`..`LPT9`: Windows' reserved device names of a word and a digit.
const DEVICE_NAME_LEN: usize = 4;

fn invalid(message: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message)
}

fn safe_component(value: &str) -> bool {
    let upper = value.to_ascii_uppercase();
    !value.is_empty()
        && value.len() <= MAX_COMPONENT_LEN
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_~".contains(&byte))
        && !matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(upper.len() == DEVICE_NAME_LEN
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.as_bytes()[DEVICE_NAME_LEN - 1].is_ascii_digit())
}

pub fn import(root: &Path, input: &Path) -> io::Result<(String, PathBuf)> {
    let name = input
        .file_stem()
        .and_then(|name| name.to_str())
        .ok_or_else(|| invalid(msg_str!("The ZIP needs a valid filename.")))?;
    let name = name.trim();
    if name.is_empty()
        || name.len() > MAX_SAVE_NAME
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b" _-".contains(&byte))
    {
        return Err(invalid(msg_str!(
            "Rename the ZIP using up to 60 letters, numbers, spaces, hyphens, or underscores."
        )));
    }
    let file = File::open(input)?;
    if file.metadata()?.len() > MAX_BYTES {
        return Err(invalid(msg_str!("This save ZIP is too large.")));
    }
    let mut archive = ZipArchive::new(file)?;
    if archive.len() > MAX_FILES {
        return Err(invalid(msg_str!(
            "This save ZIP contains too many entries."
        )));
    }
    fs::create_dir_all(root)?;
    let destination = root.join(format!("Checkpoint - {name}"));
    if destination.exists() {
        return Err(io::Error::new(
            ErrorKind::AlreadyExists,
            msg_str!("A checkpoint with this name already exists. Rename the ZIP to import a separate copy."),
        ));
    }
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let stage = root.join(format!(".import-{}-{id}", std::process::id()));
    fs::create_dir(&stage)?;
    let result = (|| {
        let mut total = 0;
        let mut manifests = 0;
        let mut save_root = None;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            if entry.is_dir() {
                continue;
            }
            let full = entry.name()?;
            let parts: Vec<_> = full.split('/').collect();
            // The files under `7952987A/saves`: its two parts.
            const SAVE_FOLDER_PARTS: usize = 2;
            let Some(start) = parts
                .windows(SAVE_FOLDER_PARTS)
                .position(|pair| pair[0].eq_ignore_ascii_case("7952987A") && pair[1] == "saves")
                .map(|i| i + SAVE_FOLDER_PARTS)
                .or_else(|| (parts.first() == Some(&"saves")).then_some(1))
            else {
                continue;
            };
            let relative = &parts[start..];
            if entry.enclosed_name().is_none()
                || entry.is_symlink()
                || relative.is_empty()
                || relative.len() > MAX_SAVE_DEPTH
                || !relative.iter().all(|part| safe_component(part))
            {
                return Err(invalid(msg_str!("The ZIP contains an unsafe save entry.")));
            }
            let prefix = parts[..start].join("/");
            if save_root
                .as_ref()
                .is_some_and(|previous| previous != &prefix)
            {
                return Err(invalid(msg_str!(
                    "The ZIP contains more than one save folder."
                )));
            }
            save_root = Some(prefix);
            let size = entry.size();
            if size > MAX_BYTES - total {
                return Err(invalid(msg_str!(
                    "The extracted saves exceed the size limit."
                )));
            }
            let path = relative
                .iter()
                .fold(stage.clone(), |path, part| path.join(part));
            if relative.last() == Some(&"manifest") {
                manifests += 1;
            }
            fs::create_dir_all(path.parent().unwrap())?;
            let mut output = OpenOptions::new().write(true).create_new(true).open(path)?;
            if io::copy(&mut (&mut entry).take(size + 1), &mut output)? != size {
                return Err(invalid(msg_str!(
                    "A ZIP entry did not match its declared size."
                )));
            }
            total += size;
        }
        if manifests == 0 {
            return Err(invalid(msg_str!(
                "No VIctory save manifests were found in the ZIP."
            )));
        }
        fs::rename(&stage, &destination)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&stage);
    }
    result?;
    Ok((name.into(), destination))
}

pub fn export(source: &Path, destination: &Path) -> io::Result<()> {
    let mut archive = ZipWriter::new(io::Cursor::new(Vec::new()));
    let mut limits = (0, 0);
    write_tree(&mut archive, source, "7952987A/saves", &mut limits)?;
    if limits.0 == 0 {
        return Err(invalid(msg_str!("This save has no files to export.")));
    }
    let bytes = archive.finish()?.into_inner();
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    if let Err(error) = file.write_all(&bytes) {
        drop(file);
        let _ = fs::remove_file(destination);
        return Err(error);
    }
    Ok(())
}

fn write_tree(
    archive: &mut ZipWriter<io::Cursor<Vec<u8>>>,
    source: &Path,
    prefix: &str,
    limits: &mut (usize, u64),
) -> io::Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name
            .to_str()
            .filter(|name| safe_component(name))
            .ok_or_else(|| invalid(msg_str!("A save entry has an unsupported filename.")))?;
        let path = format!("{prefix}/{name}");
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if prefix.matches('/').count() >= MAX_SAVE_DEPTH {
                return Err(invalid(msg_str!("The save folder is nested too deeply.")));
            }
            write_tree(archive, &entry.path(), &path, limits)?;
        } else if kind.is_file() {
            if limits.0 >= MAX_FILES || limits.1 >= MAX_BYTES {
                return Err(invalid(msg_str!("This save exceeds the export limits.")));
            }
            archive.start_file(path, SimpleFileOptions::default())?;
            let max = MAX_BYTES - limits.1;
            let written = io::copy(&mut File::open(entry.path())?.take(max + 1), archive)?;
            if written > max {
                return Err(invalid(msg_str!(
                    "This save exceeds the export size limit."
                )));
            }
            limits.0 += 1;
            limits.1 += written;
        } else {
            return Err(invalid(msg_str!(
                "The save folder contains an unsupported entry."
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn exports_and_imports_a_save_without_overwriting_checkpoints() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("romevi-zip-{}", std::process::id()));
    fs::create_dir(&root)?;
    let result = (|| {
        let source = root.join("source");
        let slot = "0009000000000001/00000000-0000-0000-0000-00007952987a/Player~example/v1";
        fs::create_dir_all(source.join(slot))?;
        fs::write(source.join(slot).join("manifest"), b"example manifest")?;
        fs::write(source.join(slot).join("0"), b"example save")?;
        let archive = root.join("Example Save.zip");
        export(&source, &archive)?;
        assert!(export(&source, &archive).is_err());
        let checkpoints = root.join("checkpoints");
        let (name, imported) = import(&checkpoints, &archive)?;
        assert_eq!(name, "Example Save");
        assert_eq!(fs::read(imported.join(slot).join("0"))?, b"example save");
        assert!(import(&checkpoints, &archive).is_err());
        Ok(())
    })();
    fs::remove_dir_all(root)?;
    result
}
