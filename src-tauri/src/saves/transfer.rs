// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The game's saves as larp and VIctory keep them, slot by slot: finding the saves another
//! launcher keeps and copying them into a build's save, renaming a slot, and the picture a slot
//! keeps.
//!
//! Under `<data>\7952987A\saves\<user>\<configuration>\` each slot is a folder
//! (`<name>~<hash>`, see [`container_folder`]) of numbered versions (`v1`, `v2`, …; the highest
//! is the slot). A version's `manifest` is length-prefixed strings (`u32` little-endian, UTF-8):
//! the slot's name, the name the game shows, then its data files' names; data file `i` is the
//! file `i` beside it. A change is written as larp writes a save: a new version as `v<n>.new`,
//! renamed to `v<n>` when whole, so a slot is never half-written. What is inside the data files
//! is the game's own and is never changed.
//!
//! Other launchers' folders are only read. Only `saves` and `storage` are copied: never
//! `settings.ini` or `temp`, which larp's FAQ says make the game crash when copied.
// Adapted from Ignition (zro-zro-zro-zro/Ignition, MIT), Saves.cs and SavesPage.cs.

use crate::runtime::own_saves;
use crate::saves::wgs::container_folder;
use std::collections::HashSet;
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The game's title folder inside a data folder.
pub const TITLE: &str = "7952987A";
/// How deep below `saves` slots are looked for, and how many folders at most.
const MAX_DEPTH: usize = 6;
const MAX_FOLDERS: usize = 4000;
/// The largest manifest read, in bytes.
const MAX_MANIFEST: u64 = 1 << 20;
/// The longest name the game shows that a rename writes (Ignition's limit).
const MAX_DISPLAY: usize = 200;
/// How much of each data file is searched for a picture, and the largest picture returned.
const PICTURE_SCAN: u64 = 16 << 20;
const MAX_PICTURE: usize = 8 << 20;
/// What is never copied from another launcher, at any depth.
const NEVER_COPY: &[&str] = &["settings.ini", "temp"];

fn invalid(message: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message)
}

/// A link, junction or reparse point is never followed.
fn linked(path: &Path) -> bool {
    fs::symlink_metadata(path).map_or(true, |metadata| {
        metadata.file_type().is_symlink() || crate::platform::is_reparse_point(&metadata)
    })
}

/// One slot: its current version.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    /// Its folder below `saves` (`<user>/<configuration>/<name>~<hash>`).
    pub relative: PathBuf,
    pub name: String,
    /// The name the game shows; the slot's name when that is empty.
    pub display: String,
    /// Its manifest's time (when the game saved it), in Unix seconds.
    pub modified: Option<u64>,
    pub bytes: u64,
    blobs: Vec<String>,
    /// The current version's folder.
    version: PathBuf,
}

/// The strings of a manifest; `None` when the bytes are not one.
pub fn parse_manifest(bytes: &[u8]) -> Option<Vec<String>> {
    /// Each string's length comes first, as a little-endian `u32`.
    const LENGTH_BYTES: usize = std::mem::size_of::<u32>();
    let mut parts = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        let len = u32::from_le_bytes(bytes.get(at..at + LENGTH_BYTES)?.try_into().ok()?) as usize;
        at += LENGTH_BYTES;
        let text = bytes.get(at..at.checked_add(len)?)?;
        parts.push(String::from_utf8(text.to_vec()).ok()?);
        at += len;
    }
    Some(parts)
}

/// A manifest of these strings.
pub fn manifest<'a>(parts: impl IntoIterator<Item = &'a str>) -> Vec<u8> {
    let mut out = Vec::new();
    for part in parts {
        out.extend_from_slice(&(part.len() as u32).to_le_bytes());
        out.extend_from_slice(part.as_bytes());
    }
    out
}

fn unix(time: io::Result<SystemTime>) -> Option<u64> {
    time.ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

/// The number of a version folder: `v<n>`, or `v<n>.new` when `staged` is allowed.
fn version_number(name: &str, staged: bool) -> Option<u64> {
    let digits = name.strip_prefix(['v', 'V'])?;
    let digits = if staged {
        digits.strip_suffix(".new").unwrap_or(digits)
    } else {
        digits
    };
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// The slot in `container`: its highest version whose manifest reads, whose data files are all
/// there, and whose name is the one the folder is named for.
fn read_slot(container: &Path, relative: PathBuf) -> Option<Slot> {
    let folder = container.file_name()?.to_str()?;
    let mut versions: Vec<(u64, PathBuf)> = fs::read_dir(container)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let version = version_number(entry.file_name().to_str()?, false)?;
            let path = entry.path();
            (!linked(&path) && path.is_dir()).then_some((version, path))
        })
        .collect();
    versions.sort_by_key(|v| std::cmp::Reverse(v.0));
    versions.into_iter().find_map(|(_, version)| {
        let path = version.join("manifest");
        if linked(&path) || fs::metadata(&path).ok()?.len() > MAX_MANIFEST {
            return None;
        }
        let parts = parse_manifest(&fs::read(&path).ok()?)?;
        let [name, display, blobs @ ..] = parts.as_slice() else {
            return None;
        };
        if !folder.eq_ignore_ascii_case(&container_folder(name)) {
            return None;
        }
        let mut bytes = 0;
        for i in 0..blobs.len() {
            let blob = version.join(i.to_string());
            if linked(&blob) {
                return None;
            }
            let meta = fs::metadata(&blob).ok().filter(fs::Metadata::is_file)?;
            bytes += meta.len();
        }
        Some(Slot {
            relative: relative.clone(),
            name: name.clone(),
            display: if display.trim().is_empty() {
                name.clone()
            } else {
                display.clone()
            },
            modified: unix(fs::metadata(&path).and_then(|m| m.modified())),
            bytes,
            blobs: blobs.to_vec(),
            version,
        })
    })
}

