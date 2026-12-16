// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The saves (layer 3): the backups of the game's saves, and moving them between builds.
//!
//! - [`import`]: saves taken in from another folder.
//! - [`transfer`]: the game's saves slot by slot, between larp and VIctory.
//! - [`wgs`]: a copy of an Xbox connected-storage folder.
//! - [`zip`]: saves in and out of ZIP files.

pub(crate) mod import;
pub(crate) mod transfer;
pub(crate) mod wgs;
pub(crate) mod zip;

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SAVE_PATH: &str = "7952987A/saves";

/// Moves a save folder (or a checkpoint) to `<workspace>\deleted-saves`; nothing is deleted.
/// It must be in the workspace, or in the shared saves folder (`shared`) when one is set;
/// those are kept under `deleted-saves\<id>\shared-saves\...`.
pub fn delete_save(workspace: &Path, shared: Option<&Path>, source: &Path) -> io::Result<PathBuf> {
    let workspace = workspace.canonicalize()?;
    let source = source.canonicalize()?;
    let in_shared = shared
        .and_then(|dir| dir.canonicalize().ok())
        .and_then(|dir| source.strip_prefix(dir).ok().map(Path::to_path_buf))
        .filter(|rel| rel.ends_with(SAVE_PATH))
        .map(|rel| Path::new("shared-saves").join(rel));
    let relative = match &in_shared {
        Some(rel) => rel.as_path(),
        None => source.strip_prefix(&workspace).map_err(|_| {
            io::Error::new(
                ErrorKind::InvalidInput,
                msg_str!("The save is outside ROME VI’s workspace."),
            )
        })?,
    };
    let save_folder =
        (in_shared.is_some() || relative.starts_with("data")) && relative.ends_with(SAVE_PATH);
    let checkpoint = relative.parent() == Some(Path::new("checkpoints"))
        && relative
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("Checkpoint - "));
    if !(save_folder || checkpoint) || !source.is_dir() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("This is not a ROME VI save folder."),
        ));
    }
    let deleted = workspace.join("deleted-saves");
    fs::create_dir_all(&deleted)?;
    if deleted.canonicalize()? != deleted {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("The deleted saves folder is redirected."),
        ));
    }
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let backup = deleted.join(format!("{}-{id}", std::process::id()));
    fs::create_dir(&backup)?;
    let destination = backup.join(relative);
    // A shared saves folder can be on another drive, where a rename fails: copy, then remove.
    let result = fs::create_dir_all(destination.parent().unwrap()).and_then(|()| {
        fs::rename(&source, &destination).or_else(|error| {
            if in_shared.is_none() {
                return Err(error);
            }
            copy_tree(&source, &destination).and_then(|()| fs::remove_dir_all(&source))
        })
    });
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&backup);
        return Err(error);
    }
    Ok(destination)
}

#[derive(Clone, PartialEq)]
pub enum LaunchSave {
    Continue,
    Fresh,
    Copy(PathBuf),
}

pub fn active_data(project: &Path) -> io::Result<PathBuf> {
    match fs::read_to_string(project.join("active-save")) {
        Ok(id) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => {
            let profile = project.join("profiles").join(id);
            if profile.is_dir() {
                Ok(profile)
            } else {
                Err(io::Error::new(
                    ErrorKind::NotFound,
                    msg_str!("The active save profile is missing"),
                ))
            }
        }
        Ok(_) => Err(io::Error::new(
            ErrorKind::InvalidData,
            msg_str!("Invalid active save profile"),
        )),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(project.to_owned()),
        Err(error) => Err(error),
    }
}

/// Where the active save of `project` is, or will be once the game saves: shown to the player.
pub fn active_save_folder(project: &Path) -> Option<PathBuf> {
    active_data(project).ok().map(|data| data.join(SAVE_PATH))
}

pub fn save_folder(project: &Path) -> Option<PathBuf> {
    let path = active_data(project).ok()?.join(SAVE_PATH);
    contains_files(&path).then_some(path)
}

