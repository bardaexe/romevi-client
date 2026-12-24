// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Language packs: every language but English, made and installed by players.
//!
//! A pack is one JSON file:
//!
//! ```json
//! { "format": "romevi-language", "version": 1,
//!   "tag": "de", "name": "Deutsch", "rtl": false,
//!   "window":   { "common": { "cancel": "Abbrechen" }, … },
//!   "launcher": { "Updated {when}": "Aktualisiert: {when}", … } }
//! ```
//!
//! `window` is the window's messages, in the shape of `src/i18n/messages/en`; `launcher` is the
//! launcher's own messages (i18n.rs), from the English text to the translation. Either may leave
//! messages out: those show in English. Settings › Language exports a template (every message,
//! in English, from [`template`]) for a translator to start from, and imports a finished pack.
//!
//! Installed packs are kept as `<settings folder>/languages/<tag>.json` and read at start. The
//! repo's `languages/` folder keeps the translations VILauncher shipped, as packs.

use crate::core::i18n::scan::{normalize, pieces, Piece};
use crate::core::i18n::Catalog;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};

/// The launcher's English messages, found in its code when it was built (build.rs).
pub(crate) const ENGLISH_MESSAGES: &str =
    include_str!(concat!(env!("OUT_DIR"), "/english-messages.json"));
/// What a pack file says it is.
const FORMAT: &str = "romevi-language";
const VERSION: u32 = 1;
/// The window's messages on a build's game settings, and what packs made before called them.
const RUNTIME_MESSAGES: &str = "runtime";
const RUNTIME_MESSAGES_BEFORE: &str = "larp";
/// The largest pack read: the shipped ones are about 300 KB.
const MAX_BYTES: u64 = 4 * 1024 * 1024;
/// The longest language tag a pack may have, in bytes.
const MAX_TAG_LEN: usize = 35;
/// How many letters a tag's language has (`de`, `fil`).
const LANGUAGE_LETTERS: std::ops::RangeInclusive<usize> = 2..=3;
/// How many letters or digits each of a tag's other subtags has (`BR`, `Latn`, `419`).
const SUBTAG_CHARS: std::ops::RangeInclusive<usize> = 2..=8;
/// The longest name a pack may give its language, in characters.
const MAX_NAME_CHARS: usize = 64;

/// A pack file as written.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackFile {
    pub format: String,
    pub version: u32,
    pub tag: String,
    pub name: String,
    #[serde(default)]
    pub rtl: bool,
    #[serde(default)]
    pub window: Value,
    #[serde(default)]
    pub launcher: BTreeMap<String, String>,
}

/// An installed language.
pub struct Pack {
    pub tag: String,
    pub name: String,
    pub rtl: bool,
    /// The window's messages, sent to the window when it shows this language.
    pub window: Value,
    pub(crate) catalog: Catalog,
    /// How many of the window's messages it has.
    pub window_count: usize,
    /// How many of the launcher's messages it has (and keeps).
    pub launcher_count: usize,
}

/// What the window lists in Settings › Language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Info {
    pub tag: String,
    pub name: String,
    pub rtl: bool,
    pub window_count: usize,
    pub launcher_count: usize,
    pub launcher_total: usize,
}

/// A BCP 47 tag the way packs write them: a 2- or 3-letter language, then subtags of 2 to 8
/// letters or digits (`de`, `pt-BR`, `sr-Latn`, `es-419`). Not English, which is built in.
fn valid_tag(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let language = parts.next().unwrap_or_default();
    tag.len() <= MAX_TAG_LEN
        && LANGUAGE_LETTERS.contains(&language.len())
        && language.bytes().all(|b| b.is_ascii_alphabetic())
        && !language.eq_ignore_ascii_case(crate::core::i18n::ENGLISH)
        && parts.all(|subtag| {
            SUBTAG_CHARS.contains(&subtag.len())
                && subtag.bytes().all(|b| b.is_ascii_alphanumeric())
        })
}

