// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads a copy of an Xbox connected-storage folder (`containers.index`, one GUID folder per
//! container, `container.<N>` in each, and the blob files named by GUID) that the player already
//! has on this PC, and writes its slots as VIctory saves.
//!
//! The read is local and read-only. Only the folder the player chose is opened: nothing is
//! fetched from the cloud, decrypted, repaired or invented. A slot whose files are not all on the
//! PC (a cloud-only container) is listed as skipped, never guessed. The format is described in
//! XSEmu's `docs/launcher-wgs-format.md`; only `containers.index` format 14 is read.
// Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), launcher/src/core/SaveWgs.cpp

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

mod reader;
use reader::Reader;

const INDEX: &str = "containers.index";
/// The `containers.index` format read.
const INDEX_VERSION: u32 = 14;
/// The `container.<n>` format read.
const CONTAINER_VERSION: u32 = 4;
/// The most containers an index may list, blobs a container may list, and blobs in all.
const MAX_CONTAINERS: u32 = 4096;
const MAX_BLOBS: u32 = 1024;
const MAX_TOTAL_BLOBS: usize = 65536;
/// The largest index read, in bytes.
const MAX_INDEX_BYTES: u64 = 16 * 1024 * 1024;
/// A GUID's length, in bytes.
const GUID_BYTES: usize = 16;
/// A container file's header: its version and its blob count, each a `u32`.
const CONTAINER_HEADER_BYTES: u64 = 2 * std::mem::size_of::<u32>() as u64;
/// One blob in a container file: its name, then its cloud and its local GUID.
const BLOB_ENTRY_BYTES: u64 = (BLOB_NAME_BYTES + 2 * GUID_BYTES) as u64;
/// The largest container file read, in bytes.
const MAX_TABLE_BYTES: u64 = CONTAINER_HEADER_BYTES + MAX_BLOBS as u64 * BLOB_ENTRY_BYTES;
/// The largest save taken, in bytes.
const MAX_SAVE_BYTES: u64 = 256 * 1024 * 1024;
/// The longest texts read, in UTF-16 units: the index's header texts, a container's name,
/// its second name and its cloud tag.
const MAX_HEADER_TEXT: u32 = 1024;
const MAX_CONTAINER_NAME: u32 = 255;
const MAX_ENTRY_NAME: u32 = 127;
const MAX_CLOUD_TAG: u32 = 256;
/// A blob's name field in a container file, in bytes (zero-padded UTF-16).
const BLOB_NAME_BYTES: usize = 128;
/// The longest container or blob name taken, in bytes.
const MAX_NAME_BYTES: usize = 256;
/// A container's state in the index when it was deleted.
const DELETED_STATE: u32 = 3;
/// A FILETIME's steps (100 ns) in a second.
const FILETIME_TICKS_PER_SEC: u64 = 10_000_000;
/// How far below the chosen folder `containers.index` is looked for, and how many folders.
const MAX_DEPTH: usize = 5;
const MAX_FOLDERS: usize = 2000;
/// A FILETIME counts 100 ns steps from 1601-01-01; Unix time starts 11644473600 s later.
const FILETIME_UNIX: u64 = 11_644_473_600;

/// Where VIctory keeps this title's containers inside `7952987A/saves`.
const DEFAULT_ACCOUNT: &str = "0009000000000001";
const SCID: &str = "00000000-0000-0000-0000-00007952987a";
const STAGE: &str = "~vil-import-";

/// One container that can be imported.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    /// The container's name in the index: the key a game reads it by.
    pub name: String,
    /// Its second name when it has one, else `name`.
    pub display: String,
    /// Its last change, in Unix seconds; `None` when the index stores zero.
    pub modified: Option<u64>,
    pub bytes: u64,
    /// Blob names and their files, in name order.
    blobs: Vec<(String, PathBuf, u64)>,
}

