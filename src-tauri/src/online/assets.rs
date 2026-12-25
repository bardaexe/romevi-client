// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A server's streamed assets, downloaded before the game starts. The launcher joins as it does
//! for the game (sign-in and lease), opens `ASSETFILES <version> <lease>` on that connection (the
//! game client build's protocol, else the one the server said it speaks), asks
//! `ASSETS` (the asset index's size and hash) and fetches what this game's cache lacks with
//! `ASSET <hash> <offset>`, a piece at a time, resumed where it stopped.
//!
//! The cache is the game's own (`<home>/assets/blobs/<first two hex>/<hash>`): every file under
//! its BLAKE3 hash, shared by every server. Nothing a server says is joined to a path: files are
//! kept under their checked hash only. Each is hashed when whole; one that does not match is
//! deleted, and three in a row stop the download. The game checks every file again before it
//! gives it to the game, so what this writes is never trusted on its own.
//!
//! What the player allows (Settings › Storage): ask (the default: the player is told the size and
//! confirms, [`super::asset_consent`]), always, or never. "Never", or an answer to join without
//! them, starts the game with `ROMEVI_ASSETS=never`: it then takes none.

use serde::Deserialize;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The most bytes of one piece (the server's own limit, romevi-session's `ASSET_CHUNK`).
const PIECE: usize = 256 * 1024;
/// The largest index the launcher reads.
const MAX_INDEX: u64 = 4 * 1024 * 1024;
/// The largest file the launcher fetches.
const MAX_FILE: u64 = 2 * 1024 * 1024 * 1024;
/// How many files in a row may fail their hash before the download stops.
const WRONG_IN_A_ROW: u32 = 3;
/// Hex digits of a hash, and how many name the folder a file is kept in.
const HASH_DIGITS: usize = 64;
const SHARD_DIGITS: usize = 2;
/// Bytes in a MiB.
pub(crate) const MIB: u64 = 1024 * 1024;
/// The variable the game reads the player's choice from, and its word for "none".
pub(crate) const CONSENT_ENV: &str = "ROMEVI_ASSETS";
pub(crate) const NEVER: &str = "never";

/// What the player allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    /// The player is asked before a server's files are downloaded, unless they answered for that
    /// server already.
    Ask,
    Always,
    Never,
}

/// The two ends of an asset stream: a line answered by a line, or by `DATA` and bytes.
pub(crate) trait Source {
    fn line(&mut self, line: &str) -> Result<String, String>;
    fn data(&mut self, line: &str, most: usize) -> Result<Vec<u8>, String>;
}

impl Source for super::quic::Line {
    fn line(&mut self, line: &str) -> Result<String, String> {
        self.exchange(line)
    }
    fn data(&mut self, line: &str, most: usize) -> Result<Vec<u8>, String> {
        self.exchange_data(line, most)
    }
}

/// One file of the index, as far as the launcher reads it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Listed {
    pub size: u64,
    pub hash: String,
}

#[derive(Deserialize)]
struct Resource {
    files: Vec<Listed>,
}

#[derive(Deserialize)]
struct Index {
    resources: Vec<Resource>,
}