pub fn previous_saves(project: &Path) -> Vec<(String, PathBuf)> {
    let Ok(active) = active_data(project) else {
        return Vec::new();
    };
    let mut profiles: Vec<_> = fs::read_dir(project.join("profiles"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path != &active && contains_files(&path.join(SAVE_PATH)))
        .collect();
    profiles.sort_unstable_by(|first, second| second.cmp(first));
    let mut saves: Vec<_> = profiles
        .into_iter()
        .enumerate()
        .map(|(index, path)| {
            let name = msg!("Previous save {number}", number = index + 1);
            (name, path.join(SAVE_PATH))
        })
        .collect();
    let original = project.join(SAVE_PATH);
    if active != project && contains_files(&original) {
        saves.push((msg_str!("Original save").into(), original));
    }
    saves
}

fn contains_files(path: &Path) -> bool {
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            entry.file_type().is_ok_and(|kind| {
                kind.is_file() || (kind.is_dir() && contains_files(&entry.path()))
            })
        })
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let destination = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &destination)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), destination)?;
        } else {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                msg_str!("Unsupported entry in save folder"),
            ));
        }
    }
    Ok(())
}

/// The title's folder in a build's data folder, which holds `saves` and `storage`.
const TITLE_DIR: &str = "7952987A";

/// The `storage` folder beside a build's `7952987A/saves`, when it has one: larp reads a save
/// only with it (its FAQ: copy both `saves` and `storage`, #413). None for a checkpoint.
fn storage_beside(save: &Path) -> Option<PathBuf> {
    let title = save.parent()?;
    let is_save = save.file_name()? == "saves" && title.file_name()? == TITLE_DIR;
    let storage = title.join("storage");
    (is_save && contains_files(&storage)).then_some(storage)
}

fn copy_save(from: &Path, to: &Path) -> io::Result<()> {
    if !contains_files(from) {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            msg_str!("The selected save is empty or missing"),
        ));
    }
    copy_tree(from, to)
}

pub fn prepare(project: &Path, choice: &LaunchSave) -> io::Result<PathBuf> {
    if *choice == LaunchSave::Continue {
        return active_data(project);
    }
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos()
        .to_string();
    let profiles = project.join("profiles");
    fs::create_dir_all(&profiles)?;
    let data = profiles.join(&id);
    fs::create_dir(&data)?;
    let marker = project.join(format!("active-save-{id}.tmp"));
    let result = (|| {
        if let LaunchSave::Copy(source) = choice {
            copy_save(source, &data.join(SAVE_PATH))?;
            if let Some(storage) = storage_beside(source) {
                copy_tree(&storage, &data.join(TITLE_DIR).join("storage"))?;
            }
        }
        fs::write(&marker, &id)?;
        fs::rename(&marker, project.join("active-save"))
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(marker);
        let _ = fs::remove_dir_all(data);
        return Err(error);
    }
    Ok(data)
}

/// The longest checkpoint name, in characters (the message says so).
const MAX_CHECKPOINT_NAME: usize = 60;

pub fn checkpoint(root: &Path, name: &str, source: &Path) -> io::Result<PathBuf> {
    let name = name.trim();
    if name.is_empty()
        || name.len() > MAX_CHECKPOINT_NAME
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " _-".contains(c))
    {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("Use 1–60 letters, numbers, spaces, hyphens or underscores."),
        ));
    }
    fs::create_dir_all(root)?;
    let destination = root.join(format!("Checkpoint - {name}"));
    fs::create_dir(&destination)?;
    if let Err(error) = copy_save(source, &destination) {
        let _ = fs::remove_dir_all(destination);
        return Err(error);
    }
    Ok(destination)
}

// Hash every file and include directories, rejecting links and reparse points.
// A backup is only published after the source and copy agree.
type SaveFingerprint = std::collections::BTreeMap<PathBuf, Option<Vec<u8>>>;
/// The size of each piece a file is read in to hash it, in bytes.
const HASH_BUFFER: usize = 65536;

fn checked_metadata(path: &Path) -> io::Result<fs::Metadata> {
    let metadata = fs::symlink_metadata(path)?;
    if crate::platform::is_reparse_point(&metadata) || metadata.file_type().is_symlink() {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            msg_str!("Redirected save entry"),
        ));
    }
    Ok(metadata)
}

fn fingerprint(root: &Path) -> io::Result<SaveFingerprint> {
    fn walk(root: &Path, dir: &Path, entries: &mut SaveFingerprint) -> io::Result<()> {
        use std::io::Read;
        if !checked_metadata(dir)?.is_dir() {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                msg_str!("Expected save directory"),
            ));
        }
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            let relative = path
                .strip_prefix(root)
                .map_err(io::Error::other)?
                .to_owned();
            let metadata = checked_metadata(&path)?;
            if metadata.is_dir() {
                entries.insert(relative, None);
                walk(root, &path, entries)?;
            } else if metadata.is_file() {
                let mut file = fs::File::open(&path)?;
                let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
                let mut buffer = [0; HASH_BUFFER];
                // Up to the end of the file, where a read gives 0 bytes.
                while let read @ 1.. = file.read(&mut buffer)? {
                    hash.update(&buffer[..read]);
                }
                entries.insert(relative, Some(hash.finish().as_ref().to_vec()));
            } else {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    msg_str!("Unsupported save entry"),
                ));
            }
        }
        Ok(())
    }
    let mut entries = SaveFingerprint::new();
    walk(root, root, &mut entries)?;
    Ok(entries)
}