/// Why a container was left out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Skip {
    /// Its folder or a blob is not on this PC (it may be only in the cloud).
    Missing,
    /// Its files are there but damaged, linked or beyond the limits.
    Damaged,
    /// Its name is one VIctory cannot store.
    Unsupported,
}

impl Skip {
    pub fn code(self) -> &'static str {
        match self {
            Skip::Missing => "missing",
            Skip::Damaged => "damaged",
            Skip::Unsupported => "unsupported",
        }
    }
}

#[derive(Debug)]
pub struct Scan {
    /// The folder that holds `containers.index`.
    pub folder: PathBuf,
    pub slots: Vec<Slot>,
    pub skipped: Vec<(String, Skip)>,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message)
}

fn damaged() -> io::Error {
    invalid(msg_str!("This Xbox save folder is damaged."))
}

/// A link, junction or reparse point is never followed.
fn linked(path: &Path) -> io::Result<bool> {
    let metadata = fs::symlink_metadata(path)?;
    Ok(metadata.file_type().is_symlink() || crate::platform::is_reparse_point(&metadata))
}

fn exists_or_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Reads the folder the player chose, or the one folder below it that holds `containers.index`.
pub fn scan(chosen: &Path) -> io::Result<Scan> {
    if linked(chosen)? || !chosen.is_dir() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("Choose a folder, not a link or a file."),
        ));
    }
    let folder = find_index(chosen)?;
    let bytes = read_file(&folder.join(INDEX), MAX_INDEX_BYTES)?;
    let entries = parse_index(&bytes)?;
    let mut slots = Vec::new();
    let mut skipped = Vec::new();
    let mut names = BTreeSet::new();
    let mut folders = BTreeSet::new();
    let mut total_bytes = 0u64;
    let mut total_blobs = 0usize;
    for entry in entries {
        // A deleted container: every source agrees, so it is left out quietly.
        if entry.state == DELETED_STATE {
            continue;
        }
        if entry.name.is_empty() {
            skipped.push((String::new(), Skip::Damaged));
            continue;
        }
        let key = entry.name.to_lowercase();
        if names.contains(&key) || folders.contains(&entry.folder) {
            skipped.push((entry.name, Skip::Damaged));
            continue;
        }
        if !valid_container_name(&entry.name) {
            skipped.push((entry.name, Skip::Unsupported));
            continue;
        }
        match read_slot(&folder, &entry, MAX_SAVE_BYTES - total_bytes) {
            Ok(slot) if total_blobs + slot.blobs.len() <= MAX_TOTAL_BLOBS => {
                names.insert(key);
                folders.insert(entry.folder);
                total_bytes += slot.bytes;
                total_blobs += slot.blobs.len();
                slots.push(slot);
            }
            Ok(_) => skipped.push((entry.name, Skip::Damaged)),
            Err(skip) => skipped.push((entry.name, skip)),
        }
    }
    Ok(Scan {
        folder,
        slots,
        skipped,
    })
}

/// The chosen folder when it holds `containers.index`, else the only folder below it that does
/// (the player may pick the package, `wgs` or the profile folder).
fn find_index(chosen: &Path) -> io::Result<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![(chosen.to_path_buf(), 0usize)];
    let mut visited = 0;
    while let Some((dir, depth)) = pending.pop() {
        visited += 1;
        if visited > MAX_FOLDERS {
            break;
        }
        if exists_or_link(&dir.join(INDEX)) {
            found.push(dir);
            continue;
        }
        if depth >= MAX_DEPTH {
            continue;
        }
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) && !linked(&path).unwrap_or(true) {
                pending.push((path, depth + 1));
            }
        }
    }
    match found.len() {
        1 => Ok(found.pop().unwrap()),
        0 => Err(io::Error::new(
            ErrorKind::NotFound,
            msg_str!("No Xbox save was found in this folder. Choose the folder that holds containers.index."),
        )),
        _ => Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("This folder holds saves of more than one Xbox profile. Choose one of their folders."),
        )),
    }
}

