// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The switches a project's own docs name (`VICTORY_FOO=1`), so a repo's switch can be offered as
//! a fix.

use std::path::Path;

/// The most files read from a project's `docs` folder.
const DOC_FILES_MAX: usize = 8;

/// The switches in one line of a project's docs: `VICTORY_FOO=1` in backticks.
pub(crate) fn switches_from(line: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for piece in line.split('`') {
        let token = piece.split_whitespace().next().unwrap_or("");
        let Some(rest) = token.strip_prefix("VICTORY_") else {
            continue;
        };
        let name_len = rest
            .bytes()
            .take_while(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || *byte == b'_')
            .count();
        if name_len == 0 {
            continue;
        }
        let name = format!("VICTORY_{}", &rest[..name_len]);
        let value = rest[name_len..]
            .strip_prefix('=')
            .map(|written| {
                written
                    .trim_end_matches([',', '.', ';', ')', ']'])
                    .trim_matches('"')
                    .to_string()
            })
            .filter(|written| !written.is_empty())
            .unwrap_or_else(|| "0".to_string());
        if !found.iter().any(|(have, _)| have == &name) {
            found.push((name, value));
        }
    }
    found
}

/// Current problems a project's own docs name, with the switches they tell you to set:
/// (source, line number, the line, the switches, whether it is a stated known problem).
/// Only headings about known problems or the newest changes are read, so old history does
/// not pile switches on.
/// One switch a repo's notes recommend: (name, line, note, settings, known problem).
pub(crate) type RepoSwitch = (String, usize, String, Vec<(String, String)>, bool);

pub(crate) fn repo_switches(repo: &Path) -> Vec<RepoSwitch> {
    let mut files = vec![repo.join("README.md")];
    if let Ok(entries) = std::fs::read_dir(repo.join("docs")) {
        for entry in entries.flatten().take(DOC_FILES_MAX) {
            if entry
                .path()
                .extension()
                .and_then(|extension| extension.to_str())
                == Some("md")
            {
                files.push(entry.path());
            }
        }
    }
    let mut found = Vec::new();
    let mut seen = Vec::new();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let source = path
            .strip_prefix(repo)
            .unwrap_or(&path)
            .display()
            .to_string();
        let mut active = false;
        let mut heading_level = 0;
        let mut known = false;
        for (at, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix('#') {
                let level = trimmed.bytes().take_while(|byte| *byte == b'#').count();
                let lower = rest.to_lowercase();
                if lower.contains("known problem") || lower.contains("newest") {
                    active = true;
                    heading_level = level;
                } else if active && level <= heading_level {
                    active = false;
                }
                known = false;
                continue;
            }
            if !active {
                continue;
            }
            if trimmed.starts_with(['-', '*']) {
                known = false;
            }
            if trimmed.to_lowercase().contains("known problem") {
                known = true;
            }
            let pairs = switches_from(trimmed);
            if pairs.is_empty() {
                continue;
            }
            let lower = trimmed.to_lowercase();
            let recommended = lower.contains("to play")
                || lower.contains("set ")
                || lower.contains("until")
                || lower.contains("turn off");
            if !recommended {
                continue;
            }
            let fresh: Vec<(String, String)> = pairs
                .into_iter()
                .filter(|(name, _)| !seen.contains(name))
                .collect();
            if fresh.is_empty() {
                continue;
            }
            seen.extend(fresh.iter().map(|(name, _)| name.clone()));
            found.push((
                source.clone(),
                at + 1,
                trimmed.trim_start_matches(['-', '*', ' ']).to_string(),
                fresh,
                known,
            ));
        }
    }
    found
}
