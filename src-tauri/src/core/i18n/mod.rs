// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's own messages in the player's language.
//!
//! A message for the player is written in English where it is made, and
//! marked: `msg!` is `format!` for a message (`msg!("Could not open {path}")`),
//! `msg_str!` a `&'static str` message without placeholders. Inside the
//! launcher it stays English, so logs, problem reports, `--fix` and the agent
//! tool read the same as before. It is translated only where it crosses into
//! the window, with [`localize`]: the snapshot, an action's answer and its
//! errors.
//!
//! English is the only language built in. Every other language is a pack the
//! player installs (language_pack.rs): its `launcher` part is the catalog this
//! module reads. [`localize`] finds the English text in the current pack's
//! catalog: as it is, or as a message with placeholders whose values are taken
//! from the text (and translated in turn when they are messages too). Text it
//! does not know (a path, Git's output, an OS error, a message the pack leaves
//! out) stays as it is, in English.
//!
//! A catalog maps the English message, with its placeholders as `{name}`
//! (format specs dropped, `{}` as `{0}`, `{1}`…), to the translation. The
//! tests check the messages themselves; packs may be partial. docs/I18N.md says
//! how to add a message or make a language.

use crate::core::i18n::pack::Pack;
use crate::core::i18n::scan::{pieces, Piece};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// An English message for the player, made as `format!` makes it. The window
/// shows it translated (see the module notes); everywhere else it stays English.
macro_rules! msg {
    ($($arg:tt)*) => {
        ::std::format!($($arg)*)
    };
}

/// An English message for the player without placeholders, as a `&'static str`.
macro_rules! msg_str {
    ($text:literal) => {
        $text
    };
}

pub(crate) mod pack;
pub(crate) mod scan;

/// The tag of English, the built-in language.
pub const ENGLISH: &str = "en";

/// The player's choice (a tag; none: follow the system), else the first of the
/// system's languages an installed pack speaks, else English (None).
pub fn resolve(choice: Option<&str>, system: &[String]) -> Option<Arc<Pack>> {
    if let Some(choice) = choice {
        if choice.trim().eq_ignore_ascii_case(ENGLISH) {
            return None;
        }
        if let Some(pack) = crate::core::i18n::pack::installed(choice) {
            return Some(pack);
        }
    }
    let tags = crate::core::i18n::pack::installed_tags();
    system.iter().find_map(|tag| {
        let tag = matching(tag, &tags)?;
        if tag.eq_ignore_ascii_case(ENGLISH) {
            return None;
        }
        crate::core::i18n::pack::installed(&tag)
    })
}

/// Of `available` tags (and English), the one closest to the system tag `wanted` (any BCP 47
/// tag, `_` or `-`): the same tag, else one with the same language whose other subtags the
/// wanted tag has, else the language alone, else any tag of that language. Chinese is split as
/// people read it: Taiwan, Hong Kong, Macau and `Hant` are traditional (`zh-TW`), the rest
/// simplified (`zh-CN`). English is matched by its language only. None when nothing fits.
pub fn matching(wanted: &str, available: &[String]) -> Option<String> {
    let wanted = wanted.trim().to_ascii_lowercase().replace('_', "-");
    let mut parts: Vec<&str> = wanted.split('-').filter(|p| !p.is_empty()).collect();
    let language = *parts.first()?;
    if language == ENGLISH {
        return Some(ENGLISH.to_owned());
    }
    if language == "zh" {
        let traditional = parts[1..]
            .iter()
            .any(|p| matches!(*p, "hant" | "tw" | "hk" | "mo"));
        parts = vec!["zh", if traditional { "tw" } else { "cn" }];
    }
    let lower: Vec<(String, &String)> = available
        .iter()
        .map(|t| (t.to_ascii_lowercase(), t))
        .collect();
    let joined = parts.join("-");
    if let Some((_, tag)) = lower.iter().find(|(l, _)| *l == joined) {
        return Some((*tag).clone());
    }
    let same_language = |l: &str| l == language || l.starts_with(&format!("{language}-"));
    lower
        .iter()
        .filter(|(l, _)| same_language(l))
        .max_by_key(|(l, _)| {
            let subtags: Vec<&str> = l.split('-').skip(1).collect();
            let all_wanted = subtags.iter().all(|s| parts[1..].contains(s));
            (all_wanted, std::cmp::Reverse(subtags.len()))
        })
        .map(|(_, tag)| (*tag).clone())
}