fn read_file(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    if linked(path)? || !path.is_file() {
        return Err(damaged());
    }
    let file = fs::File::open(path)?;
    if file.metadata()?.len() > max {
        return Err(damaged());
    }
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(damaged());
    }
    Ok(bytes)
}

struct IndexEntry {
    name: String,
    display: String,
    number: u8,
    state: u32,
    folder: [u8; GUID_BYTES],
    modified: Option<u64>,
}

/// The index header's fields the launcher passes over: the save time (a FILETIME) and the sync
/// state together, and the quota.
const SAVE_TIME_AND_STATE_BYTES: usize = 12;
const QUOTA_BYTES: usize = 8;
/// The 8 bytes after a container's time in the index, which the launcher does not use.
const ENTRY_UNUSED_BYTES: usize = 8;

fn parse_index(bytes: &[u8]) -> io::Result<Vec<IndexEntry>> {
    let mut reader = Reader::new(bytes);
    let version = reader.u32().ok_or_else(damaged)?;
    if version != INDEX_VERSION {
        return Err(invalid(msg_str!(
            "This Xbox save folder uses a format ROME VI can't read."
        )));
    }
    (|| {
        let count = reader.u32()?;
        if count > MAX_CONTAINERS {
            return None;
        }
        // Process id, package name, save time, sync state, root id, quota constant.
        reader.text(MAX_HEADER_TEXT)?;
        reader.text(MAX_HEADER_TEXT)?;
        reader.take(SAVE_TIME_AND_STATE_BYTES)?;
        reader.text(MAX_HEADER_TEXT)?;
        reader.take(QUOTA_BYTES)?;
        let mut entries = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let name = reader.text(MAX_CONTAINER_NAME)?;
            let second = reader.text(MAX_ENTRY_NAME)?;
            reader.text(MAX_CLOUD_TAG)?;
            let number = reader.u8()?;
            let state = reader.u32()?;
            let folder = reader.guid()?;
            let stamp = reader.u64()?;
            reader.take(ENTRY_UNUSED_BYTES)?;
            if reader.u64()? > MAX_SAVE_BYTES {
                return None;
            }
            let modified = (stamp / FILETIME_TICKS_PER_SEC)
                .checked_sub(FILETIME_UNIX)
                .filter(|_| stamp != 0);
            entries.push(IndexEntry {
                display: if second.is_empty() {
                    name.clone()
                } else {
                    second
                },
                name,
                number,
                state,
                folder,
                modified,
            });
        }
        reader.done().then_some(entries)
    })()
    .ok_or_else(damaged)
}

/// A GUID's two file names: 32 upper-case digits, and the braced form. Windows byte order.
fn guid_names(guid: &[u8; GUID_BYTES]) -> [String; 2] {
    // Windows' GUID fields: a `u32`, two `u16`s, then 8 bytes written as 2 and 6.
    const DATA2_AT: usize = 4;
    const DATA3_AT: usize = 6;
    const DATA4_AT: usize = 8;
    const DATA4_REST_AT: usize = 10;
    let hex = |bytes: &[u8]| -> String { bytes.iter().map(|x| format!("{x:02X}")).collect() };
    let data1 = u32::from_le_bytes(guid[..DATA2_AT].try_into().unwrap());
    let data2 = u16::from_le_bytes(guid[DATA2_AT..DATA3_AT].try_into().unwrap());
    let data3 = u16::from_le_bytes(guid[DATA3_AT..DATA4_AT].try_into().unwrap());
    let data4 = hex(&guid[DATA4_AT..DATA4_REST_AT]);
    let data4_rest = hex(&guid[DATA4_REST_AT..]);
    [
        format!("{data1:08X}{data2:04X}{data3:04X}{data4}{data4_rest}"),
        format!("{{{data1:08X}-{data2:04X}-{data3:04X}-{data4}-{data4_rest}}}"),
    ]
}