/// Counts the messages in a window tree: each string, and each plural object (`other` set).
fn count_messages(value: &Value) -> usize {
    match value {
        Value::String(_) => 1,
        Value::Object(map) if map.get("other").is_some_and(Value::is_string) => 1,
        Value::Object(map) => map.values().map(count_messages).sum(),
        _ => 0,
    }
}

fn slots(text: &str) -> Option<BTreeSet<String>> {
    Some(
        pieces(text)?
            .into_iter()
            .filter_map(|p| match p {
                Piece::Slot(name) => Some(name),
                Piece::Text(_) => None,
            })
            .collect(),
    )
}

/// Reads a pack. A launcher message whose translation is empty, or whose placeholders differ
/// from its English, is left out (it shows in English) rather than refusing the whole pack.
pub(crate) fn parse(bytes: &[u8]) -> Result<Pack, String> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(msg_str!("The language file is larger than 4 MB.").into());
    }
    let file: PackFile = serde_json::from_slice(bytes)
        .map_err(|error| msg!("This is not a language file: {error}"))?;
    if file.format != FORMAT || file.version != VERSION {
        return Err(msg_str!("This language file is for another launcher or version.").into());
    }
    if !valid_tag(&file.tag) {
        return Err(msg!(
            "The language file's tag is not a language code such as de or pt-BR: {tag}",
            tag = file.tag
        ));
    }
    let name = file.name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(msg_str!("The language file needs a name of 1 to 64 characters.").into());
    }
    let window = match file.window {
        Value::Null => Value::Object(Default::default()),
        Value::Object(mut map) => {
            if let Some(messages) = map.remove(RUNTIME_MESSAGES_BEFORE) {
                map.entry(RUNTIME_MESSAGES).or_insert(messages);
            }
            Value::Object(map)
        }
        _ => return Err(msg_str!("The language file's window part is not an object.").into()),
    };
    let mut kept = Vec::new();
    for (english, translated) in file.launcher {
        let Some(key) = normalize(&english) else {
            continue;
        };
        if translated.trim().is_empty() || slots(&key) != slots(&translated) {
            continue;
        }
        kept.push((key, translated));
    }
    let english = english_set();
    let launcher_count = kept.iter().filter(|(key, _)| english.contains(key)).count();
    Ok(Pack {
        tag: file.tag,
        name: name.to_owned(),
        rtl: file.rtl,
        window_count: count_messages(&window),
        window,
        catalog: Catalog::new(kept, file.rtl),
        launcher_count,
    })
}

/// The English messages as a set, read from [`ENGLISH_MESSAGES`] the first time they are asked for.
fn english_set() -> &'static BTreeSet<String> {
    static SET: OnceLock<BTreeSet<String>> = OnceLock::new();
    SET.get_or_init(|| serde_json::from_str(ENGLISH_MESSAGES).unwrap_or_default())
}

/// How many English messages the launcher has, counted the first time it is asked for.
fn english_total() -> usize {
    static TOTAL: OnceLock<usize> = OnceLock::new();
    *TOTAL.get_or_init(|| {
        serde_json::from_str::<Vec<String>>(ENGLISH_MESSAGES)
            .map(|messages| messages.len())
            .unwrap_or(0)
    })
}

/// The template a translator starts from: every message, in English, under a placeholder tag.
/// `window` is the window's English messages (it alone has them).
pub(crate) fn template(window: Value) -> PackFile {
    let english: Vec<String> = serde_json::from_str(ENGLISH_MESSAGES).unwrap_or_default();
    PackFile {
        format: FORMAT.to_owned(),
        version: VERSION,
        tag: "xx".to_owned(),
        name: "Language name in that language".to_owned(),
        rtl: false,
        window,
        launcher: english.into_iter().map(|m| (m.clone(), m)).collect(),
    }
}

static INSTALLED: RwLock<BTreeMap<String, Arc<Pack>>> = RwLock::new(BTreeMap::new());

