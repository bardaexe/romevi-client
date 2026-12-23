// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's contracts with the window and the settings file, held still while the code
//! is reorganized (refactor stage S0). The samples are in `tests/golden/`:
//!
//! - `actions.jsonl`: one action per kind the window can send, with its area; each must be read.
//! - `snapshot-keys.json`: the key paths of the snapshot the window reads, from the default
//!   settings and from `settings-full.json`.
//! - `settings-default.json`: the default settings as written to `settings.json`.
//! - `settings-full.json`: settings with every group filled; read and written again, byte for
//!   byte.
//!
//! `ROMEVI_GOLDEN_BLESS=1 cargo test api_golden_tests` writes the files from today's code,
//! for a deliberate change (the diff is then the change to review).

use crate::api::Action;
use crate::app::App;
use crate::settings::Saved;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// How many actions the window can send: one sample of each is in `actions.jsonl`.
const ACTION_COUNT: usize = 170;

const SNAPSHOT_ROOT: &str = "ROMEVI_TEST_GOLDEN_SNAPSHOT_ROOT";

fn golden_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join(name)
}

fn golden(name: &str) -> String {
    std::fs::read_to_string(golden_path(name))
        .unwrap_or_else(|error| panic!("{name}: {error}"))
        .replace("\r\n", "\n")
}

fn blessing() -> bool {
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

#[test]
fn every_action_sample_is_read() {
    let text = golden("actions.jsonl");
    let mut kinds = BTreeSet::new();
    for (number, line) in text
        .lines()
        .enumerate()
        .filter(|(_, sample)| !sample.trim().is_empty())
    {
        let value: Value = serde_json::from_str(line).unwrap();
        let kind = format!(
            "{}/{}",
            value["area"].as_str().unwrap(),
            value["type"].as_str().unwrap()
        );
        assert!(kinds.insert(kind.clone()), "{kind} is sampled twice");
        if let Err(error) = serde_json::from_value::<Action>(value) {
            panic!("line {}: {kind}: {error}", number + 1);
        }
    }
    assert_eq!(kinds.len(), ACTION_COUNT, "one sample per action");
}

#[test]
fn an_action_without_its_area_is_refused() {
    let flat = serde_json::json!({ "type": "select", "repo": null });
    assert!(serde_json::from_value::<Action>(flat).is_err());
    let elsewhere = serde_json::json!({ "area": "install", "type": "select", "repo": null });
    assert!(serde_json::from_value::<Action>(elsewhere).is_err());
}

#[test]
fn default_settings_are_written_as_before() {
    let json = serde_json::to_string_pretty(&Saved::default()).unwrap();
    same_as_golden("settings-default.json", &format!("{json}\n"));
}

#[test]
fn full_settings_round_trip_byte_for_byte() {
    let text = golden("settings-full.json");
    let saved: Saved = serde_json::from_str(&text).unwrap();
    let json = serde_json::to_string_pretty(&saved).unwrap();
    assert_eq!(format!("{json}\n"), text);
}

/// Every key path in `value`: `a.b`, and `a[]` and `a[].c` for arrays and their items.
fn key_paths(value: &Value, prefix: &str, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                out.insert(path.clone());
                key_paths(inner, &path, out);
            }
        }
        Value::Array(items) => {
            let path = format!("{prefix}[]");
            out.insert(path.clone());
            for item in items {
                key_paths(item, &path, out);
            }
        }
        _ => {}
    }
}

/// Lists whose items depend on the PC the test runs on (its drives, tools and runners): only
/// the list itself is compared, not its items' keys.
const PC_LISTS: &[&str] = &[
    "offline[]",
    "settings.developer.tools[]",
    "settings.developer.agent_runner.agents[]",
    "settings.mac_runner.protons[]",
    "backgrounds[]",
    "languages[]",
];

fn snapshot_keys(saved: Saved) -> Vec<String> {
    let mut app = App::for_tests(saved);
    let value = serde_json::to_value(app.snapshot()).unwrap();
    let mut out = BTreeSet::new();
    key_paths(&value, "", &mut out);
    out.into_iter()
        .filter(|path| {
            !PC_LISTS
                .iter()
                .any(|list| path.starts_with(&format!("{list}.")))
        })
        .collect()
}

/// The workspace is process-wide: the snapshot test runs again in a process of its own, with
/// its workspace in a temporary folder. Returns that folder there, and None (done) here.
fn in_own_process(test: &str) -> Option<PathBuf> {
    if let Some(root) = std::env::var_os(SNAPSHOT_ROOT) {
        return Some(PathBuf::from(root));
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("romevi-golden-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .env(SNAPSHOT_ROOT, &root)
        .env("LOCALAPPDATA", &root)
        .args(["--exact", test, "--nocapture"])
        .output();
    let _ = std::fs::remove_dir_all(&root);
    let output = output.unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    None
}

#[test]
fn snapshot_keys_are_unchanged() {
    let Some(root) = in_own_process("api_golden_tests::snapshot_keys_are_unchanged") else {
        return;
    };
    crate::core::dirs::set_workspace_for_tests(&root.join("workspace"));
    let full: Saved = serde_json::from_str(&golden("settings-full.json")).unwrap();
    let keys = serde_json::json!({
        "default": snapshot_keys(Saved::default()),
        "full": snapshot_keys(full),
    });
    let text = serde_json::to_string_pretty(&keys).unwrap();
    same_as_golden("snapshot-keys.json", &format!("{text}\n"));
}