/// The file or folder a GUID names in `dir`: missing, or damaged when both forms exist or it is
/// a link or the wrong kind.
fn resolve(dir: &Path, guid: &[u8; GUID_BYTES], want_dir: bool) -> Result<PathBuf, Skip> {
    let found: Vec<PathBuf> = guid_names(guid)
        .iter()
        .map(|name| dir.join(name))
        .filter(|path| exists_or_link(path))
        .collect();
    match found.as_slice() {
        [] => Err(Skip::Missing),
        [path] => {
            let ok = !linked(path).unwrap_or(true)
                && if want_dir {
                    path.is_dir()
                } else {
                    path.is_file()
                };
            if ok {
                Ok(path.clone())
            } else {
                Err(Skip::Damaged)
            }
        }
        _ => Err(Skip::Damaged),
    }
}

fn parse_container(bytes: &[u8]) -> Option<Vec<(String, [u8; GUID_BYTES])>> {
    let mut reader = Reader::new(bytes);
    if reader.u32()? != CONTAINER_VERSION {
        return None;
    }
    let count = reader.u32()?;
    if count > MAX_BLOBS
        || bytes.len() as u64 != CONTAINER_HEADER_BYTES + count as u64 * BLOB_ENTRY_BYTES
    {
        return None;
    }
    let mut blobs = Vec::with_capacity(count as usize);
    let mut names = BTreeSet::new();
    let mut files = BTreeSet::new();
    for _ in 0..count {
        let name = reader.fixed_text(BLOB_NAME_BYTES)?;
        let _cloud = reader.guid()?;
        let local = reader.guid()?;
        // Only the local copy is read; a zero local id means the blob is not on this PC.
        if name.is_empty()
            || local == [0; GUID_BYTES]
            || !names.insert(name.to_lowercase())
            || !files.insert(local)
        {
            return None;
        }
        blobs.push((name, local));
    }
    reader.done().then_some(blobs)
}

fn read_slot(root: &Path, entry: &IndexEntry, budget: u64) -> Result<Slot, Skip> {
    let folder = resolve(root, &entry.folder, true)?;
    let table = folder.join(format!("container.{}", entry.number));
    if !exists_or_link(&table) {
        return Err(Skip::Missing);
    }
    let bytes = read_file(&table, MAX_TABLE_BYTES).map_err(|_| Skip::Damaged)?;
    let listed = parse_container(&bytes).ok_or(Skip::Damaged)?;
    let mut blobs = Vec::with_capacity(listed.len());
    let mut total = 0u64;
    for (name, guid) in listed {
        let path = resolve(&folder, &guid, false)?;
        let size = fs::metadata(&path).map_err(|_| Skip::Damaged)?.len();
        if size > budget - total || name.len() > MAX_NAME_BYTES {
            return Err(Skip::Damaged);
        }
        total += size;
        blobs.push((name, path, size));
    }
    blobs.sort_by(|first, second| first.0.cmp(&second.0));
    Ok(Slot {
        name: entry.name.clone(),
        display: entry.display.clone(),
        modified: entry.modified,
        bytes: total,
        blobs,
    })
}

/// A container name VIctory stores: `[A-Za-z0-9_/]*/` then `[A-Za-z0-9_.-]+`, no `..`, and the
/// last part not ending in a dot (XSEmu's rule for VIctory-lineage runners).
fn valid_container_name(name: &str) -> bool {
    if name.is_empty() || name.len() > MAX_NAME_BYTES {
        return false;
    }
    let (dirs, leaf) = name.rsplit_once('/').unwrap_or(("", name));
    dirs.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'/')
        && !leaf.is_empty()
        && leaf
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        && !leaf.ends_with('.')
        && !leaf.contains("..")
}

/// The folder VIctory keeps a container in: the name with every byte but letters, digits, `-`
/// and `_` written as `%XX`, cut to 100, then `~` and the name's 64-bit FNV-1a hash.
pub fn container_folder(name: &str) -> String {
    /// Where the encoded name is cut, in bytes.
    const MAX_ENCODED_NAME: usize = 100;
    /// 64-bit FNV-1a's starting value and prime.
    const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut encoded = String::new();
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded.truncate(MAX_ENCODED_NAME);
    let mut hash: u64 = FNV_OFFSET_BASIS;
    for byte in name.bytes() {
        hash = (hash ^ byte as u64).wrapping_mul(FNV_PRIME);
    }
    format!("{encoded}~{hash:016x}")
}