/// `<settings folder>/languages`.
pub(crate) fn folder() -> PathBuf {
    crate::core::dirs::settings_folder().join("languages")
}

/// Reads the installed packs, replacing what was read before. A file that doesn't read as a
/// pack is left where it is and skipped.
pub(crate) fn load_all() {
    load_from(&folder());
}

fn load_from(dir: &Path) {
    let mut found = BTreeMap::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let Ok(file) = std::fs::File::open(&path) else {
                continue;
            };
            let mut bytes = Vec::new();
            if file.take(MAX_BYTES + 1).read_to_end(&mut bytes).is_err() {
                continue;
            }
            if let Ok(pack) = parse(&bytes) {
                found.insert(pack.tag.to_ascii_lowercase(), Arc::new(pack));
            }
        }
    }
    *INSTALLED.write().unwrap_or_else(|e| e.into_inner()) = found;
}

/// The installed pack for `tag` (any case).
pub(crate) fn installed(tag: &str) -> Option<Arc<Pack>> {
    INSTALLED
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(&tag.trim().to_ascii_lowercase())
        .cloned()
}

/// The installed packs' tags, as their files write them.
pub(crate) fn installed_tags() -> Vec<String> {
    INSTALLED
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .values()
        .map(|p| p.tag.clone())
        .collect()
}

/// The installed languages, by name.
pub(crate) fn list() -> Vec<Info> {
    let total = english_total();
    let mut out: Vec<Info> = INSTALLED
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .values()
        .map(|pack| Info {
            tag: pack.tag.clone(),
            name: pack.name.clone(),
            rtl: pack.rtl,
            window_count: pack.window_count,
            launcher_count: pack.launcher_count,
            launcher_total: total,
        })
        .collect();
    out.sort_by_key(|i| i.name.to_lowercase());
    out
}

/// Installs the pack at `source` (replacing an installed one with the same tag) and returns its
/// tag. The file is checked before anything is written.
pub(crate) fn install(source: &Path) -> Result<String, String> {
    install_into(source, &folder())
}

fn install_into(source: &Path, dir: &Path) -> Result<String, String> {
    let file = std::fs::File::open(source)
        .map_err(|error| msg!("Could not open the language file: {error}"))?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| msg!("Could not open the language file: {error}"))?;
    let pack = parse(&bytes)?;
    std::fs::create_dir_all(dir).map_err(|error| msg!("Could not save the language: {error}"))?;
    let target = dir.join(format!("{}.json", pack.tag));
    let temp = target.with_extension("json.new");
    std::fs::write(&temp, &bytes)
        .and_then(|()| std::fs::rename(&temp, &target))
        .map_err(|error| msg!("Could not save the language: {error}"))?;
    let tag = pack.tag.clone();
    INSTALLED
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .insert(tag.to_ascii_lowercase(), Arc::new(pack));
    Ok(tag)
}

/// Removes the installed pack for `tag`.
pub(crate) fn remove(tag: &str) -> Result<(), String> {
    remove_from(tag, &folder())
}