static CURRENT: RwLock<Option<Arc<Pack>>> = RwLock::new(None);

/// The pack the window is shown in; None: English.
pub fn current() -> Option<Arc<Pack>> {
    CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The current language's tag (`en` for English).
pub fn current_tag() -> String {
    current().map_or_else(|| ENGLISH.to_owned(), |pack| pack.tag.clone())
}

pub fn set_current(pack: Option<Arc<Pack>>) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = pack;
}

/// `text`, an English message, in the current language. Text that is not a
/// known message comes back as it is.
pub fn localize(text: &str) -> String {
    match current() {
        Some(pack) => {
            let localized = pack.catalog.localize(text, 0);
            if pack.rtl {
                isolate_ltr_runs(&localized)
            } else {
                localized
            }
        }
        None => text.to_owned(),
    }
}

/// [`localize`] for an optional message.
pub fn localize_opt(text: Option<&str>) -> Option<String> {
    text.map(localize)
}

pub(crate) struct Catalog {
    /// The language reads right to left: values are isolated so their order survives.
    rtl: bool,
    /// Messages without placeholders: English text to translation.
    exact: HashMap<String, String>,
    /// Messages with placeholders: the English pieces and the translation's pieces,
    /// the most specific (longest fixed text) first.
    templates: Vec<(Vec<Piece>, Vec<Piece>)>,
}

impl Catalog {
    pub(crate) fn new(entries: impl IntoIterator<Item = (String, String)>, rtl: bool) -> Catalog {
        let mut exact = HashMap::new();
        let mut templates = Vec::new();
        for (english, translated) in entries {
            let (Some(from), Some(to)) = (pieces(&english), pieces(&translated)) else {
                continue;
            };
            if from.iter().any(|p| matches!(p, Piece::Slot(_))) {
                templates.push((from, to));
            } else {
                exact.insert(text_of(&from), text_of(&to));
            }
        }
        templates.sort_by_key(|(from, _)| std::cmp::Reverse(fixed_len(from)));
        Catalog {
            rtl,
            exact,
            templates,
        }
    }

    pub(crate) fn localize(&self, text: &str, depth: u8) -> String {
        if let Some((_, found)) = self.best(text, depth) {
            return found;
        }
        // Several messages, one per line (errors are sometimes joined that way).
        if text.contains('\n') && depth < 4 {
            return text
                .split('\n')
                .map(|line| self.localize(line, depth + 1))
                .collect::<Vec<_>>()
                .join("\n");
        }
        text.to_owned()
    }

    /// The best reading of `text` as a message, and its translation. A value
    /// can be a message too ("Install failed: {error}"), so a reading scores
    /// the fixed text it explains, its values' messages included; on a tie,
    /// a message that starts with fixed text wins ("Updated {when}" over
    /// "{days} days ago" for "Updated 3 days ago").
    fn best(&self, text: &str, depth: u8) -> Option<(usize, String)> {
        if let Some(found) = self.exact.get(text) {
            return Some((text.len(), found.clone()));
        }
        let mut best: Option<((usize, bool), String)> = None;
        for (from, to) in &self.templates {
            let mut values = HashMap::new();
            if !matches(from, text, &mut values) {
                continue;
            }
            let mut score = fixed_len(from);
            let mut filled: HashMap<&str, String> = HashMap::new();
            for (name, value) in &values {
                let read = (depth < 4).then(|| self.best(value, depth + 1)).flatten();
                let (value_score, translated) = read.unwrap_or((0, (*value).to_owned()));
                score += value_score;
                filled.insert(name.as_str(), translated);
            }
            let rank = (score, matches!(from.first(), Some(Piece::Text(_))));
            if best.as_ref().is_some_and(|(b, _)| *b >= rank) {
                continue;
            }
            let out = to
                .iter()
                .map(|piece| match piece {
                    Piece::Text(t) => t.clone(),
                    Piece::Slot(name) => match filled.get(name.as_str()) {
                        Some(value) if self.rtl => format!("\u{2068}{value}\u{2069}"),
                        Some(value) => value.clone(),
                        None => format!("{{{name}}}"),
                    },
                })
                .collect();
            best = Some((rank, out));
        }
        best.map(|((score, _), out)| (score, out))
    }
}