/// Save a verified, independent checkpoint before replacing a build.
/// No active profile is changed; an incomplete copy never appears in Favourites.
pub fn before_change(
    workspace: &Path,
    project: &Path,
    operation: &str,
) -> io::Result<Option<PathBuf>> {
    let active = active_data(project)?;
    let source = active.join(SAVE_PATH);
    match fs::symlink_metadata(&source) {
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    }
    let project_real = project.canonicalize()?;
    let active_real = active.canonicalize()?;
    let source_real = source.canonicalize()?;
    if active_real != project_real.join(active.strip_prefix(project).map_err(io::Error::other)?)
        || source_real != active_real.join(SAVE_PATH)
    {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            msg_str!("Redirected active save folder"),
        ));
    }
    let before = fingerprint(&source)?;
    if !before.values().any(Option::is_some) {
        return Ok(None);
    }
    let root = workspace.join("checkpoints");
    fs::create_dir_all(&root)?;
    if root.canonicalize()? != workspace.canonicalize()?.join("checkpoints")
        || root.canonicalize()?.starts_with(&source_real)
    {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("Unsafe checkpoint destination"),
        ));
    }
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let pid = std::process::id();
    let pending = root.join(format!(".pending-{pid}-{id}"));
    let destination = root.join(format!("Checkpoint - Before {operation} {pid}-{id}"));
    fs::create_dir(&pending)?;
    let result = (|| {
        copy_tree(&source, &pending)?;
        if fingerprint(&pending)? != before || fingerprint(&source)? != before {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                msg_str!("Save changed during backup"),
            ));
        }
        if destination.try_exists()? {
            return Err(io::Error::new(
                ErrorKind::AlreadyExists,
                msg_str!("Checkpoint already exists"),
            ));
        }
        fs::rename(&pending, &destination)?;
        Ok(Some(destination))
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&pending);
    }
    result
}

/// What a save backup was made before.
/// `modded`: the saves a mod loader kept in the build's own folder (`<build>\data`), copied
/// before an update or removal replaces that folder.
pub const BACKUP_REASONS: &[&str] = &["import", "restore", "rename", "modded"];

/// One save backup: `<root>\<unix seconds>-<reason>[-n]`.
#[derive(Debug, PartialEq)]
pub struct Backup {
    pub id: String,
    pub at: u64,
    pub reason: String,
    pub bytes: u64,
}

fn parse_backup_id(id: &str) -> Option<(u64, &str)> {
    let (at, rest) = id.split_once('-')?;
    let reason = rest.split_once('-').map_or(rest, |(reason, number)| {
        if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) {
            reason
        } else {
            ""
        }
    });
    (!at.is_empty() && at.bytes().all(|b| b.is_ascii_digit()) && BACKUP_REASONS.contains(&reason))
        .then(|| Some((at.parse().ok()?, reason)))
        .flatten()
}

fn tree_bytes(path: &Path) -> u64 {
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => tree_bytes(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

/// The time to name a backup by: the one the window showed the player, when it is today's,
/// else now.
pub(crate) fn backup_time(at: Option<u64>) -> io::Result<u64> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();
    /// A day, in seconds: a time further from now than this is not today's.
    const ONE_DAY: u64 = 86_400;
    Ok(at.filter(|at| at.abs_diff(now) < ONE_DAY).unwrap_or(now))
}

fn safe_backup_root(root: &Path) -> io::Result<()> {
    fs::create_dir_all(root)?;
    let metadata = fs::symlink_metadata(root)?;
    if metadata.file_type().is_symlink() || crate::platform::is_reparse_point(&metadata) {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("The save backups folder is redirected."),
        ));
    }
    Ok(())
}

/// Copies the project's active save into `root` before something replaces it, and checks the
/// copy file by file. `None` when there is no save to keep. Returns the backup's id.
// Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), launcher/src/core/SaveTransfer.cpp
pub fn backup(
    root: &Path,
    project: &Path,
    reason: &str,
    at: Option<u64>,
) -> io::Result<Option<String>> {
    backup_from(root, &active_data(project)?, reason, at)
}