/// A BLAKE3 hash as the server writes it: 64 lowercase hex digits.
fn valid_hash(hash: &str) -> bool {
    hash.len() == HASH_DIGITS
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Opens the asset stream at session protocol `protocol` (digits): false when the server streams
/// no assets to launchers (an older one); an error when it speaks another protocol.
pub(crate) fn open(source: &mut dyn Source, protocol: &str, lease: &str) -> Result<bool, String> {
    let answer = source.line(&format!("ASSETFILES {protocol} {lease}"))?;
    if answer == "ERROR version" {
        return Err(msg!(
            "the server speaks another session protocol than {protocol}"
        ));
    }
    Ok(answer == "ASSETFILES")
}

/// The files the server streams now, each once; none when it streams none.
pub(crate) fn index(source: &mut dyn Source) -> Result<Vec<Listed>, String> {
    let answer = source.line("ASSETS")?;
    let fields: Vec<&str> = answer.split_whitespace().collect();
    let (size, hash) = match fields.as_slice() {
        ["ASSETS", "0", "-"] => return Ok(Vec::new()),
        ["ASSETS", size, hash] => (size.parse::<u64>().map_err(|_| bad())?, *hash),
        _ => return Err(bad()),
    };
    if size > MAX_INDEX || !valid_hash(hash) {
        return Err(bad());
    }
    let mut bytes = Vec::new();
    while (bytes.len() as u64) < size {
        let piece = source.data(&format!("ASSET {hash} {}", bytes.len()), PIECE)?;
        if piece.is_empty() || bytes.len() as u64 + piece.len() as u64 > size {
            return Err(bad());
        }
        bytes.extend(piece);
    }
    if blake3::hash(&bytes).to_hex().as_str() != hash {
        return Err(bad());
    }
    let index: Index = serde_json::from_slice(&bytes).map_err(|_| bad())?;
    let mut seen = BTreeSet::new();
    let mut files = Vec::new();
    for file in index
        .resources
        .into_iter()
        .flat_map(|resource| resource.files)
    {
        if !valid_hash(&file.hash) || file.size > MAX_FILE {
            return Err(bad());
        }
        if seen.insert(file.hash.clone()) {
            files.push(file);
        }
    }
    Ok(files)
}

fn bad() -> String {
    msg_str!("The server's list of streamed assets is not valid.").to_string()
}

/// The game's asset cache under its home folder.
pub(crate) struct Cache {
    blobs: PathBuf,
}

impl Cache {
    pub(crate) fn new(home: &Path) -> Self {
        Self {
            blobs: home.join("assets").join("blobs"),
        }
    }

    fn path(&self, hash: &str) -> PathBuf {
        self.blobs.join(&hash[..SHARD_DIGITS]).join(hash)
    }

    /// Whether the file is kept, by its size (the game hashes it before using it).
    pub(crate) fn has(&self, file: &Listed) -> bool {
        std::fs::metadata(self.path(&file.hash))
            .is_ok_and(|meta| meta.is_file() && meta.len() == file.size)
    }

    /// The bytes of `files` the cache lacks.
    pub(crate) fn missing(&self, files: &[Listed]) -> u64 {
        files
            .iter()
            .filter(|file| !self.has(file))
            .map(|file| file.size)
            .sum()
    }

    /// Fetch one file from `source`, resumed from its part; `progress` hears each piece's size.
    /// `Ok(false)` when it did not match its hash (the part is deleted).
    pub(crate) fn fetch(
        &self,
        source: &mut dyn Source,
        file: &Listed,
        progress: &mut dyn FnMut(u64),
    ) -> Result<bool, String> {
        let path = self.path(&file.hash);
        let part = path.with_extension("part");
        if let Some(folder) = part.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        if std::fs::symlink_metadata(&part).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(msg_str!("A link is in the way in the assets cache.").to_string());
        }
        let mut offset = std::fs::metadata(&part).map_or(0, |meta| meta.len());
        if offset > file.size {
            std::fs::remove_file(&part).map_err(|e| e.to_string())?;
            offset = 0;
        }
        progress(offset);
        let mut out = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&part)
            .map_err(|e| e.to_string())?;
        while offset < file.size {
            let piece = source.data(&format!("ASSET {} {offset}", file.hash), PIECE)?;
            if piece.is_empty() || offset + piece.len() as u64 > file.size {
                return Err(bad());
            }
            out.write_all(&piece).map_err(|e| e.to_string())?;
            offset += piece.len() as u64;
            progress(piece.len() as u64);
        }
        drop(out);
        let mut hasher = blake3::Hasher::new();
        let written = std::fs::File::open(&part).map_err(|e| e.to_string())?;
        hasher.update_reader(written).map_err(|e| e.to_string())?;
        if hasher.finalize().to_hex().as_str() != file.hash {
            let _ = std::fs::remove_file(&part);
            return Ok(false);
        }
        std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
        Ok(true)
    }

    /// Delete the files least recently changed, never one of `keep`, until the cache weighs at
    /// most `limit` bytes. What it freed.
    pub(crate) fn evict(&self, limit: u64, keep: &BTreeSet<String>) -> u64 {
        let mut kept: Vec<(std::time::SystemTime, PathBuf, u64)> = Vec::new();
        for shard in std::fs::read_dir(&self.blobs)
            .into_iter()
            .flatten()
            .flatten()
        {
            for entry in std::fs::read_dir(shard.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                let name = entry.file_name().to_string_lossy().into_owned();
                let Ok(meta) = entry.metadata() else { continue };
                if valid_hash(&name) && meta.is_file() && !keep.contains(&name) {
                    let changed = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
                    kept.push((changed, entry.path(), meta.len()));
                }
            }
        }
        let mut total: u64 = kept.iter().map(|(_, _, size)| size).sum();
        kept.sort();
        let mut freed = 0;
        for (_, path, size) in kept {
            if total <= limit {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                total -= size;
                freed += size;
            }
        }
        freed
    }
}

