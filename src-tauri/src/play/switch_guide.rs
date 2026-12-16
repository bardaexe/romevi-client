// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! A build's own list of launch switches, read from its folder: KLBF Lab ships one as
//! `docs/klbf/launch-options.json` (PastiiJay/klbf-lab, GPL-3.0), each switch with its values,
//! default, category, what it does, what to expect and how risky it is. Launch options shows
//! what the switches the player typed do, and lets them add one from the list.
//!
//! The file is the build's text, shown as it is (English); nothing in it is run. A switch the
//! launcher would not pass on (see [`crate::play::script_preset::is_switch_name`]) is left out.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Where a build keeps the list, from its root, in the order looked at.
const PLACES: &[&str] = &[
    "docs/klbf/launch-options.json",
    "docs/launch-options.json",
    "launch-options.json",
];

/// A larger file is not read, in bytes (4 MiB): KLBF Lab's, with 563 switches, is about 300 KB.
const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// Longest text kept from one field, in bytes.
const MAX_FIELD: usize = 2000;

/// At or below this much video memory, the small-card switches are suggested.
const SMALL_CARD_GB: f64 = 8.5;

/// What KLBF Lab suggests for 6 and 8 GB cards (its 8 GB VRAM safe mode, and the lighter
/// textures of its missions revision 51), as `NAME`, `value`.
const SMALL_CARD: &[(&str, &str)] = &[("KLBF_8GB_SAFE", "1"), ("VICTORY_TEXTURE_MIP_DROP", "1")];

/// One switch as the build describes it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Switch {
    pub name: String,
    pub values: String,
    pub default: String,
    pub category: String,
    pub summary: String,
    pub expect: String,
    /// `safe`, `experimental` or `debug only` in KLBF Lab's list.
    pub risk: String,
}

/// A switch suggested for this PC, with the value to add.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Suggestion {
    pub name: String,
    pub value: String,
}

/// What the window shows: the build's list and the switches suggested for this PC.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Guide {
    pub switches: Vec<Switch>,
    pub suggested: Vec<Suggestion>,
}

/// The guide for a build whose files are in `roots` (its source, then its installed files), or
/// `None` when none of them has a list.
pub fn for_build(roots: &[PathBuf], vram_gb: Option<f64>) -> Option<Guide> {
    let switches = roots
        .iter()
        .find_map(|root| find(root).and_then(|file| read(&file)))?;
    let suggested = suggested(&switches, vram_gb);
    Some(Guide {
        switches,
        suggested,
    })
}

/// The list file under `root`, also one folder down (a release zip with a `KLBF Lab` folder).
fn find(root: &Path) -> Option<PathBuf> {
    let direct = |dir: &Path| {
        PLACES
            .iter()
            .map(|place| dir.join(place))
            .find(|path| path.is_file())
    };
    direct(root).or_else(|| {
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(root)
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        dirs.sort();
        dirs.iter().find_map(|dir| direct(dir))
    })
}

/// The switches in a list file, sorted by name; `None` when it cannot be read as one.
fn read(file: &Path) -> Option<Vec<Switch>> {
    if std::fs::metadata(file).ok()?.len() > MAX_BYTES {
        return None;
    }
    parse(&std::fs::read_to_string(file).ok()?)
}

fn parse(text: &str) -> Option<Vec<Switch>> {
    let raw: Vec<serde_json::Value> = serde_json::from_str(text).ok()?;
    let mut switches: Vec<Switch> = raw
        .into_iter()
        .filter_map(|value| serde_json::from_value::<Switch>(value).ok())
        .filter(|switch| crate::play::script_preset::is_switch_name(&switch.name))
        .map(|mut switch| {
            for field in [
                &mut switch.values,
                &mut switch.default,
                &mut switch.category,
                &mut switch.summary,
                &mut switch.expect,
                &mut switch.risk,
            ] {
                if field.len() > MAX_FIELD {
                    let mut end = MAX_FIELD;
                    while !field.is_char_boundary(end) {
                        end -= 1;
                    }
                    field.truncate(end);
                }
            }
            switch
        })
        .collect();
    switches.sort_by(|left, right| left.name.cmp(&right.name));
    switches.dedup_by(|later, kept| later.name == kept.name);
    (!switches.is_empty()).then_some(switches)
}

/// The small-card switches this build lists, for a card with 8 GB of video memory or less.
fn suggested(switches: &[Switch], vram_gb: Option<f64>) -> Vec<Suggestion> {
    if !vram_gb.is_some_and(|vram| vram <= SMALL_CARD_GB) {
        return Vec::new();
    }
    SMALL_CARD
        .iter()
        .filter(|(name, _)| switches.iter().any(|switch| switch.name == *name))
        .map(|(name, value)| Suggestion {
            name: name.to_string(),
            value: value.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"[
      {"name":"KLBF_8GB_SAFE","values":"0|1","default":"0","category":"Memory","summary":"Stops texture uploads earlier.","expect":"Fewer crashes.","risk":"experimental","launcher":"x"},
      {"name":"VICTORY_TEXTURE_MIP_DROP","values":"0..3","default":"0","category":"Memory","summary":"Lighter textures.","risk":"experimental"},
      {"name":"KLBF_LAUNCHER","summary":"never"},
      {"name":"PATH","summary":"never"},
      {"name":"KLBF_FPS_CAP","values":"fps","default":"unset","category":"Performance","summary":"Caps the frame rate.","risk":"safe"},
      "not a switch",
      {"name":"KLBF_FPS_CAP","summary":"twice"}
    ]"#;

    #[test]
    fn reads_the_switches_the_launcher_passes_on_sorted_once_each() {
        let list = parse(LIST).unwrap();
        let names: Vec<&str> = list.iter().map(|switch| switch.name.as_str()).collect();
        assert_eq!(
            names,
            ["KLBF_8GB_SAFE", "KLBF_FPS_CAP", "VICTORY_TEXTURE_MIP_DROP"]
        );
        assert_eq!(list[1].summary, "Caps the frame rate.");
        assert_eq!(list[2].expect, "");
        assert!(parse("{}").is_none());
        assert!(parse("[]").is_none());
    }

    #[test]
    fn suggests_the_small_card_switches_the_build_lists_only_for_8_gb_or_less() {
        let list = parse(LIST).unwrap();
        let names = |vram_gb| {
            suggested(&list, vram_gb)
                .into_iter()
                .map(|suggestion| suggestion.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(Some(8.0)),
            ["KLBF_8GB_SAFE", "VICTORY_TEXTURE_MIP_DROP"]
        );
        assert!(names(Some(12.0)).is_empty());
        assert!(names(None).is_empty());
        let only_cap: Vec<Switch> = list
            .into_iter()
            .filter(|switch| switch.name == "KLBF_FPS_CAP")
            .collect();
        assert!(suggested(&only_cap, Some(6.0)).is_empty());
    }

    #[test]
    fn finds_the_list_in_the_build_or_one_folder_down() {
        let dir = std::env::temp_dir().join(format!("vil-switch-guide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let nested = dir.join("KLBF Lab").join("docs").join("klbf");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("launch-options.json"), LIST).unwrap();
        let guide = for_build(&[dir.join("missing"), dir.clone()], Some(8.0)).unwrap();
        assert_eq!(guide.switches.len(), 3);
        assert_eq!(guide.suggested.len(), 2);
        assert!(for_build(&[dir.join("missing")], None).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
