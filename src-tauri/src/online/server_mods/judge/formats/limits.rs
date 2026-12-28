// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The limits of an asset file that its checks need.

/// The longest asset file name (its leaf, with the extension), in bytes.
pub const MAX_ASSET_NAME: usize = 80;
/// The largest text data file (`.meta`, `.xml`) the game is given.
pub const MAX_TEXT_DATA: u64 = 4 * 1024 * 1024;