/// A letter or digit that starts and continues an LTR run.
fn is_ltr_core(c: char) -> bool {
    c.is_ascii_alphanumeric() || ('\u{00C0}'..='\u{024F}').contains(&c)
}

/// A character allowed between LTR core characters, never at an end.
fn is_ltr_join(c: char) -> bool {
    " ._:/\\%+,#@&=?;~$|'’-".contains(c)
}

/// Wrap each Latin run in an isolate so numbers and units keep their order in RTL.
fn isolate_ltr_runs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.char_indices().peekable();
    let mut inside = 0usize;
    while let Some((_, c)) = chars.next() {
        match c {
            '\u{2068}' => {
                inside += 1;
                out.push(c);
            }
            '\u{2069}' => {
                inside = inside.saturating_sub(1);
                out.push(c);
            }
            _ if inside > 0 => out.push(c),
            _ if is_ltr_core(c) => {
                let mut run = String::from(c);
                let mut joins = String::new();
                while let Some(&(_, next)) = chars.peek() {
                    if is_ltr_core(next) {
                        chars.next();
                        run.push_str(&joins);
                        joins.clear();
                        run.push(next);
                    } else if is_ltr_join(next) {
                        chars.next();
                        joins.push(next);
                    } else {
                        break;
                    }
                }
                while matches!(joins.chars().next(), Some('%' | '+' | '#' | '/' | '\\')) {
                    run.push(joins.remove(0));
                }
                out.push('\u{2068}');
                out.push_str(&run);
                out.push('\u{2069}');
                out.push_str(&joins);
            }
            _ => out.push(c),
        }
    }
    out
}

fn text_of(pieces: &[Piece]) -> String {
    pieces
        .iter()
        .map(|p| match p {
            Piece::Text(t) => t.clone(),
            Piece::Slot(name) => format!("{{{name}}}"),
        })
        .collect()
}

fn fixed_len(pieces: &[Piece]) -> usize {
    pieces
        .iter()
        .map(|p| match p {
            Piece::Text(t) => t.len(),
            Piece::Slot(_) => 0,
        })
        .sum()
}