/// Copies the saves of the data folder `data` (`<data>\7952987A\saves`) into `root`, checked
/// file by file, as [`backup`] does. `None` when it holds no save.
pub fn backup_from(
    root: &Path,
    data: &Path,
    reason: &str,
    at: Option<u64>,
) -> io::Result<Option<String>> {
    debug_assert!(BACKUP_REASONS.contains(&reason));
    let source = data.join(SAVE_PATH);
    if !contains_files(&source) {
        return Ok(None);
    }
    let before = fingerprint(&source)?;
    safe_backup_root(root)?;
    let at = backup_time(at)?;
    let pid = std::process::id();
    let pending = root.join(format!(".pending-{pid}-{}", now_nanos()?));
    fs::create_dir(&pending)?;
    let result = (|| {
        copy_tree(&source, &pending)?;
        if fingerprint(&pending)? != before || fingerprint(&source)? != before {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                msg_str!("Save changed during backup"),
            ));
        }
        let mut id = format!("{at}-{reason}");
        let mut number = 1;
        while root.join(&id).try_exists()? {
            number += 1;
            id = format!("{at}-{reason}-{number}");
        }
        fs::rename(&pending, root.join(&id))?;
        Ok(Some(id))
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&pending);
    }
    result
}

#[cfg(test)]
#[test]
fn the_saves_a_loader_kept_beside_the_program_are_backed_up() {
    let dir = std::env::temp_dir().join(format!("vl-modded-saves-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let (data, root) = (dir.join("release").join("data"), dir.join("backups"));
    assert_eq!(backup_from(&root, &data, "modded", None).unwrap(), None);
    let slot = data.join(SAVE_PATH).join("user").join("slot~1").join("v1");
    fs::create_dir_all(&slot).unwrap();
    fs::write(slot.join("manifest"), b"save").unwrap();
    let id = backup_from(&root, &data, "modded", None)
        .unwrap()
        .expect("a backup");
    assert!(id.ends_with("-modded"));
    let listed = backups(&root);
    assert_eq!((listed.len(), listed[0].reason.as_str()), (1, "modded"));
    assert!(root
        .join(&id)
        .join("user")
        .join("slot~1")
        .join("v1")
        .join("manifest")
        .is_file());
    let _ = fs::remove_dir_all(&dir);
}

fn now_nanos() -> io::Result<u128> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos())
}

/// The backups in `root`, newest first.
pub fn backups(root: &Path) -> Vec<Backup> {
    let mut list: Vec<Backup> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| {
            let id = entry.file_name().to_str()?.to_owned();
            let (at, reason) = parse_backup_id(&id)?;
            Some(Backup {
                at,
                reason: reason.to_owned(),
                bytes: tree_bytes(&entry.path()),
                id,
            })
        })
        .collect();
    list.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.id.cmp(&a.id)));
    list
}

/// Puts backup `id` back as the project's active save. The save it replaces is backed up first;
/// returns that backup's id (`None` when there was no save).
pub fn restore(
    root: &Path,
    project: &Path,
    id: &str,
    at: Option<u64>,
) -> io::Result<Option<String>> {
    let source = root.join(id);
    if parse_backup_id(id).is_none() || checked_metadata(&source).map_or(true, |m| !m.is_dir()) {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            msg_str!("This save backup is missing."),
        ));
    }
    let wanted = fingerprint(&source)?;
    let kept = backup(root, project, "restore", at)?;
    let target = active_data(project)?.join(SAVE_PATH);
    let parent = target.parent().unwrap();
    fs::create_dir_all(parent)?;
    let id = now_nanos()?;
    let pid = std::process::id();
    let stage = parent.join(format!(".restore-{pid}-{id}"));
    let replaced = parent.join(format!(".replaced-{pid}-{id}"));
    let result = (|| {
        copy_tree(&source, &stage)?;
        if fingerprint(&stage)? != wanted {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                msg_str!("Save changed during backup"),
            ));
        }
        let had = fs::symlink_metadata(&target).is_ok();
        if had {
            fs::rename(&target, &replaced)?;
        }
        if let Err(error) = fs::rename(&stage, &target) {
            if had {
                let _ = fs::rename(&replaced, &target);
            }
            return Err(error);
        }
        if had {
            let _ = fs::remove_dir_all(&replaced);
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&stage);
    result.map(|()| kept)
}

