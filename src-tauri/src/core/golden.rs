// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests' golden files (`tests/golden/`): what must stay as it is, word for word.
//! `ROMEVI_GOLDEN_BLESS=1` writes them from today's code, for a change that is meant.

use std::path::{Path, PathBuf};

pub(crate) fn golden_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join(name)
}

pub(crate) fn golden(name: &str) -> String {
    std::fs::read_to_string(golden_path(name))
        .unwrap_or_else(|error| panic!("{name}: {error}"))
        .replace("\r\n", "\n")
}

pub(crate) fn blessing() -> bool {
    std::env::var_os("ROMEVI_GOLDEN_BLESS").is_some()
}

/// Compares `text` with the golden file `name`, or writes it there when blessing.
pub(crate) fn same_as_golden(name: &str, text: &str) {
    if blessing() {
        std::fs::write(golden_path(name), text).unwrap();
        return;
    }
    assert!(
        golden(name) == text,
        "{name} changed: rerun with ROMEVI_GOLDEN_BLESS=1 only if the change is meant\n{text}"
    );
}