fn looks_like_container(name: &str) -> bool {
    name.rsplit_once('~')
        .is_some_and(|(_, hash)| hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Every slot below a `saves` folder, newest first. Links are never followed.
pub fn slots(saves: &Path) -> Vec<Slot> {
    fn walk(saves: &Path, dir: &Path, depth: usize, budget: &mut usize, out: &mut Vec<Slot>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if *budget == 0 {
                return;
            }
            *budget -= 1;
            let path = entry.path();
            if linked(&path) || !path.is_dir() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if looks_like_container(&name) {
                let relative = path.strip_prefix(saves).unwrap_or(&path).to_path_buf();
                if let Some(slot) = read_slot(&path, relative) {
                    out.push(slot);
                }
            } else if depth < MAX_DEPTH {
                walk(saves, &path, depth + 1, budget, out);
            }
        }
    }
    let mut out = Vec::new();
    if !linked(saves) && saves.is_dir() {
        let mut budget = MAX_FOLDERS;
        walk(saves, saves, 1, &mut budget, &mut out);
    }
    out.sort_by(|first, second| {
        second
            .modified
            .cmp(&first.modified)
            .then_with(|| first.name.cmp(&second.name))
    });
    out
}

// ------------------------------------------------------------------ saves from another launcher

/// Who keeps a folder of saves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// larp started on its own: `%LOCALAPPDATA%\larp\data`.
    RuntimeOwn,
    /// A `LARP_DATA_DIR` set for the player.
    RuntimeNamed,
    /// Ignition's package (the folder with `Ignition.exe`), picked by the player.
    Ignition,
    /// A larp fork's own folder (`%APPDATA%\GimzzyLarp\data`), named by `name`.
    Fork,
    /// A folder the player picked.
    Folder,
}

impl Kind {
    pub fn code(self) -> &'static str {
        match self {
            Kind::RuntimeOwn => own_saves::OWN_SAVES,
            Kind::RuntimeNamed => own_saves::NAMED_SAVES,
            Kind::Ignition => "ignition",
            Kind::Fork => "fork",
            Kind::Folder => "folder",
        }
    }
}

/// A folder another launcher keeps the game's saves in, and the slots in it.
#[derive(Debug)]
pub struct Source {
    pub kind: Kind,
    /// The folder's own name, for a fork or a picked folder.
    pub name: String,
    /// Its title folder (`…\7952987A`), which holds `saves` and maybe `storage`.
    pub title: PathBuf,
    pub slots: Vec<Slot>,
}

impl Source {
    pub fn has_storage(&self) -> bool {
        let storage = self.title.join("storage");
        !linked(&storage) && storage.is_dir()
    }
}

/// The folders the search starts from, read from the environment (or a test's own).
#[derive(Default, Debug)]
pub struct Places {
    pub local: Option<PathBuf>,
    pub roaming: Option<PathBuf>,
    pub named_data_dir: Option<PathBuf>,
}

impl Places {
    pub fn from_env() -> Self {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        Places {
            local: var("LOCALAPPDATA"),
            roaming: var("APPDATA"),
            named_data_dir: var(own_saves::DATA_VARIABLE),
        }
    }
}

/// Whether `path` is one of `own` or inside it (compared as real paths where they exist).
fn is_own(path: &Path, own: &[PathBuf]) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let path = real(path);
    own.iter().any(|dir| {
        let dir = real(dir);
        path.starts_with(&dir) || dir.starts_with(&path)
    })
}

fn source_at(kind: Kind, name: String, title: PathBuf) -> Option<Source> {
    let slots = slots(&title.join("saves"));
    (!slots.is_empty()).then_some(Source {
        kind,
        name,
        title,
        slots,
    })
}

/// The places other launchers keep saves that hold any and aren't ours (`own`: the workspace,
/// the shared saves folder): larp's own folder, a `LARP_DATA_DIR`, and any folder with "larp" in its name in `%APPDATA%` or `%LOCALAPPDATA%` (a fork's scripts).
pub fn find(places: &Places, own: &[PathBuf]) -> Vec<Source> {
    let mut candidates: Vec<(Kind, String, PathBuf)> = Vec::new();
    if let Some(local) = &places.local {
        candidates.push((Kind::RuntimeOwn, String::new(), own_saves::own_data(local)));
    }
    if let Some(data) = &places.named_data_dir {
        candidates.push((Kind::RuntimeNamed, String::new(), data.clone()));
    }
    let mut roots: Vec<&PathBuf> = places.roaming.iter().chain(&places.local).collect();
    roots.dedup();
    for root in roots {
        let mut forks: Vec<(String, PathBuf)> = fs::read_dir(root)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_str()?.to_owned();
                own_saves::is_a_forks_folder(&name).then(|| (name, entry.path().join("data")))
            })
            .collect();
        forks.sort();
        for (name, data) in forks {
            candidates.push((Kind::Fork, name, data));
        }
    }
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for (kind, name, data) in candidates {
        let title = data.join(TITLE);
        let key = title
            .canonicalize()
            .unwrap_or_else(|_| title.clone())
            .to_string_lossy()
            .to_lowercase();
        if !seen.insert(key) || linked(&data) || is_own(&title, own) {
            continue;
        }
        found.extend(source_at(kind, name, title));
    }
    found
}