/// Fetch what `files` needs into `cache`; `progress` hears every byte. Stops after
/// [`WRONG_IN_A_ROW`] files that did not match their hash.
pub(crate) fn download(
    source: &mut dyn Source,
    cache: &Cache,
    files: &[Listed],
    progress: &mut dyn FnMut(u64),
) -> Result<(), String> {
    let mut wrong = 0;
    let mut queue: Vec<&Listed> = files.iter().filter(|file| !cache.has(file)).collect();
    queue.reverse();
    while let Some(file) = queue.pop() {
        if cache.fetch(source, file, progress)? {
            wrong = 0;
            continue;
        }
        wrong += 1;
        if wrong >= WRONG_IN_A_ROW {
            return Err(msg_str!("The server sent files that did not match their hashes; its assets were not downloaded.").to_string());
        }
        queue.insert(0, file);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A server in memory: its index and files by hash (which may hold other bytes than listed),
    /// answering in pieces of at most `piece` bytes; `fail_after` pieces, then the stream ends.
    struct Fake {
        index: Vec<u8>,
        files: BTreeMap<String, Vec<u8>>,
        piece: usize,
        fail_after: Option<usize>,
        asked: Vec<String>,
    }

    impl Fake {
        fn new(files: &[&[u8]], served: BTreeMap<String, Vec<u8>>) -> Self {
            let listed: Vec<serde_json::Value> = files
                .iter()
                .map(|bytes| {
                    serde_json::json!({ "path": "stream/a.ztd", "kind": "texture",
                    "size": bytes.len(), "hash": blake3::hash(bytes).to_hex().to_string() })
                })
                .collect();
            let index = serde_json::to_vec(&serde_json::json!({
                "resources": [{ "name": "garage", "files": listed }]
            }))
            .unwrap();
            Self {
                index,
                files: served,
                piece: 4,
                fail_after: None,
                asked: Vec::new(),
            }
        }
    }

    impl Source for Fake {
        fn line(&mut self, line: &str) -> Result<String, String> {
            Ok(match line {
                "ASSETS" => format!(
                    "ASSETS {} {}",
                    self.index.len(),
                    blake3::hash(&self.index).to_hex()
                ),
                _ if line.starts_with("ASSETFILES 25 ") => "ASSETFILES".into(),
                _ if line.starts_with("ASSETFILES ") => "ERROR version".into(),
                _ => "ERROR bad-frame".into(),
            })
        }

        fn data(&mut self, line: &str, most: usize) -> Result<Vec<u8>, String> {
            self.asked.push(line.to_owned());
            if self
                .fail_after
                .is_some_and(|after| self.asked.len() > after)
            {
                return Err("lost".into());
            }
            let fields: Vec<&str> = line.split_whitespace().collect();
            let offset: usize = fields[2].parse().unwrap();
            let bytes = if fields[1] == blake3::hash(&self.index).to_hex().as_str() {
                &self.index
            } else {
                &self.files[fields[1]]
            };
            let end = bytes.len().min(offset + self.piece.min(most));
            Ok(bytes[offset..end].to_vec())
        }
    }

    fn home(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "romevi-launcher-assets-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        path
    }

    fn hash(bytes: &[u8]) -> String {
        blake3::hash(bytes).to_hex().to_string()
    }

    #[test]
    fn the_index_and_files_arrive_and_resume_and_a_second_run_needs_nothing() {
        let root = home("whole");
        let (one, two) = (b"first file".to_vec(), b"the second file".to_vec());
        let served = BTreeMap::from([(hash(&one), one.clone()), (hash(&two), two.clone())]);
        let mut server = Fake::new(&[&one, &two, &one], served);
        assert!(open(&mut server, "25", "lease").unwrap());
        // Another protocol than the server's is refused, as romevi-server refuses it.
        assert!(open(&mut server, "20", "lease").is_err());
        let files = index(&mut server).unwrap();
        assert_eq!(files.len(), 2, "each file once");
        let cache = Cache::new(&root);
        assert_eq!(cache.missing(&files), (one.len() + two.len()) as u64);
        // The stream ends after a few pieces; the next run goes on from there.
        server.fail_after = Some(server.asked.len() + 2);
        assert!(download(&mut server, &cache, &files, &mut |_| {}).is_err());
        server.fail_after = None;
        let before = server.asked.len();
        let mut heard = 0;
        download(&mut server, &cache, &files, &mut |bytes| heard += bytes).unwrap();
        assert!(
            server.asked[before].ends_with(" 8"),
            "{}",
            server.asked[before]
        );
        assert_eq!(cache.missing(&files), 0);
        assert_eq!(std::fs::read(cache.path(&hash(&two))).unwrap(), two);
        assert!(heard >= (one.len() + two.len()) as u64);
        // Over the limit: the files not kept go first.
        let keep = BTreeSet::from([hash(&one)]);
        assert_eq!(cache.evict(0, &keep), two.len() as u64);
        assert!(cache.has(&files[0]));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn files_that_do_not_match_stop_the_download_and_nothing_is_kept() {
        let root = home("wrong");
        let real = b"the real one".to_vec();
        let served = BTreeMap::from([(hash(&real), b"a forged one".to_vec())]);
        let mut server = Fake::new(&[&real], served);
        let files = index(&mut server).unwrap();
        let cache = Cache::new(&root);
        assert!(download(&mut server, &cache, &files, &mut |_| {}).is_err());
        assert!(!cache.has(&files[0]));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_bad_index_is_refused() {
        let mut server = Fake::new(&[], BTreeMap::new());
        server.index =
            b"{\"resources\":[{\"files\":[{\"size\":1,\"hash\":\"../../x\"}]}]}".to_vec();
        assert!(index(&mut server).is_err());
        assert!(!valid_hash(&"A".repeat(HASH_DIGITS)));
    }
}
