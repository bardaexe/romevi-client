// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The launcher's English messages, found in its code: every `msg!` / `msg_str!` string, and the
//! shipped known problems' and add-ons' texts that reach the window translated.
//!
//! Shared by `build.rs`, which writes the list into the binary for a language pack's template
//! (language_pack.rs), and by i18n.rs, which uses [`pieces`] to read messages and, in its tests,
//! checks the messages themselves.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A piece of a message: text, or a placeholder's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    Text(String),
    Slot(String),
}

/// `text` in pieces. `{{` and `}}` are a brace; `{name}` and `{name:spec}` a
/// placeholder (the spec dropped); `{}` the next numbered one. None when a
/// brace is not closed.
pub(crate) fn pieces(text: &str) -> Option<Vec<Piece>> {
    let mut out = Vec::new();
    let mut literal = String::new();
    let mut next_index = 0;
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                literal.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                literal.push('}');
            }
            '{' => {
                let mut inside = String::new();
                loop {
                    match chars.next()? {
                        '}' => break,
                        name_char => inside.push(name_char),
                    }
                }
                let name = inside.split(':').next().unwrap_or("").trim().to_owned();
                let name = if name.is_empty() {
                    next_index += 1;
                    (next_index - 1).to_string()
                } else {
                    name
                };
                if !literal.is_empty() {
                    out.push(Piece::Text(std::mem::take(&mut literal)));
                }
                out.push(Piece::Slot(name));
            }
            character => literal.push(character),
        }
    }
    if !literal.is_empty() {
        out.push(Piece::Text(literal));
    }
    Some(out)
}

/// A message in the catalog's own spelling: placeholders as `{name}`, braces doubled.
pub(crate) fn normalize(text: &str) -> Option<String> {
    Some(
        pieces(text)?
            .iter()
            .map(|piece| match piece {
                Piece::Text(fixed) => fixed.replace('{', "{{").replace('}', "}}"),
                Piece::Slot(name) => format!("{{{name}}}"),
            })
            .collect(),
    )
}

// Read by build.rs and the tests, not by the launcher itself.
#[cfg_attr(not(test), allow(dead_code))]
fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The text of the Rust string literal at the start of `code` (plain or
/// raw), and the rest of the code after it. None when `code` doesn't start with one.
// Read by build.rs and the tests, not by the launcher itself.
#[cfg_attr(not(test), allow(dead_code))]
fn string_literal(code: &str) -> Option<(String, &str)> {
    /// A backslash and the line break after it, in bytes.
    const CONTINUATION_LEN: usize = 2;
    let code = code.trim_start();
    if let Some(raw) = code.strip_prefix('r') {
        let hashes = raw.chars().take_while(|c| *c == '#').count();
        let body = raw[hashes..].strip_prefix('"')?;
        let end = format!("\"{}", "#".repeat(hashes));
        let at = body.find(&end)?;
        return Some((body[..at].to_owned(), &body[at + end.len()..]));
    }
    let body = code.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = body.char_indices();
    while let Some((i, character)) = chars.next() {
        match character {
            '"' => return Some((out, &body[i + 1..])),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                '0' => out.push('\0'),
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                '\'' => out.push('\''),
                'u' => {
                    let mut hex = String::new();
                    for (_, digit) in chars.by_ref() {
                        match digit {
                            '{' => {}
                            '}' => break,
                            digit => hex.push(digit),
                        }
                    }
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                '\n' | '\r' => {
                    // A line continuation: the line break and the next line's indent go.
                    let rest = &body[i + CONTINUATION_LEN..];
                    let skip = rest.len() - rest.trim_start().len();
                    for _ in 0..rest[..skip].chars().count() {
                        chars.next();
                    }
                }
                _ => return None,
            },
            character => out.push(character),
        }
    }
    None
}

/// Every marked message under `manifest_dir` (`src-tauri`), normalized, with the file it is
/// in. Errors name the file and the message that could not be read.
// Read by build.rs and the tests, not by the launcher itself.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn marked_messages(manifest_dir: &Path) -> Result<BTreeMap<String, String>, String> {
    let root = manifest_dir.join("src");
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    files.sort();
    let mut found = BTreeMap::new();
    for file in files {
        // These files' own examples and markers are not messages.
        let own = [
            Path::new("core/i18n/mod.rs"),
            Path::new("core/i18n/scan.rs"),
        ];
        if file.strip_prefix(&root).is_ok_and(|p| own.contains(&p)) {
            continue;
        }
        let code =
            std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let name = file
            .strip_prefix(&root)
            .unwrap_or(&file)
            .display()
            .to_string();
        for marker in ["msg!(", "msg_str!("] {
            let mut rest = code.as_str();
            while let Some(at) = rest.find(marker) {
                // Skip `some_msg!(`: the marker must start a word.
                let before = rest[..at].chars().next_back();
                rest = &rest[at + marker.len()..];
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let (text, after) = string_literal(rest)
                    .ok_or_else(|| format!("{name}: {marker} must start with a string literal"))?;
                let normalized = normalize(&text)
                    .ok_or_else(|| format!("{name}: unclosed brace in {text:?}"))?;
                found.insert(normalized, name.clone());
                rest = after;
            }
        }
    }
    // The shipped known problems' summaries reach the window inside a message
    // ("Known problem reported for this project: {summary}"), so each is a message too.
    let manifest = manifest_dir.join("known-problems/known-problems.json");
    let text =
        std::fs::read_to_string(&manifest).map_err(|e| format!("known-problems.json: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("known-problems.json: {e}"))?;
    for entry in json["entries"].as_array().into_iter().flatten() {
        let summary = entry["summary"].as_str().unwrap_or_default();
        let normalized = normalize(summary)
            .ok_or_else(|| format!("known-problems.json: unclosed brace in {summary:?}"))?;
        found.insert(normalized, "known-problems/known-problems.json".to_owned());
    }
    // The shipped add-ons' name, summary and warning reach the window translated
    // (the Launch tab's add-ons), so each is a message too.
    let folder = manifest_dir.join("addons");
    let mut manifests: Vec<PathBuf> = std::fs::read_dir(&folder)
        .map_err(|e| format!("addons: {e}"))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    manifests.sort();
    for manifest in manifests {
        let name = format!(
            "addons/{}",
            manifest.file_name().unwrap_or_default().to_string_lossy()
        );
        let text = std::fs::read_to_string(&manifest).map_err(|e| format!("{name}: {e}"))?;
        let json: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
        for field in ["name", "summary", "warning"] {
            let text = json[field].as_str().unwrap_or_default();
            let normalized =
                normalize(text).ok_or_else(|| format!("{name}: unclosed brace in {text:?}"))?;
            found.insert(normalized, name.clone());
        }
    }
    Ok(found)
}