/// The active save folder of a project, created when missing (for an import into a fresh one).
pub fn active_save_path(project: &Path) -> io::Result<PathBuf> {
    Ok(active_data(project)?.join(SAVE_PATH))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_and_restore_keep_every_save() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!(
            "romevi-save-backups-{}-{}",
            std::process::id(),
            now_nanos()?
        ));
        fs::create_dir(&root)?;
        let result = (|| {
            let project = root.join("project");
            let backups_root = root.join("save-backups");
            // No save yet: nothing to keep.
            assert_eq!(backup(&backups_root, &project, "import", None)?, None);
            let save = project.join(SAVE_PATH);
            fs::create_dir_all(save.join("slot"))?;
            fs::write(save.join("slot/data"), b"first")?;

            let at = backup_time(None)?;
            let first = backup(&backups_root, &project, "import", Some(at))?.unwrap();
            assert_eq!(first, format!("{at}-import"));
            // The same second again gets its own name.
            let second = backup(&backups_root, &project, "import", Some(at))?.unwrap();
            assert_eq!(second, format!("{at}-import-2"));
            // A time far from now is not trusted.
            assert_ne!(
                backup(&backups_root, &project, "import", Some(5))?.unwrap(),
                "5-import"
            );

            fs::write(save.join("slot/data"), b"second")?;
            fs::write(save.join("new"), b"added")?;
            let kept = restore(&backups_root, &project, &first, None)?.unwrap();
            assert_eq!(fs::read(save.join("slot/data"))?, b"first");
            assert!(!save.join("new").exists());
            assert_eq!(
                fs::read(backups_root.join(&kept).join("slot/data"))?,
                b"second"
            );
            assert!(kept.contains("-restore"));
            // The backup restored from is still there.
            assert_eq!(
                fs::read(backups_root.join(&first).join("slot/data"))?,
                b"first"
            );
            // No staging folders are left next to the save.
            assert_eq!(fs::read_dir(save.parent().unwrap())?.count(), 1);

            let list = backups(&backups_root);
            assert_eq!(list.len(), 4);
            assert!(list.iter().all(|b| b.bytes > 0));
            assert!(list.iter().any(|b| b.id == kept && b.reason == "restore"));

            assert!(restore(&backups_root, &project, "../project", None).is_err());
            assert!(restore(&backups_root, &project, "1-other", None).is_err());
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }

    #[test]
    fn a_copied_save_takes_its_storage_along() -> io::Result<()> {
        // #413: larp reads a save only with the `storage` folder beside it.
        let root = std::env::temp_dir().join(format!(
            "romevi-save-storage-{}-{}",
            std::process::id(),
            now_nanos()?
        ));
        fs::create_dir(&root)?;
        let result = (|| {
            let other = root.join("other");
            fs::create_dir_all(other.join(SAVE_PATH))?;
            fs::write(other.join(SAVE_PATH).join("slot"), b"save")?;
            fs::create_dir_all(other.join(TITLE_DIR).join("storage"))?;
            fs::write(other.join(TITLE_DIR).join("storage/meta"), b"meta")?;
            let project = root.join("project");
            let data = prepare(&project, &LaunchSave::Copy(other.join(SAVE_PATH)))?;
            assert_eq!(fs::read(data.join(SAVE_PATH).join("slot"))?, b"save");
            assert_eq!(
                fs::read(data.join(TITLE_DIR).join("storage/meta"))?,
                b"meta"
            );
            // A checkpoint has no storage beside it.
            let checkpoint = root.join("checkpoints").join("Checkpoint - a");
            fs::create_dir_all(&checkpoint)?;
            fs::write(checkpoint.join("slot"), b"cp")?;
            let data = prepare(&project, &LaunchSave::Copy(checkpoint))?;
            assert!(!data.join(TITLE_DIR).join("storage").exists());
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }

    #[test]
    fn backup_ids_are_strict() {
        assert_eq!(
            parse_backup_id("1700000000-import"),
            Some((1700000000, "import"))
        );
        assert_eq!(
            parse_backup_id("1700000000-restore-3"),
            Some((1700000000, "restore"))
        );
        assert_eq!(
            parse_backup_id("1700000000-rename"),
            Some((1700000000, "rename"))
        );
        assert_eq!(parse_backup_id("1700000000-storage"), None);
        assert_eq!(parse_backup_id("1700000000-import-x"), None);
        assert_eq!(parse_backup_id("x-import"), None);
        assert_eq!(parse_backup_id(".pending-1-2"), None);
    }

    #[test]
    fn backup_preserves_active_profile_and_uses_shared_source() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!(
            "romevi-backup-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(io::Error::other)?
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        let result = (|| {
            let workspace = root.join("workspace");
            let shared = root.join("shared");
            fs::create_dir_all(&workspace)?;
            assert!(before_change(&workspace, &shared, "update")?.is_none());
            let active = prepare(&shared, &LaunchSave::Fresh)?;
            let source = active.join(SAVE_PATH);
            fs::create_dir_all(source.join("slot"))?;
            fs::write(source.join("slot/data"), b"original")?;
            let first = before_change(&workspace, &shared, "update")?.unwrap();
            let second = before_change(&workspace, &shared, "rollback")?.unwrap();
            assert_ne!(first, second);
            assert_eq!(fingerprint(&first)?, fingerprint(&source)?);
            assert_eq!(active_data(&shared)?, active);
            fs::write(source.join("slot/data"), b"changed")?;
            assert_eq!(fs::read(first.join("slot/data"))?, b"original");
            fs::write(shared.join("active-save"), b"invalid")?;
            assert!(before_change(&workspace, &shared, "update").is_err());
            assert_eq!(fs::read_dir(workspace.join("checkpoints"))?.count(), 2);
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }

    #[test]
    fn deleting_a_checkpoint_preserves_its_contents_and_rejects_other_folders() -> io::Result<()> {
        let root =
            std::env::temp_dir().join(format!("romevi-deleted-saves-{}", std::process::id()));
        fs::create_dir(&root)?;
        let result = (|| {
            let checkpoint = root.join("checkpoints/Checkpoint - Example");
            fs::create_dir_all(&checkpoint)?;
            fs::write(checkpoint.join("manifest"), b"example")?;
            assert!(delete_save(&root, None, &root.join("checkpoints")).is_err());
            let deleted = delete_save(&root, None, &checkpoint)?;
            assert!(!checkpoint.exists());
            assert_eq!(fs::read(deleted.join("manifest"))?, b"example");
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }

    #[test]
    fn deleting_a_shared_save_keeps_it_in_the_workspace() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("romevi-shared-saves-{}", std::process::id()));
        let workspace = root.join("workspace");
        let shared = root.join("shared");
        fs::create_dir_all(&workspace)?;
        let result = (|| {
            let save = shared.join(SAVE_PATH);
            fs::create_dir_all(&save)?;
            fs::write(save.join("slot"), b"shared")?;
            // Without the shared folder named, it is outside the workspace and refused.
            assert!(delete_save(&workspace, None, &save).is_err());
            // A folder in the shared folder that is not a save is refused too.
            assert!(delete_save(&workspace, Some(&shared), &shared.join("7952987A")).is_err());
            let deleted = delete_save(&workspace, Some(&shared), &save)?;
            assert!(!save.exists());
            assert!(deleted.starts_with(workspace.canonicalize()?.join("deleted-saves")));
            assert!(deleted.ends_with(Path::new("shared-saves").join(SAVE_PATH)));
            assert_eq!(fs::read(deleted.join("slot"))?, b"shared");
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }

    #[test]
    fn fresh_and_copied_profiles_preserve_original_and_checkpoint() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("romevi-saves-{}", std::process::id()));
        fs::create_dir(&root)?;
        let result = (|| {
            let project = root.join("project");
            let original = project.join(SAVE_PATH);
            fs::create_dir_all(&original)?;
            fs::write(original.join("slot"), b"original")?;
            let checkpoints = root.join("checkpoints");
            checkpoint(&checkpoints, "Intro complete", &original)?;

            let fresh = prepare(&project, &LaunchSave::Fresh)?;
            assert_eq!(active_data(&project)?, fresh);
            assert!(save_folder(&project).is_none());
            assert_eq!(
                previous_saves(&project),
                vec![("Original save".into(), original.clone())]
            );

            let snapshot = checkpoints.join("Checkpoint - Intro complete");
            let copied = prepare(&project, &LaunchSave::Copy(snapshot.clone()))?;
            let slot = copied.join(SAVE_PATH).join("slot");
            assert_eq!(prepare(&project, &LaunchSave::Continue)?, copied);
            assert_eq!(fs::read(&slot)?, b"original");
            fs::write(slot, b"changed")?;
            assert_eq!(fs::read(snapshot.join("slot"))?, b"original");
            assert_eq!(fs::read(original.join("slot"))?, b"original");
            assert!(prepare(&project, &LaunchSave::Copy(root.join("missing"))).is_err());
            assert_eq!(active_data(&project)?, copied);
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }
}