/// The saves in a folder the player picked: another launcher's folder (its `data` folder),
/// a data folder, its `7952987A` folder, or its `saves` folder. `None` when it holds none.
pub fn in_folder(folder: &Path) -> Option<Source> {
    let name = folder.file_name()?.to_string_lossy().into_owned();
    let kind = if folder.join("Ignition.exe").is_file() {
        Kind::Ignition
    } else {
        Kind::Folder
    };
    let mut titles = vec![folder.join("data").join(TITLE), folder.join(TITLE)];
    if name.eq_ignore_ascii_case(TITLE) {
        titles.push(folder.to_path_buf());
    }
    if name.eq_ignore_ascii_case("saves") {
        titles.extend(folder.parent().map(Path::to_path_buf));
    }
    titles
        .into_iter()
        .filter(|title| !linked(title))
        .find_map(|title| source_at(kind, name.clone(), title))
}

/// Where each slot of a source goes in a build's `saves` folder, newest first and one per
/// target: the same place (`<user>\<configuration>`) when the build has it, else the one folder
/// the build keeps its slots in (another runner may name its user differently), else the
/// same place, made.
pub fn plan<'a>(slots: &'a [Slot], saves: &Path) -> Vec<(&'a Slot, PathBuf)> {
    let homes: HashSet<PathBuf> = self::slots(saves)
        .iter()
        .filter_map(|slot| slot.relative.parent().map(Path::to_path_buf))
        .collect();
    let home = (homes.len() == 1).then(|| homes.into_iter().next().unwrap());
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for slot in slots {
        let Some(parent) = slot.relative.parent() else {
            continue;
        };
        let parent = if saves.join(parent).is_dir() {
            parent.to_path_buf()
        } else {
            home.clone().unwrap_or_else(|| parent.to_path_buf())
        };
        let target = saves.join(parent).join(slot.relative.file_name().unwrap());
        let key = target.to_string_lossy().to_lowercase();
        if seen.insert(key) {
            out.push((slot, target));
        }
    }
    out
}

fn now_nanos() -> io::Result<u128> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos())
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Copies a slot's current version to `target` as its `v1`, in place of the slot there. The copy
/// is written whole beside it first, and its manifest keeps the time it was saved.
fn copy_slot(slot: &Slot, target: &Path) -> io::Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| invalid(msg_str!("This slot is damaged.")))?;
    fs::create_dir_all(parent)?;
    if linked(parent) {
        return Err(invalid(msg_str!("The save folder is redirected.")));
    }
    let id = format!("{}-{}", std::process::id(), now_nanos()?);
    let staged = parent.join(format!(".vil-new-{id}"));
    let gone = parent.join(format!(".vil-gone-{id}"));
    fs::create_dir(&staged)?;
    let result = (|| {
        let version = staged.join("v1");
        fs::create_dir(&version)?;
        for i in 0..slot.blobs.len() {
            fs::copy(
                slot.version.join(i.to_string()),
                version.join(i.to_string()),
            )?;
        }
        let bytes = fs::read(slot.version.join("manifest"))?;
        write_new(&version.join("manifest"), &bytes)?;
        if let Some(at) = slot.modified {
            let file = fs::OpenOptions::new()
                .write(true)
                .open(version.join("manifest"))?;
            let _ = file.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(at));
        }
        let had = fs::symlink_metadata(target).is_ok();
        if had {
            if linked(target) {
                return Err(invalid(msg_str!("The save folder is redirected.")));
            }
            fs::rename(target, &gone)?;
        }
        if let Err(error) = fs::rename(&staged, target) {
            if had {
                let _ = fs::rename(&gone, target);
            }
            return Err(error);
        }
        let _ = fs::remove_dir_all(&gone);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staged);
    }
    result
}

