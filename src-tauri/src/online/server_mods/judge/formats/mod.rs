// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game's file formats as far as a package's judge looks into them: which kinds there are, which
//! of them ROME VI gives to the game, and their header checks. The same as romevi-server's
//! `crates/romevi-session/src/assets`, which has more use for them: a change there comes here too.
#![allow(dead_code)]

pub mod dds;
pub mod header;
pub mod kind;
pub mod limits;
pub mod name;