/// The folder in a save (`7952987A/saves`) that holds this title's containers: the account
/// folder already there when there is exactly one, else VIctory's default.
pub fn title_folder(save: &Path) -> PathBuf {
    let accounts: Vec<PathBuf> = fs::read_dir(save)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            entry.file_type().is_ok_and(|kind| kind.is_dir())
                && entry.file_name().to_str().is_some_and(|name| {
                    name.len() == 16 && name.bytes().all(|b| b.is_ascii_hexdigit())
                })
        })
        .map(|entry| entry.path())
        .collect();
    let account = match accounts.as_slice() {
        [one] => one.clone(),
        _ => save.join(DEFAULT_ACCOUNT),
    };
    account.join(SCID)
}

/// Whether the save already has a container of this name (importing it replaces it).
pub fn has_slot(save: &Path, name: &str) -> bool {
    title_folder(save).join(container_folder(name)).is_dir()
}

/// Writes one slot into the save as a new VIctory generation (`v<N+1>`, or `v1` for a new
/// container): a manifest (name, display, blob names, each a `u32` length and UTF-8) and the
/// blobs as `0`, `1`, … The caller backs the save up first.
pub fn write_slot(save: &Path, slot: &Slot) -> io::Result<()> {
    // Read everything first, checking each file is still the size it was listed with.
    let mut payload = Vec::with_capacity(slot.blobs.len());
    for (name, path, size) in &slot.blobs {
        let bytes = read_file(path, *size)?;
        if bytes.len() as u64 != *size {
            return Err(invalid(msg_str!(
                "The Xbox save folder changed while it was being read."
            )));
        }
        payload.push((name, bytes));
    }
    let mut manifest = Vec::new();
    let mut field = |text: &str| {
        manifest.extend_from_slice(&(text.len() as u32).to_le_bytes());
        manifest.extend_from_slice(text.as_bytes());
    };
    field(&slot.name);
    field(&slot.display);
    for (name, _) in &payload {
        field(name);
    }

    let parent = title_folder(save);
    fs::create_dir_all(&parent)?;
    let container = parent.join(container_folder(&slot.name));
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let existing = container.is_dir();
    if existing && linked(&container)? {
        return Err(damaged());
    }
    let stage = if existing { &container } else { &parent }
        .join(format!("{STAGE}{}-{id}", std::process::id()));
    fs::create_dir(&stage)?;
    let result = (|| {
        let generation = stage.join("generation");
        fs::create_dir(&generation)?;
        let write = |name: &str, bytes: &[u8]| -> io::Result<()> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(generation.join(name))?;
            file.write_all(bytes)?;
            file.sync_all()
        };
        for (index, (_, bytes)) in payload.iter().enumerate() {
            write(&index.to_string(), bytes)?;
        }
        write("manifest", &manifest)?;
        if existing {
            let next = newest_generation(&container)? + 1;
            fs::rename(&generation, container.join(format!("v{next}")))
        } else {
            let staged = stage.join("container");
            fs::create_dir(&staged)?;
            fs::rename(&generation, staged.join("v1"))?;
            fs::rename(&staged, &container)
        }
    })();
    let _ = fs::remove_dir_all(&stage);
    result
}