/// Copies a folder's files into another, replacing files of the same name and keeping the ones
/// only there. Links and what [`NEVER_COPY`] names are left out. Returns how many files.
fn merge_tree(from: &Path, to: &Path) -> io::Result<usize> {
    fs::create_dir_all(to)?;
    if linked(to) {
        return Err(invalid(msg_str!("The save folder is redirected.")));
    }
    let mut copied = 0;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if NEVER_COPY
            .iter()
            .any(|never| name.to_string_lossy().eq_ignore_ascii_case(never))
        {
            continue;
        }
        let path = entry.path();
        if linked(&path) {
            continue;
        }
        let destination = to.join(&name);
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copied += merge_tree(&path, &destination)?;
        } else if kind.is_file() {
            if linked(&destination) && fs::symlink_metadata(&destination).is_ok() {
                return Err(invalid(msg_str!("The save folder is redirected.")));
            }
            fs::copy(&path, &destination)?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// Keeps a copy of a title folder's `storage` in `root` as `<at>-storage[-n]` before an import
/// replaces its files. `None` when there is none. (The save backups list leaves it out: only
/// `saves` is put back by a restore.)
pub fn keep_storage(root: &Path, title: &Path, at: u64) -> io::Result<Option<PathBuf>> {
    let storage = title.join("storage");
    if linked(&storage) || !storage.is_dir() || fs::read_dir(&storage)?.next().is_none() {
        return Ok(None);
    }
    fs::create_dir_all(root)?;
    let mut id = format!("{at}-storage");
    let mut number = 1;
    while root.join(&id).try_exists()? {
        number += 1;
        id = format!("{at}-storage-{number}");
    }
    let destination = root.join(id);
    if let Err(error) = merge_tree(&storage, &destination) {
        let _ = fs::remove_dir_all(&destination);
        return Err(error);
    }
    Ok(Some(destination))
}

/// What an import copied.
#[derive(Debug, PartialEq)]
pub struct Imported {
    pub slots: usize,
    pub storage_files: usize,
}

/// Copies a source's slots (their current versions) and its `storage` into a build's title
/// folder `dest`. The caller backs the build's save up first. The source is only read.
pub fn import(source: &Source, dest: &Path) -> io::Result<Imported> {
    if is_own(&source.title, &[dest.to_path_buf()]) {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("Those are this build's own saves."),
        ));
    }
    let saves = dest.join("saves");
    let mut imported = 0;
    for (slot, target) in plan(&source.slots, &saves) {
        copy_slot(slot, &target)?;
        imported += 1;
    }
    let storage = source.title.join("storage");
    let storage_files = if source.has_storage() {
        merge_tree(&storage, &dest.join("storage"))?
    } else {
        0
    };
    Ok(Imported {
        slots: imported,
        storage_files,
    })
}

// ------------------------------------------------------------------ one slot of a build's save

/// The slot at `relative` below `saves`, refused when the path leaves it.
pub fn slot_at(saves: &Path, relative: &str) -> io::Result<Slot> {
    let relative = PathBuf::from(relative);
    let missing = || {
        io::Error::new(
            ErrorKind::NotFound,
            msg_str!("This slot is no longer in the save, or some of its files are missing."),
        )
    };
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
    {
        return Err(missing());
    }
    let mut path = saves.to_path_buf();
    for part in relative.components() {
        path.push(part);
        if linked(&path) {
            return Err(missing());
        }
    }
    read_slot(&path, relative).ok_or_else(missing)
}

/// Gives a slot another name in the game's save list: a new version with the same data files
/// and a manifest with the new name. The caller backs the save up first.
pub fn rename(saves: &Path, relative: &str, display: &str) -> io::Result<()> {
    let display = display.trim();
    if display.is_empty()
        || display.chars().count() > MAX_DISPLAY
        || display.chars().any(char::is_control)
    {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("Use 1–200 characters for the name."),
        ));
    }
    let slot = slot_at(saves, relative)?;
    if slot.display == display {
        return Ok(());
    }
    let container = slot
        .version
        .parent()
        .ok_or_else(|| invalid(msg_str!("This slot is damaged.")))?;
    let highest = fs::read_dir(container)?
        .flatten()
        .filter_map(|e| version_number(e.file_name().to_str()?, true))
        .max()
        .unwrap_or(0);
    let next = highest
        .checked_add(1)
        .ok_or_else(|| invalid(msg_str!("This slot is damaged.")))?;
    let staged = container.join(format!("v{next}.new"));
    let done = container.join(format!("v{next}"));
    fs::create_dir(&staged)?;
    let result = (|| {
        for i in 0..slot.blobs.len() {
            fs::copy(slot.version.join(i.to_string()), staged.join(i.to_string()))?;
        }
        let parts = [slot.name.as_str(), display]
            .into_iter()
            .chain(slot.blobs.iter().map(String::as_str));
        write_new(&staged.join("manifest"), &manifest(parts))?;
        fs::rename(&staged, &done)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staged);
    }
    result
}

// ------------------------------------------------------------------ the picture a slot keeps

/// A JPEG or PNG kept inside one of the slot's data files (as GTA V's saves had), as its type
/// and bytes. Only the file's structure is read to find where the picture ends and its size:
/// nothing is decoded. Tiny pictures (icons) are passed over.
pub fn picture(slot: &Slot) -> Option<(&'static str, Vec<u8>)> {
    let mut files: Vec<(u64, PathBuf)> = (0..slot.blobs.len())
        .map(|i| slot.version.join(i.to_string()))
        .filter_map(|path| Some((fs::metadata(&path).ok()?.len(), path)))
        .collect();
    files.sort();
    for (_, path) in files {
        let mut bytes = Vec::new();
        let Ok(file) = fs::File::open(&path) else {
            continue;
        };
        if file.take(PICTURE_SCAN).read_to_end(&mut bytes).is_err() {
            continue;
        }
        if let Some(found) = find_picture(&bytes) {
            return Some(found);
        }
    }
    None
}

/// How many places that start like a picture are tried per kind of picture.
const MAX_PICTURE_TRIES: usize = 8;
/// The smallest picture taken, in pixels: smaller ones are icons.
const MIN_PICTURE_WIDTH: u32 = 96;
const MIN_PICTURE_HEIGHT: u32 = 54;