fn remove_from(tag: &str, dir: &Path) -> Result<(), String> {
    let pack = installed(tag).ok_or_else(|| msg!("Unknown language: {tag}"))?;
    let file = dir.join(format!("{}.json", pack.tag));
    match std::fs::remove_file(&file) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(msg!("Could not remove the language: {error}")),
    }
    INSTALLED
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&pack.tag.to_ascii_lowercase());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pack(launcher: Value) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "format": FORMAT, "version": VERSION, "tag": "nl", "name": "Nederlands",
            "window": { "common": { "cancel": "Annuleren", "items": { "one": "1 item", "other": "{count} items" } } },
            "launcher": launcher
        }))
        .unwrap()
    }

    #[test]
    fn a_partial_pack_is_read_and_bad_entries_are_left_out() {
        let bytes = pack(json!({
            "Updated {when}": "Bijgewerkt {when}",
            "Install failed: {error}": "Installatie mislukt",
            "Stopped": "   "
        }));
        let parsed = parse(&bytes).unwrap();
        assert_eq!(parsed.window_count, 2);
        assert_eq!(
            parsed.catalog.localize("Updated 3 days ago", 0),
            "Bijgewerkt 3 days ago"
        );
        // A dropped placeholder or an empty translation is English, not wrong.
        assert_eq!(
            parsed.catalog.localize("Install failed: disk full", 0),
            "Install failed: disk full"
        );
        assert_eq!(parsed.catalog.localize("Stopped", 0), "Stopped");
    }

    #[test]
    fn a_pack_made_before_keeps_its_game_settings() {
        let window = |name: &str| {
            let bytes = json!({
                "format": FORMAT, "version": VERSION, "tag": "nl", "name": "Nederlands",
                "window": { name: { "title": "Spelinstellingen" } }
            });
            parse(bytes.to_string().as_bytes()).unwrap().window
        };
        assert_eq!(
            window(RUNTIME_MESSAGES_BEFORE)["runtime"]["title"],
            "Spelinstellingen"
        );
        assert_eq!(window("runtime"), window(RUNTIME_MESSAGES_BEFORE));
    }

    #[test]
    fn files_that_are_not_packs_are_refused() {
        let base = || -> Value { serde_json::from_slice(&pack(json!({}))).unwrap() };
        let bad = |change: &dyn Fn(&mut Value)| {
            let mut value = base();
            change(&mut value);
            parse(&serde_json::to_vec(&value).unwrap()).is_err()
        };
        assert!(parse(&pack(json!({}))).is_ok());
        assert!(bad(&|v| v["format"] = json!("romevi")));
        assert!(bad(&|v| v["version"] = json!(2)));
        assert!(bad(&|v| v["tag"] = json!("en")));
        assert!(bad(&|v| v["tag"] = json!("en-GB")));
        assert!(bad(&|v| v["tag"] = json!("../../evil")));
        assert!(bad(&|v| v["tag"] = json!("x")));
        assert!(bad(&|v| v["name"] = json!("")));
        assert!(bad(&|v| v["window"] = json!(["not", "an", "object"])));
        assert!(bad(&|v| v["extra"] = json!(1)));
        assert!(parse(b"not json").is_err());
        assert!(parse(&vec![b' '; MAX_BYTES as usize + 1]).is_err());
        for tag in ["de", "pt-BR", "sr-Latn", "es-419", "fil"] {
            assert!(valid_tag(tag), "{tag}");
        }
    }

    #[test]
    fn the_template_has_every_launcher_message_in_english() {
        let english: Vec<String> = serde_json::from_str(ENGLISH_MESSAGES).unwrap();
        /// Fewer messages than this means the build's scan missed the code.
        const FEWEST_MESSAGES: usize = 100;
        assert!(
            english.len() > FEWEST_MESSAGES,
            "the build found {} messages",
            english.len()
        );
        let file = template(json!({ "common": { "cancel": "Cancel" } }));
        assert_eq!(file.launcher.len(), english.len());
        assert!(file.launcher.iter().all(|(k, v)| k == v));
        // A filled-in template is a pack.
        let mut filled = file.clone();
        filled.tag = "nl".into();
        filled.name = "Nederlands".into();
        assert!(parse(&serde_json::to_vec(&filled).unwrap()).is_ok());
    }

    #[test]
    fn a_pack_installs_and_removes() {
        let dir = std::env::temp_dir().join(format!("romevi-languages-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("download.json");
        std::fs::write(&source, pack(json!({}))).unwrap();
        let installed_dir = dir.join("languages");
        assert_eq!(install_into(&source, &installed_dir).unwrap(), "nl");
        assert!(installed_dir.join("nl.json").is_file());
        assert!(installed("NL").is_some());
        load_from(&installed_dir);
        assert!(installed_tags().contains(&"nl".to_owned()));
        remove_from("nl", &installed_dir).unwrap();
        assert!(!installed_dir.join("nl.json").exists());
        assert!(installed("nl").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
