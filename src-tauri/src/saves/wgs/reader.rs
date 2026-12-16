// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The little-endian fields of an Xbox connected-storage folder's files (see `wgs.rs`).
// Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), launcher/src/core/SaveWgs.cpp

use super::GUID_BYTES;

/// A UTF-16 code unit's length, in bytes.
const UNIT_BYTES: usize = std::mem::size_of::<u16>();

/// Reads little-endian fields; `None` once a field runs past the end or breaks the format.
pub(super) struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub(super) fn new(data: &'a [u8]) -> Self {
        Reader { data, at: 0 }
    }

    pub(super) fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let bytes = self.data.get(self.at..end)?;
        self.at = end;
        Some(bytes)
    }

    /// The next `N` bytes, as many as the field read needs.
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    pub(super) fn u8(&mut self) -> Option<u8> {
        Some(u8::from_le_bytes(self.array()?))
    }

    pub(super) fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.array()?))
    }

    pub(super) fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.array()?))
    }

    pub(super) fn guid(&mut self) -> Option<[u8; GUID_BYTES]> {
        self.array()
    }

    /// A `u32` count of UTF-16 code units, then the units.
    pub(super) fn text(&mut self, max: u32) -> Option<String> {
        let units = self.u32()?;
        if units > max {
            return None;
        }
        let text = utf16(self.take(units as usize * UNIT_BYTES)?)?;
        (!text.contains('\0')).then_some(text)
    }

    /// A zero-padded UTF-16 field of fixed size.
    pub(super) fn fixed_text(&mut self, bytes: usize) -> Option<String> {
        let raw = self.take(bytes)?;
        let units: Vec<u16> = raw
            .chunks_exact(UNIT_BYTES)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let length = units
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(units.len());
        if units[length..].iter().any(|&unit| unit != 0) {
            return None;
        }
        String::from_utf16(&units[..length]).ok()
    }

    pub(super) fn done(&self) -> bool {
        self.at == self.data.len()
    }
}

fn utf16(bytes: &[u8]) -> Option<String> {
    let units: Vec<u16> = bytes
        .chunks_exact(UNIT_BYTES)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    String::from_utf16(&units).ok()
}