fn find_picture(bytes: &[u8]) -> Option<(&'static str, Vec<u8>)> {
    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF];
    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    for (kind, signature, extent) in [
        (
            "image/jpeg",
            JPEG,
            jpeg_extent as fn(&[u8]) -> Option<(usize, u32, u32)>,
        ),
        ("image/png", PNG, png_extent),
    ] {
        let mut from = 0;
        for _ in 0..MAX_PICTURE_TRIES {
            let Some(at) = position(&bytes[from..], signature).map(|i| i + from) else {
                break;
            };
            if let Some((len, width, height)) = extent(&bytes[at..]) {
                if width >= MIN_PICTURE_WIDTH && height >= MIN_PICTURE_HEIGHT && len <= MAX_PICTURE
                {
                    return Some((kind, bytes[at..at + len].to_vec()));
                }
            }
            from = at + 1;
        }
    }
    None
}

fn position(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn be16(bytes: &[u8], at: usize) -> Option<u32> {
    let end = at + std::mem::size_of::<u16>();
    Some(u16::from_be_bytes(bytes.get(at..end)?.try_into().ok()?) as u32)
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    let end = at + std::mem::size_of::<u32>();
    Some(u32::from_be_bytes(bytes.get(at..end)?.try_into().ok()?))
}

/// A PNG's signature, in bytes: its first chunk follows.
const PNG_SIGNATURE_LEN: usize = 8;
/// A PNG chunk: its data's length (4 bytes), its kind (4), its data, then a CRC (4).
const PNG_KIND_AT: usize = 4;
const PNG_DATA_AT: usize = 8;
const PNG_CHUNK_OVERHEAD: usize = 12;
/// `IHDR`'s data: the width (4 bytes), then the height.
const PNG_HEIGHT_IN_DATA: usize = 4;

/// A PNG's length, width and height: its chunks walked from `IHDR` to `IEND`.
fn png_extent(bytes: &[u8]) -> Option<(usize, u32, u32)> {
    let mut at = PNG_SIGNATURE_LEN;
    if bytes.get(at + PNG_KIND_AT..at + PNG_DATA_AT)? != b"IHDR" {
        return None;
    }
    let (width, height) = (
        be32(bytes, at + PNG_DATA_AT)?,
        be32(bytes, at + PNG_DATA_AT + PNG_HEIGHT_IN_DATA)?,
    );
    loop {
        let len = be32(bytes, at)? as usize;
        let kind = bytes.get(at + PNG_KIND_AT..at + PNG_DATA_AT)?;
        at = at.checked_add(PNG_CHUNK_OVERHEAD + len)?;
        if at > bytes.len() {
            return None;
        }
        if kind == b"IEND" {
            return Some((at, width, height));
        }
    }
}

/// JPEG markers: each is this byte, then the marker's code.
const JPEG_MARKER: u8 = 0xFF;
/// A marker's length: [`JPEG_MARKER`] and its code. A segment's length (2 bytes, which it
/// counts) follows.
const JPEG_MARKER_LEN: usize = 2;
/// End of image.
const JPEG_END: u8 = 0xD9;
/// A temporary marker (TEM), with no segment.
const JPEG_TEMPORARY: u8 = 0x01;
/// The restart markers (RST0 to RST7), with no segment.
const JPEG_RESTARTS: std::ops::RangeInclusive<u8> = 0xD0..=0xD7;
/// The start-of-frame markers (SOF0 to SOF15)...
const JPEG_FRAMES: std::ops::RangeInclusive<u8> = 0xC0..=0xCF;
/// ...save these three in their range: Huffman tables (DHT), the reserved JPG and arithmetic
/// coding (DAC).
const JPEG_HUFFMAN_TABLES: u8 = 0xC4;
const JPEG_RESERVED: u8 = 0xC8;
const JPEG_ARITHMETIC: u8 = 0xCC;
/// Start of scan: the picture's data follows its segment.
const JPEG_SCAN: u8 = 0xDA;
/// A byte after [`JPEG_MARKER`] in scan data that makes it data, not a marker.
const JPEG_STUFFED: u8 = 0x00;
/// A frame segment, from its marker: the height (2 bytes) after the length and precision,
/// then the width.
const JPEG_HEIGHT_AT: usize = 5;
const JPEG_WIDTH_AT: usize = 7;

/// A JPEG's length, width and height: its markers walked, and its scan data to the end marker.
fn jpeg_extent(bytes: &[u8]) -> Option<(usize, u32, u32)> {
    let mut at = JPEG_MARKER_LEN;
    let mut size = None;
    loop {
        if *bytes.get(at)? != JPEG_MARKER {
            return None;
        }
        while *bytes.get(at + 1)? == JPEG_MARKER {
            at += 1;
        }
        let marker = *bytes.get(at + 1)?;
        match marker {
            JPEG_END => {
                let (width, height) = size?;
                return Some((at + JPEG_MARKER_LEN, width, height));
            }
            marker if marker == JPEG_TEMPORARY || JPEG_RESTARTS.contains(&marker) => {
                at += JPEG_MARKER_LEN
            }
            _ => {
                let len = be16(bytes, at + JPEG_MARKER_LEN)? as usize;
                if len < std::mem::size_of::<u16>() {
                    return None;
                }
                if JPEG_FRAMES.contains(&marker)
                    && ![JPEG_HUFFMAN_TABLES, JPEG_RESERVED, JPEG_ARITHMETIC].contains(&marker)
                {
                    size = Some((
                        be16(bytes, at + JPEG_WIDTH_AT)?,
                        be16(bytes, at + JPEG_HEIGHT_AT)?,
                    ));
                }
                at = at.checked_add(JPEG_MARKER_LEN + len)?;
                if marker == JPEG_SCAN {
                    // Scan data: up to the next marker that isn't a stuffed byte or a restart.
                    loop {
                        let next = *bytes.get(at + 1)?;
                        if *bytes.get(at)? == JPEG_MARKER
                            && next != JPEG_STUFFED
                            && !JPEG_RESTARTS.contains(&next)
                        {
                            break;
                        }
                        at += 1;
                    }
                }
            }
        }
    }
}

/// A picture as a `data:` address the window can show.
pub fn data_url(kind: &str, bytes: &[u8]) -> String {
    /// Base64's 64 digits, in order.
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    /// Base64 writes each group of three bytes as four digits of six bits.
    const GROUP_BYTES: usize = 3;
    const GROUP_DIGITS: usize = 4;
    const DIGIT_BITS: u32 = 6;
    const DIGIT_MASK: u32 = (1 << DIGIT_BITS) - 1;
    /// Bits in a byte.
    const BYTE_BITS: u32 = 8;
    const PREFIX: &str = "data:";
    const BASE64: &str = ";base64,";
    let mut out = String::with_capacity(
        bytes.len().div_ceil(GROUP_BYTES) * GROUP_DIGITS + PREFIX.len() + kind.len() + BASE64.len(),
    );
    out.push_str(PREFIX);
    out.push_str(kind);
    out.push_str(BASE64);
    for chunk in bytes.chunks(GROUP_BYTES) {
        // The group's bytes as one number, the first byte highest; a short group with zeros.
        let group = (0..GROUP_BYTES).fold(0u32, |group, i| {
            group << BYTE_BITS | *chunk.get(i).unwrap_or(&0) as u32
        });
        for i in 0..GROUP_DIGITS {
            let shift = DIGIT_BITS * (GROUP_DIGITS - 1 - i) as u32;
            out.push(if i <= chunk.len() {
                DIGITS[(group >> shift & DIGIT_MASK) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up folder for one test, removed after it. No real game data.
    struct Temp(PathBuf);

    impl Temp {
        fn new(tag: &str) -> Temp {
            let dir = std::env::temp_dir().join(format!(
                "vil-save-transfer-{tag}-{}-{}",
                std::process::id(),
                now_nanos().unwrap()
            ));
            fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Writes slot `name` as version `v` under `<title>\saves\<user>\<config>`.
    fn put_slot(
        title: &Path,
        user: &str,
        name: &str,
        display: &str,
        v: u32,
        data: &[impl AsRef<[u8]>],
    ) -> PathBuf {
        let container = title
            .join("saves")
            .join(user)
            .join("config")
            .join(container_folder(name));
        let version = container.join(format!("v{v}"));
        fs::create_dir_all(&version).unwrap();
        let names: Vec<String> = (0..data.len()).map(|i| format!("blob{i}")).collect();
        for (i, bytes) in data.iter().enumerate() {
            fs::write(version.join(i.to_string()), bytes.as_ref()).unwrap();
        }
        let parts = [name, display]
            .into_iter()
            .chain(names.iter().map(String::as_str));
        fs::write(version.join("manifest"), manifest(parts)).unwrap();
        container
    }

    #[test]
    fn manifests_read_back_and_reject_damage() {
        let bytes = manifest(["Slot01", "Vice City", "data"]);
        assert_eq!(
            parse_manifest(&bytes).unwrap(),
            ["Slot01", "Vice City", "data"]
        );
        assert!(parse_manifest(&bytes[..bytes.len() - 1]).is_none());
        assert!(parse_manifest(&[9, 0, 0, 0, b'a']).is_none());
        assert_eq!(parse_manifest(&[]).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn slots_take_the_highest_whole_version() {
        let temp = Temp::new("slots");
        let title = temp.0.join(TITLE);
        let container = put_slot(&title, "u1", "Slot01", "Old name", 1, &[b"one"]);
        put_slot(&title, "u1", "Slot01", "New name", 2, &[b"two!"]);
        // v3 is missing a data file, v4.new is half-written: neither is the slot.
        fs::create_dir_all(container.join("v3")).unwrap();
        fs::write(
            container.join("v3/manifest"),
            manifest(["Slot01", "Broken", "a"]),
        )
        .unwrap();
        fs::create_dir_all(container.join("v4.new")).unwrap();
        // A folder whose name isn't its slot's is not read.
        let wrong = title.join("saves/u1/config/Other~0000000000000000/v1");
        fs::create_dir_all(&wrong).unwrap();
        fs::write(wrong.join("manifest"), manifest(["Slot02", "x"])).unwrap();
        let found = slots(&title.join("saves"));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].display, "New name");
        assert_eq!(found[0].bytes, 4);
        assert_eq!(
            found[0].relative,
            Path::new("u1")
                .join("config")
                .join(container_folder("Slot01"))
        );
    }

    #[test]
    fn finds_larp_and_forks_but_not_our_own() {
        let temp = Temp::new("find");
        let local = temp.0.join("Local");
        let roaming = temp.0.join("Roaming");
        put_slot(
            &local.join("larp/data").join(TITLE),
            "u",
            "A",
            "A",
            1,
            &[b"a"],
        );
        put_slot(
            &roaming.join("GimzzyLarp/data").join(TITLE),
            "u",
            "C",
            "C",
            1,
            &[b"c"],
        );
        // A larp folder with no saves isn't listed.
        fs::create_dir_all(roaming.join("larp-empty/data").join(TITLE).join("saves")).unwrap();
        // Our own workspace, even when LARP_DATA_DIR points into it.
        let workspace = temp.0.join("romevi");
        put_slot(
            &workspace.join("data/build").join(TITLE),
            "u",
            "D",
            "D",
            1,
            &[b"d"],
        );
        let places = Places {
            local: Some(local.clone()),
            roaming: Some(roaming),
            named_data_dir: Some(workspace.join("data/build")),
        };
        let found = find(&places, &[workspace]);
        let kinds: Vec<_> = found.iter().map(|s| (s.kind, s.name.as_str())).collect();
        assert_eq!(kinds, [(Kind::RuntimeOwn, ""), (Kind::Fork, "GimzzyLarp")]);
        assert!(found.iter().all(|s| s.slots.len() == 1));
    }

    #[test]
    fn a_picked_folder_is_read_at_any_level() {
        let temp = Temp::new("picked");
        let ignition = temp.0.join("Ignition");
        put_slot(
            &ignition.join("data").join(TITLE),
            "u",
            "A",
            "A",
            1,
            &[b"a"],
        );
        fs::write(ignition.join("Ignition.exe"), b"").unwrap();
        let source = in_folder(&ignition).unwrap();
        assert_eq!(source.kind, Kind::Ignition);
        assert_eq!(source.title, ignition.join("data").join(TITLE));
        let title = ignition.join("data").join(TITLE);
        assert_eq!(in_folder(&title).unwrap().kind, Kind::Folder);
        assert_eq!(in_folder(&title.join("saves")).unwrap().title, title);
        assert!(in_folder(&temp.0).is_none());
    }

    #[test]
    fn import_copies_saves_and_storage_only_and_leaves_the_source() {
        let temp = Temp::new("import");
        let from = temp.0.join("larp/data").join(TITLE);
        put_slot(
            &from,
            "larp-user",
            "Slot01",
            "Vice City",
            3,
            &[b"save data".as_slice(), b"more"],
        );
        put_slot(&from, "larp-user", "Slot02", "Keys", 1, &[b"x"]);
        fs::create_dir_all(from.join("storage/profile")).unwrap();
        fs::write(from.join("storage/profile/stats"), b"theirs").unwrap();
        fs::write(from.join("storage/settings.ini"), b"no").unwrap();
        fs::create_dir_all(from.join("temp")).unwrap();
        fs::write(from.join("temp/junk"), b"no").unwrap();
        fs::write(from.join("settings.ini"), b"no").unwrap();
        let before = fs::read_dir(&from).unwrap().count();

        // The build already keeps its slots under another user: they go there.
        let dest = temp.0.join("ws/data/build").join(TITLE);
        put_slot(&dest, "0009000000000001", "Slot02", "Mine", 5, &[b"mine"]);
        fs::create_dir_all(dest.join("storage")).unwrap();
        fs::write(dest.join("storage/only-mine"), b"kept").unwrap();

        let source = in_folder(&temp.0.join("larp")).unwrap();
        assert!(source.has_storage());
        let home = Path::new("0009000000000001").join("config");
        let planned: Vec<_> = plan(&source.slots, &dest.join("saves"))
            .into_iter()
            .map(|(_, target)| target)
            .collect();
        assert!(planned
            .iter()
            .all(|p| p.starts_with(dest.join("saves").join(&home))));

        let done = import(&source, &dest).unwrap();
        assert_eq!(
            done,
            Imported {
                slots: 2,
                storage_files: 1
            }
        );
        let now = slots(&dest.join("saves"));
        assert_eq!(now.len(), 2);
        let two = now.iter().find(|s| s.name == "Slot02").unwrap();
        assert_eq!(two.display, "Keys");
        assert!(two.version.ends_with("v1"));
        let one = now.iter().find(|s| s.name == "Slot01").unwrap();
        assert_eq!(fs::read(one.version.join("0")).unwrap(), b"save data");
        assert_eq!(
            fs::read(dest.join("storage/profile/stats")).unwrap(),
            b"theirs"
        );
        assert_eq!(fs::read(dest.join("storage/only-mine")).unwrap(), b"kept");
        assert!(!dest.join("storage/settings.ini").exists());
        assert!(!dest.join("settings.ini").exists());
        assert!(!dest.join("temp").exists());
        // Nothing left behind, nothing changed in the source.
        let leftovers = fs::read_dir(dest.join("saves").join(&home))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".vil-"))
            .count();
        assert_eq!(leftovers, 0);
        assert_eq!(fs::read_dir(&from).unwrap().count(), before);
        assert_eq!(slots(&from.join("saves")).len(), 2);
        // Our own folder can't be the source.
        let own = Source {
            kind: Kind::Folder,
            name: String::new(),
            title: dest.clone(),
            slots: slots(&dest.join("saves")),
        };
        assert!(import(&own, &dest).is_err());
    }

    #[test]
    fn a_fresh_build_gets_the_source_layout() {
        let temp = Temp::new("fresh");
        let from = temp.0.join("from").join(TITLE);
        put_slot(&from, "u7", "Slot01", "A", 1, &[b"a"]);
        let source = in_folder(&from).unwrap();
        let dest = temp.0.join("to").join(TITLE);
        import(&source, &dest).unwrap();
        assert!(dest
            .join("saves/u7/config")
            .join(container_folder("Slot01"))
            .join("v1/manifest")
            .is_file());
    }

    #[test]
    fn storage_is_kept_before_an_import() {
        let temp = Temp::new("keep");
        let title = temp.0.join(TITLE);
        assert_eq!(keep_storage(&temp.0.join("b"), &title, 5).unwrap(), None);
        fs::create_dir_all(title.join("storage")).unwrap();
        fs::write(title.join("storage/x"), b"1").unwrap();
        let first = keep_storage(&temp.0.join("b"), &title, 5).unwrap().unwrap();
        let second = keep_storage(&temp.0.join("b"), &title, 5).unwrap().unwrap();
        assert!(first.ends_with("5-storage") && second.ends_with("5-storage-2"));
        assert_eq!(fs::read(first.join("x")).unwrap(), b"1");
        // The save backups list never shows it.
        assert!(crate::saves::backups(&temp.0.join("b")).is_empty());
    }

    #[test]
    fn rename_writes_a_new_version_the_way_larp_does() {
        let temp = Temp::new("rename");
        let title = temp.0.join(TITLE);
        let container = put_slot(&title, "u", "Slot01", "Vice City", 2, &[b"data0", b"data1"]);
        fs::create_dir_all(container.join("v7.new")).unwrap();
        let saves = title.join("saves");
        let relative = slots(&saves)[0].relative.to_string_lossy().into_owned();
        rename(&saves, &relative, "  Leonida Keys ").unwrap();
        // Past the half-written v7.new, which is left as it was.
        let v8 = container.join("v8");
        assert_eq!(
            parse_manifest(&fs::read(v8.join("manifest")).unwrap()).unwrap(),
            ["Slot01", "Leonida Keys", "blob0", "blob1"]
        );
        assert_eq!(fs::read(v8.join("1")).unwrap(), b"data1");
        assert!(container.join("v2/manifest").is_file());
        assert!(!container.join("v8.new").exists());
        let now = slot_at(&saves, &relative).unwrap();
        assert_eq!(now.display, "Leonida Keys");
        assert_eq!(now.name, "Slot01");
        // The same name again changes nothing; bad names and paths are refused.
        rename(&saves, &relative, "Leonida Keys").unwrap();
        assert!(!container.join("v9").exists());
        assert!(rename(&saves, &relative, "   ").is_err());
        assert!(rename(&saves, &relative, &"x".repeat(201)).is_err());
        assert!(rename(&saves, &relative, "a\nb").is_err());
        assert!(rename(&saves, "../x", "a").is_err());
        assert!(rename(&saves, "u/config/Nope~0000000000000000", "a").is_err());
    }

    #[test]
    fn rename_refuses_a_slot_missing_files() {
        let temp = Temp::new("rename-missing");
        let title = temp.0.join(TITLE);
        let container = put_slot(&title, "u", "Slot01", "A", 1, &[b"a", b"b"]);
        fs::remove_file(container.join("v1/1")).unwrap();
        let relative = Path::new("u/config").join(container_folder("Slot01"));
        assert!(rename(&title.join("saves"), &relative.to_string_lossy(), "B").is_err());
        assert!(!container.join("v2").exists());
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut chunk = |kind: &[u8], data: &[u8]| {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            out.extend_from_slice(&[0; 4]);
        };
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        chunk(b"IHDR", &ihdr);
        chunk(b"IDAT", &[1, 2, 3]);
        chunk(b"IEND", &[]);
        out
    }

    fn jpeg(width: u16, height: u16) -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0];
        out.extend_from_slice(&[0xFF, 0xC0, 0, 11, 8]);
        out.extend_from_slice(&height.to_be_bytes());
        out.extend_from_slice(&width.to_be_bytes());
        out.extend_from_slice(&[1, 1, 0x11, 0]);
        // A scan with a stuffed byte and a restart marker, then the end.
        out.extend_from_slice(&[
            0xFF, 0xDA, 0, 2, 1, 0xFF, 0x00, 2, 0xFF, 0xD3, 3, 0xFF, 0xD9,
        ]);
        out
    }

    #[test]
    fn pictures_are_found_by_their_structure() {
        let mut blob = b"header".to_vec();
        blob.extend(png(16, 16)); // an icon: passed over
        let big = png(320, 180);
        blob.extend(&big);
        blob.extend(b"trailer");
        assert_eq!(find_picture(&blob), Some(("image/png", big)));
        let photo = jpeg(640, 360);
        let mut blob = vec![0; 10];
        blob.extend(&photo);
        blob.extend([0xAB; 5]);
        assert_eq!(find_picture(&blob), Some(("image/jpeg", photo)));
        assert_eq!(find_picture(b"no picture here"), None);
        // A cut-off picture isn't one.
        let cut = jpeg(640, 360);
        assert_eq!(find_picture(&cut[..cut.len() - 2]), None);
    }

    #[test]
    fn a_slot_picture_comes_from_its_data_files() {
        let temp = Temp::new("picture");
        let title = temp.0.join(TITLE);
        let mut data = vec![7u8; 30];
        data.extend(png(200, 120));
        put_slot(&title, "u", "Slot01", "A", 1, &[b"small".as_slice(), &data]);
        let slot = &slots(&title.join("saves"))[0];
        let (kind, bytes) = picture(slot).unwrap();
        assert_eq!(kind, "image/png");
        assert!(data_url(kind, &bytes).starts_with("data:image/png;base64,iVBORw0KGgo"));
        assert_eq!(data_url("x", b"f"), "data:x;base64,Zg==");
    }
}