fn newest_generation(container: &Path) -> io::Result<u64> {
    let mut newest = 0;
    for entry in fs::read_dir(container)? {
        let name = entry?.file_name();
        if let Some(number) = name
            .to_str()
            .and_then(|name| name.strip_prefix('v'))
            .and_then(|digits| digits.parse::<u64>().ok())
        {
            newest = newest.max(number);
        }
    }
    if newest == u64::MAX {
        return Err(damaged());
    }
    Ok(newest)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds small, made-up connected-storage folders. No real game data.
    pub(crate) struct Fixture {
        pub root: PathBuf,
    }

    fn text(out: &mut Vec<u8>, value: &str) {
        let units: Vec<u16> = value.encode_utf16().collect();
        out.extend_from_slice(&(units.len() as u32).to_le_bytes());
        for unit in units {
            out.extend_from_slice(&unit.to_le_bytes());
        }
    }

    pub(crate) fn guid(number: u8) -> [u8; 16] {
        let mut bytes = [0u8; 16];
        bytes[0] = number;
        bytes[15] = 0xA0 | number;
        bytes
    }

    /// A container: (name, second name, state, folder guid, blobs as (name, guid, bytes)).
    pub(crate) type Container<'a> = (&'a str, &'a str, u32, u8, Vec<(&'a str, u8, &'a [u8])>);

    impl Fixture {
        pub(crate) fn new(tag: &str) -> Fixture {
            let root = std::env::temp_dir().join(format!(
                "romevi-wgs-{tag}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(&root).unwrap();
            Fixture { root }
        }

        pub(crate) fn index(&self, version: u32, containers: &[Container]) -> Vec<u8> {
            let mut out = Vec::new();
            out.extend_from_slice(&version.to_le_bytes());
            out.extend_from_slice(&(containers.len() as u32).to_le_bytes());
            text(&mut out, "Example.exe");
            text(&mut out, "Example.Package_abc!App");
            out.extend_from_slice(&0u64.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            text(&mut out, "{00000000-0000-0000-0000-000000000000}");
            out.extend_from_slice(&0x1000_0000u64.to_le_bytes());
            for (i, (name, second, state, folder, blobs)) in containers.iter().enumerate() {
                text(&mut out, name);
                text(&mut out, second);
                text(&mut out, "0x8D0000000000000");
                out.push(1);
                out.extend_from_slice(&state.to_le_bytes());
                out.extend_from_slice(&guid(*folder));
                // 2026-12-01 12:00:00 UTC plus i minutes, as a FILETIME.
                let unix = 1_764_590_400u64 + i as u64 * 60;
                out.extend_from_slice(&((unix + FILETIME_UNIX) * 10_000_000).to_le_bytes());
                out.extend_from_slice(&0u64.to_le_bytes());
                let size: usize = blobs.iter().map(|b| b.2.len()).sum();
                out.extend_from_slice(&(size as u64).to_le_bytes());
            }
            out
        }

        pub(crate) fn write(&self, containers: &[Container]) -> &Self {
            fs::write(self.root.join(INDEX), self.index(14, containers)).unwrap();
            for (_, _, _, folder, blobs) in containers {
                let dir = self.root.join(&guid_names(&guid(*folder))[0]);
                fs::create_dir_all(&dir).unwrap();
                let mut table = Vec::new();
                table.extend_from_slice(&4u32.to_le_bytes());
                table.extend_from_slice(&(blobs.len() as u32).to_le_bytes());
                for (name, id, bytes) in blobs {
                    let mut fixed = [0u8; 128];
                    for (i, unit) in name.encode_utf16().enumerate() {
                        fixed[i * 2..i * 2 + 2].copy_from_slice(&unit.to_le_bytes());
                    }
                    table.extend_from_slice(&fixed);
                    table.extend_from_slice(&[0u8; 16]);
                    table.extend_from_slice(&guid(*id));
                    fs::write(dir.join(&guid_names(&guid(*id))[0]), bytes).unwrap();
                }
                fs::write(dir.join("container.1"), table).unwrap();
            }
            self
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn guid_names_use_windows_byte_order() {
        let mut bytes = [0u8; 16];
        bytes.copy_from_slice(&[
            0x33, 0x22, 0x11, 0x00, 0x55, 0x44, 0x77, 0x66, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD,
            0xEE, 0xFF,
        ]);
        assert_eq!(
            guid_names(&bytes),
            [
                "00112233445566778899AABBCCDDEEFF".to_string(),
                "{00112233-4455-6677-8899-AABBCCDDEEFF}".to_string()
            ]
        );
    }

    #[test]
    fn container_folder_matches_victory_naming() {
        // FNV-1a 64 of "a" is af63dc4c8601ec8c.
        assert_eq!(container_folder("a"), "a~af63dc4c8601ec8c");
        assert!(container_folder("dir/Slot.1").starts_with("dir%2FSlot%2E1~"));
        assert_eq!(
            container_folder(&"x".repeat(300))
                .split('~')
                .next()
                .unwrap()
                .len(),
            100
        );
    }

    #[test]
    fn container_names_follow_victory_rules() {
        assert!(valid_container_name("Slot_01"));
        assert!(valid_container_name("profile/Slot-1.dat"));
        assert!(!valid_container_name("Slot 1"));
        assert!(!valid_container_name("a..b"));
        assert!(!valid_container_name("slot."));
        assert!(!valid_container_name(""));
    }

    #[test]
    fn lists_complete_slots_and_skips_the_rest() {
        let fixture = Fixture::new("scan");
        fixture.write(&[
            (
                "Slot1",
                "Chapter one",
                1,
                1,
                vec![("data", 11, b"hello"), ("header", 12, b"hi")],
            ),
            ("Slot2", "", 2, 2, vec![("data", 21, b"world!")]),
            ("Gone", "", 3, 3, vec![("data", 31, b"x")]),
            ("Cloud", "", 1, 4, vec![("data", 41, b"x")]),
            ("Bad name", "", 1, 5, vec![("data", 51, b"x")]),
        ]);
        // "Cloud": its blob is not on this PC.
        let cloud = fixture.root.join(&guid_names(&guid(4))[0]);
        fs::remove_file(cloud.join(&guid_names(&guid(41))[0])).unwrap();

        let scan = scan(&fixture.root).unwrap();
        assert_eq!(scan.folder, fixture.root);
        let names: Vec<_> = scan.slots.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Slot1", "Slot2"]);
        assert_eq!(scan.slots[0].display, "Chapter one");
        assert_eq!(scan.slots[1].display, "Slot2");
        assert_eq!(scan.slots[0].bytes, 7);
        assert_eq!(scan.slots[0].modified, Some(1_764_590_400));
        assert_eq!(
            scan.skipped,
            vec![
                ("Cloud".to_string(), Skip::Missing),
                ("Bad name".to_string(), Skip::Unsupported)
            ]
        );
    }

    #[test]
    fn finds_the_index_below_the_chosen_folder() {
        let fixture = Fixture::new("nested");
        let profile = fixture
            .root
            .join("SystemAppData/wgs/0009ABCD_00000000000000000000000000000000");
        fs::create_dir_all(&profile).unwrap();
        let inner = Fixture {
            root: profile.clone(),
        };
        inner.write(&[("Slot1", "", 1, 1, vec![("data", 11, b"abc")])]);
        std::mem::forget(inner);
        assert_eq!(scan(&fixture.root).unwrap().folder, profile);

        // A second profile makes it ambiguous.
        let other = fixture.root.join("SystemAppData/wgs/other");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join(INDEX), b"").unwrap();
        assert!(scan(&fixture.root).is_err());
        assert!(scan(&fixture.root.join("SystemAppData/wgs/missing")).is_err());
    }

    #[test]
    fn rejects_other_versions_and_damage() {
        let fixture = Fixture::new("damage");
        let containers: [Container; 1] = [("Slot1", "", 1, 1, vec![("data", 11, b"abc")])];
        fixture.write(&containers);
        fs::write(fixture.root.join(INDEX), fixture.index(13, &containers)).unwrap();
        assert!(scan(&fixture.root).is_err());
        let mut long = fixture.index(14, &containers);
        long.push(0);
        fs::write(fixture.root.join(INDEX), &long).unwrap();
        assert!(scan(&fixture.root).is_err());
        let short = fixture.index(14, &containers);
        fs::write(fixture.root.join(INDEX), &short[..short.len() - 3]).unwrap();
        assert!(scan(&fixture.root).is_err());

        // A container table with the wrong size is a damaged slot, not a failed scan.
        fs::write(fixture.root.join(INDEX), fixture.index(14, &containers)).unwrap();
        let table = fixture
            .root
            .join(&guid_names(&guid(1))[0])
            .join("container.1");
        let mut bytes = fs::read(&table).unwrap();
        bytes.push(0);
        fs::write(&table, bytes).unwrap();
        let scan = scan(&fixture.root).unwrap();
        assert!(scan.slots.is_empty());
        assert_eq!(scan.skipped, vec![("Slot1".to_string(), Skip::Damaged)]);
    }

    #[test]
    fn braced_guid_names_are_read_and_both_forms_are_refused() {
        let fixture = Fixture::new("braced");
        fixture.write(&[("Slot1", "", 1, 1, vec![("data", 11, b"abc")])]);
        let [compact, braced] = guid_names(&guid(1));
        fs::rename(fixture.root.join(&compact), fixture.root.join(&braced)).unwrap();
        assert_eq!(scan(&fixture.root).unwrap().slots.len(), 1);
        fs::create_dir(fixture.root.join(&compact)).unwrap();
        assert_eq!(
            scan(&fixture.root).unwrap().skipped,
            vec![("Slot1".to_string(), Skip::Damaged)]
        );
    }

    #[test]
    fn writes_new_and_next_generations() {
        let fixture = Fixture::new("write");
        let source = fixture.root.join("wgs");
        fs::create_dir(&source).unwrap();
        let wgs = Fixture {
            root: source.clone(),
        };
        wgs.write(&[(
            "Slot1",
            "Chapter one",
            1,
            1,
            vec![("header", 12, b"hi"), ("data", 11, b"hello")],
        )]);
        std::mem::forget(wgs);
        let save = fixture.root.join("save");
        let slot = scan(&source).unwrap().slots.remove(0);
        assert!(!has_slot(&save, "Slot1"));
        write_slot(&save, &slot).unwrap();
        assert!(has_slot(&save, "Slot1"));

        let container = save
            .join(DEFAULT_ACCOUNT)
            .join(SCID)
            .join(container_folder("Slot1"));
        let v1 = container.join("v1");
        assert_eq!(fs::read(v1.join("0")).unwrap(), b"hello");
        assert_eq!(fs::read(v1.join("1")).unwrap(), b"hi");
        let mut expected = Vec::new();
        for field in ["Slot1", "Chapter one", "data", "header"] {
            expected.extend_from_slice(&(field.len() as u32).to_le_bytes());
            expected.extend_from_slice(field.as_bytes());
        }
        assert_eq!(fs::read(v1.join("manifest")).unwrap(), expected);

        write_slot(&save, &slot).unwrap();
        assert!(container.join("v2/manifest").is_file());
        assert!(v1.join("manifest").is_file());
        // No staging folders are left behind.
        assert_eq!(fs::read_dir(&container).unwrap().count(), 2);
        assert_eq!(
            fs::read_dir(container.parent().unwrap()).unwrap().count(),
            1
        );

        // A blob that changed size since the scan is refused.
        let blob = source
            .join(&guid_names(&guid(1))[0])
            .join(&guid_names(&guid(11))[0]);
        fs::write(blob, b"longer now").unwrap();
        assert!(write_slot(&save, &slot).is_err());
    }

    #[test]
    fn an_existing_account_folder_is_kept() {
        let fixture = Fixture::new("account");
        fs::create_dir_all(fixture.root.join("0123456789ABCDEF")).unwrap();
        assert_eq!(
            title_folder(&fixture.root),
            fixture.root.join("0123456789ABCDEF").join(SCID)
        );
    }
}
