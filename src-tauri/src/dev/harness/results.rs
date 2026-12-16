// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A harness run's result files: where they go, which are kept, scrubbed of what must not leave
//! the PC.

use crate::dev::harness::Verdict;
use crate::dev::harness::KEEP;
use serde_json::Value;
use std::path::Path;
use std::path::PathBuf;
use std::time::SystemTime;
/// `<workspace>/logs/harness`.
pub(crate) fn dir(workspace: &Path) -> PathBuf {
    workspace.join("logs").join("harness")
}

/// `20261201T093012Z`.
pub(crate) fn is_stamp(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 16
        && b[8] == b'T'
        && b[15] == b'Z'
        && b[..8].iter().chain(&b[9..15]).all(u8::is_ascii_digit)
}

/// A verdict file's project part and stamp: `<file name>-<stamp>.json`.
pub(crate) fn split_name(name: &str) -> Option<(&str, &str)> {
    let stem = name.strip_suffix(".json")?;
    let (file, stamp) = stem.rsplit_once('-')?;
    (is_stamp(stamp) && !file.is_empty()).then_some((file, stamp))
}

/// The verdict files of `slug` (all projects: None), newest first.
pub(crate) fn files(workspace: &Path, slug: Option<&str>) -> Vec<String> {
    let want = slug.map(crate::job::log::file_name);
    let mut names: Vec<String> = std::fs::read_dir(dir(workspace))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| {
            split_name(name).is_some_and(|(file, _)| want.as_deref().is_none_or(|w| w == file))
        })
        .collect();
    names.sort_by(|a, b| {
        let stamp = |n: &str| {
            split_name(n)
                .map(|(_, s)| s.to_string())
                .unwrap_or_default()
        };
        stamp(b).cmp(&stamp(a)).then_with(|| b.cmp(a))
    });
    names
}

/// Whether `name` is a verdict file's name (no folders).
pub(crate) fn is_file_name(name: &str) -> bool {
    split_name(name).is_some()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// The newest `last` verdicts of `slug` (all projects: None), newest first, with their file names.
pub(crate) fn results(workspace: &Path, slug: Option<&str>, last: usize) -> Vec<(String, Verdict)> {
    files(workspace, slug)
        .into_iter()
        .filter_map(|name| {
            let text = std::fs::read_to_string(dir(workspace).join(&name)).ok()?;
            let verdict = serde_json::from_str(&text).ok()?;
            Some((name, verdict))
        })
        .take(last)
        .collect()
}

pub(crate) fn scrub_value(value: &mut Value, private: &[String]) {
    match value {
        Value::String(s) => *s = crate::fix::report::scrub(s, private),
        Value::Array(items) => items.iter_mut().for_each(|v| scrub_value(v, private)),
        Value::Object(map) => map.values_mut().for_each(|v| scrub_value(v, private)),
        _ => {}
    }
}

/// Writes `verdict`, scrubbed, as `logs/harness/<slug>-<stamp>.json` and keeps the newest
/// [`KEEP`] of the project. Returns the file.
pub(crate) fn write(
    workspace: &Path,
    slug: &str,
    verdict: &Verdict,
    private: &[String],
) -> Result<PathBuf, String> {
    let dir = dir(workspace);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = crate::job::log::history_stamp(SystemTime::now());
    let path = dir.join(format!("{}-{stamp}.json", crate::job::log::file_name(slug)));
    let mut value = serde_json::to_value(verdict).map_err(|e| e.to_string())?;
    scrub_value(&mut value, private);
    let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    for old in files(workspace, Some(slug)).into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(dir.join(old));
    }
    Ok(path)
}