/// Whether `text` is the message `pattern` with some values in its
/// placeholders, which are put in `values`. A placeholder takes as little as
/// it can, and more when the rest doesn't fit otherwise.
fn matches<'t>(pattern: &[Piece], text: &'t str, values: &mut HashMap<String, &'t str>) -> bool {
    match pattern {
        [] => text.is_empty(),
        [Piece::Text(t), rest @ ..] => {
            text.starts_with(t.as_str()) && matches(rest, &text[t.len()..], values)
        }
        [Piece::Slot(name)] => {
            values.insert(name.clone(), text);
            true
        }
        [Piece::Slot(name), Piece::Text(next), ..] => {
            let mut from = 0;
            while let Some(at) = text[from..].find(next.as_str()) {
                let end = from + at;
                let mut tried = values.clone();
                tried.insert(name.clone(), &text[..end]);
                if matches(&pattern[1..], &text[end..], &mut tried) {
                    *values = tried;
                    return true;
                }
                // Next occurrence: step past this one's first character.
                from = end + text[end..].chars().next().map_or(1, char::len_utf8);
            }
            false
        }
        // Two placeholders side by side can't be told apart; the tests refuse them.
        [Piece::Slot(_), Piece::Slot(_), ..] => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::i18n::scan::normalize;
    use std::collections::BTreeSet;
    use std::path::Path;

    fn catalog_of(entries: &[(&str, &str)]) -> Catalog {
        Catalog::new(
            entries.iter().map(|(a, b)| (a.to_string(), b.to_string())),
            false,
        )
    }

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn system_languages_match_the_closest_installed_pack() {
        let installed = tags(&["de", "zh-TW", "zh-CN", "pt-BR", "fa", "sr-Latn"]);
        let m = |wanted: &str| matching(wanted, &installed);
        assert_eq!(m("de-AT").as_deref(), Some("de"));
        assert_eq!(m("de_Latn_DE").as_deref(), Some("de"));
        assert_eq!(m("zh-Hant-HK").as_deref(), Some("zh-TW"));
        assert_eq!(m("zh_TW").as_deref(), Some("zh-TW"));
        assert_eq!(m("zh-SG").as_deref(), Some("zh-CN"));
        assert_eq!(m("zh").as_deref(), Some("zh-CN"));
        assert_eq!(m("pt-PT").as_deref(), Some("pt-BR"));
        assert_eq!(m("FA-ir").as_deref(), Some("fa"));
        assert_eq!(m("sr").as_deref(), Some("sr-Latn"));
        assert_eq!(m("en-GB").as_deref(), Some("en"));
        assert_eq!(m("ja-JP"), None);
        assert_eq!(m(""), None);
        // The pack for the wanted region wins over the language's other packs.
        let both = tags(&["es", "es-MX"]);
        assert_eq!(matching("es-MX", &both).as_deref(), Some("es-MX"));
        assert_eq!(matching("es-AR", &both).as_deref(), Some("es"));
    }

    #[test]
    fn english_needs_no_pack() {
        assert!(resolve(Some("en"), &tags(&["de-DE"])).is_none());
        assert!(resolve(None, &[]).is_none());
        assert!(resolve(Some("klingon"), &tags(&["ja"])).is_none());
    }

    #[test]
    fn the_german_pack_localizes_relative_times_and_nested_errors_only() {
        let text =
            std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../languages/de.json"))
                .unwrap();
        let pack = crate::core::i18n::pack::parse(&text).unwrap();
        let c = &pack.catalog;
        assert_eq!(
            c.localize("Updated 3 days ago", 0),
            "Aktualisiert: vor 3 Tagen"
        );
        assert_eq!(
            c.localize("Installed 1 minute ago", 0),
            "Installiert: vor 1 Minute"
        );
        assert_eq!(c.localize("1 hour ago", 0), "vor 1 Stunde");
        assert_eq!(c.localize("2 hours ago", 0), "vor 2 Stunden");
        assert_eq!(
            c.localize("Could not open the link: Stopped", 0),
            "Der Link konnte nicht geöffnet werden: Gestoppt"
        );
        assert_eq!(
            c.localize("git: external diagnostic", 0),
            "git: external diagnostic"
        );
    }

    #[test]
    fn messages_are_found_with_their_values() {
        let c = catalog_of(&[
            ("Stopped", "已停止"),
            ("Could not open {path}: {error}", "無法開啟 {path}：{error}"),
            ("Install failed: {error}", "安裝失敗：{error}"),
            ("Updated {when}", "{when}更新"),
            ("{days} days ago", "{days} 天前"),
            ("{{literal}} {name}", "{{字面}} {name}"),
        ]);
        assert_eq!(c.localize("Stopped", 0), "已停止");
        assert_eq!(c.localize("Unknown text", 0), "Unknown text");
        // A placeholder takes as little as it can: the path stops at the first ": ".
        assert_eq!(
            c.localize(
                "Could not open C:\\a\\c.txt: os error 5: Access is denied.",
                0
            ),
            "無法開啟 C:\\a\\c.txt：os error 5: Access is denied."
        );
        assert_eq!(c.localize("Install failed: Stopped", 0), "安裝失敗：已停止");
        assert_eq!(c.localize("Updated 3 days ago", 0), "3 天前更新");
        assert_eq!(c.localize("{literal} x", 0), "{字面} x");
        assert_eq!(
            c.localize("Stopped\nInstall failed: x", 0),
            "已停止\n安裝失敗：x"
        );
    }

    #[test]
    fn values_are_isolated_in_a_right_to_left_catalog() {
        let c = Catalog::new(
            [("Updated {when}".to_owned(), "به‌روز شد {when}".to_owned())],
            true,
        );
        assert_eq!(
            c.localize("Updated 3 GB", 0),
            "به‌روز شد \u{2068}3 GB\u{2069}"
        );
    }

    #[test]
    fn latin_runs_are_isolated_in_right_to_left_text() {
        assert_eq!(
            isolate_ltr_runs("برای کارت‌های 8 GB یا رم 16 GB"),
            "برای کارت‌های \u{2068}8 GB\u{2069} یا رم \u{2068}16 GB\u{2069}"
        );
        assert_eq!(isolate_ltr_runs("فقط متن فارسی."), "فقط متن فارسی.");
        assert_eq!(
            isolate_ltr_runs("قبل \u{2068}8 GB\u{2069} بعد"),
            "قبل \u{2068}8 GB\u{2069} بعد"
        );
        assert_eq!(isolate_ltr_runs("پوشش 50%"), "پوشش \u{2068}50%\u{2069}");
        assert_eq!(isolate_ltr_runs("پوشش 50%."), "پوشش \u{2068}50%\u{2069}.");
        assert_eq!(isolate_ltr_runs("8 GB،"), "\u{2068}8 GB\u{2069}،");
        assert_eq!(
            isolate_ltr_runs("https://example.com/?q=1"),
            "\u{2068}https://example.com/?q=1\u{2069}"
        );
        assert_eq!(
            isolate_ltr_runs("VICTORY_NAME=value"),
            "\u{2068}VICTORY_NAME=value\u{2069}"
        );
        assert_eq!(
            isolate_ltr_runs("ابزارهای C++"),
            "ابزارهای \u{2068}C++\u{2069}"
        );
        assert_eq!(
            isolate_ltr_runs("C# و C++"),
            "\u{2068}C#\u{2069} و \u{2068}C++\u{2069}"
        );
        assert_eq!(
            isolate_ltr_runs("مسیر C:\\Games\\"),
            "مسیر \u{2068}C:\\Games\\\u{2069}"
        );
    }

    #[test]
    fn placeholders_are_spelled_one_way() {
        assert_eq!(
            normalize("a {size:.1} b {} {} {name:?} {{x}}").unwrap(),
            "a {size} b {0} {1} {name} {{x}}"
        );
        assert!(pieces("open {brace").is_none());
    }

    // --- The messages in the code, and the packs kept in the repo ------------

    fn placeholders(text: &str) -> BTreeSet<String> {
        pieces(text)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|p| match p {
                Piece::Slot(name) => Some(name),
                Piece::Text(_) => None,
            })
            .collect()
    }

    #[test]
    fn every_message_can_be_translated() {
        let messages =
            crate::core::i18n::scan::marked_messages(Path::new(env!("CARGO_MANIFEST_DIR")))
                .unwrap();
        let mut problems = Vec::new();
        for (message, file) in &messages {
            let p = pieces(message).unwrap();
            if p.windows(2)
                .any(|w| matches!(w, [Piece::Slot(_), Piece::Slot(_)]))
            {
                problems.push(format!(
                    "{file}: two placeholders side by side in {message:?}"
                ));
            }
            if matches!(p.as_slice(), [Piece::Slot(_)]) {
                problems.push(format!(
                    "{file}: {message:?} is only a placeholder, not a message"
                ));
            }
        }
        // The list built into the launcher for templates is the same list.
        let built: Vec<String> =
            serde_json::from_str(crate::core::i18n::pack::ENGLISH_MESSAGES).unwrap();
        let scanned: Vec<&String> = messages.keys().filter(|m| !m.is_empty()).collect();
        assert_eq!(
            built.iter().collect::<Vec<_>>(),
            scanned,
            "rebuild: the message list is stale"
        );
        assert!(
            problems.is_empty(),
            "{} message problems:\n{}",
            problems.len(),
            problems.join("\n")
        );
    }

    /// The packs in the repo's `languages/` folder: each reads as a pack, and each translation
    /// it has keeps its English message's placeholders. Packs may leave messages out (they show
    /// in English) and may keep messages the code no longer has (they are never looked up).
    #[test]
    fn the_repo_s_language_packs_are_valid() {
        let messages =
            crate::core::i18n::scan::marked_messages(Path::new(env!("CARGO_MANIFEST_DIR")))
                .unwrap();
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../languages");
        let mut problems = Vec::new();
        let mut count = 0;
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            count += 1;
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let bytes = std::fs::read(&path).unwrap();
            let file: crate::core::i18n::pack::PackFile = match serde_json::from_slice(&bytes) {
                Ok(file) => file,
                Err(e) => {
                    problems.push(format!("{name}: {e}"));
                    continue;
                }
            };
            if let Err(e) = crate::core::i18n::pack::parse(&bytes) {
                problems.push(format!("{name}: {e}"));
            }
            if name != format!("{}.json", file.tag) {
                problems.push(format!("{name}: its tag is {:?}", file.tag));
            }
            for (english, translated) in &file.launcher {
                if messages.contains_key(english)
                    && placeholders(english) != placeholders(translated)
                {
                    problems.push(format!(
                        "{name}: {english:?} and {translated:?} have different placeholders"
                    ));
                }
            }
        }
        assert!(count > 0, "no packs in {}", folder.display());
        assert!(
            problems.is_empty(),
            "{} pack problems:\n{}",
            problems.len(),
            problems.join("\n")
        );
    }
}
