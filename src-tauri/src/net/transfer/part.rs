// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What there is of a download: the part, and the SHA-256 of each whole block of it.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use ring::digest::{Context, SHA256};

use super::{hex, not_written, with_ending};

/// The size of a block, in bytes: what a damaged or half-written part loses at most, beside what
/// is damaged.
pub(super) const BLOCK: usize = 1024 * 1024;
/// How many characters of the checksum are in the part's name.
const NAMED: usize = 16;

pub(super) struct Part {
    path: PathBuf,
    file: File,
    /// The blocks' checksums, a line each.
    blocks: File,
    got: u64,
    whole: Context,
    block: Context,
    in_block: usize,
}

impl Part {
    /// The part of `to` there is, checked, or an empty one. Parts of other versions go.
    pub(super) fn open(to: &Path, sha256: Option<&str>) -> Result<Self, String> {
        let name: String = match sha256 {
            Some(sha256) => sha256.chars().take(NAMED).collect(),
            None => "new".into(),
        };
        let path = with_ending(to, &format!("{}.part", name.to_ascii_lowercase()));
        remove_others(to, &path);
        let mut part = Self {
            file: open(&path)?,
            blocks: open(&blocks_of(&path))?,
            path,
            got: 0,
            whole: Context::new(&SHA256),
            block: Context::new(&SHA256),
            in_block: 0,
        };
        if sha256.is_some() {
            part.take_up().map_err(not_written)?;
        } else {
            part.clear()?;
        }
        Ok(part)
    }

    /// Goes on after the last block that is as it was written.
    fn take_up(&mut self) -> std::io::Result<()> {
        let mut listed = String::new();
        // A list that is no text is no list.
        let _ = self.blocks.read_to_string(&mut listed);
        let mut good = String::new();
        let mut block = vec![0; BLOCK];
        for line in listed.lines() {
            if self.file.read_exact(&mut block).is_err() {
                break;
            }
            let mut digest = Context::new(&SHA256);
            digest.update(&block);
            if hex(digest) != line {
                break;
            }
            self.whole.update(&block);
            self.got += BLOCK as u64;
            good.push_str(line);
            good.push('\n');
        }
        self.file.set_len(self.got)?;
        self.file.seek(SeekFrom::Start(self.got))?;
        self.blocks.set_len(good.len() as u64)?;
        self.blocks.seek(SeekFrom::Start(good.len() as u64))?;
        Ok(())
    }

    pub(super) fn len(&self) -> u64 {
        self.got
    }

    pub(super) fn write(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.file.write_all(bytes).map_err(not_written)?;
        self.whole.update(bytes);
        self.got += bytes.len() as u64;
        let mut left = bytes;
        while !left.is_empty() {
            let (now, later) = left.split_at(left.len().min(BLOCK - self.in_block));
            self.block.update(now);
            self.in_block += now.len();
            left = later;
            if self.in_block == BLOCK {
                let block = std::mem::replace(&mut self.block, Context::new(&SHA256));
                self.in_block = 0;
                writeln!(self.blocks, "{}", hex(block)).map_err(not_written)?;
            }
        }
        Ok(())
    }

    /// Begins anew.
    pub(super) fn clear(&mut self) -> Result<(), String> {
        for file in [&mut self.file, &mut self.blocks] {
            file.set_len(0).map_err(not_written)?;
            file.seek(SeekFrom::Start(0)).map_err(not_written)?;
        }
        self.got = 0;
        self.in_block = 0;
        self.whole = Context::new(&SHA256);
        self.block = Context::new(&SHA256);
        Ok(())
    }

    pub(super) fn sha256(&self) -> String {
        hex(self.whole.clone())
    }

    /// The whole file gets its name.
    pub(super) fn finish(self, to: &Path) -> Result<(), String> {
        self.file.sync_all().map_err(not_written)?;
        let path = self.path.clone();
        drop(self);
        std::fs::rename(&path, to).map_err(not_written)?;
        let _ = std::fs::remove_file(blocks_of(&path));
        Ok(())
    }

    pub(super) fn remove(self) {
        let path = self.path.clone();
        drop(self);
        let _ = std::fs::remove_file(blocks_of(&path));
        let _ = std::fs::remove_file(path);
    }
}

fn blocks_of(part: &Path) -> PathBuf {
    with_ending(part, "blocks")
}

fn open(path: &Path) -> Result<File, String> {
    File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(not_written)
}

/// Removes the parts of other versions of `to`.
fn remove_others(to: &Path, ours: &Path) {
    let (Some(folder), Some(name)) = (to.parent(), to.file_name()) else {
        return;
    };
    let begins = format!("{}.", name.to_string_lossy());
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let found = entry.file_name().to_string_lossy().into_owned();
        let a_part = found.ends_with(".part") || found.ends_with(".part.blocks");
        let path = entry.path();
        if a_part && found.starts_with(&begins) && path != ours && path != blocks_of(ours) {
            let _ = std::fs::remove_file(path);
        }
    }
}
