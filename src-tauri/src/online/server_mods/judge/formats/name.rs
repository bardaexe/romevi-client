// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The rules for asset names and paths, the same on the server (when a resource starts) and in
//! every game (before a file reaches the disk or the game). A name the game is given is only
//! ever a checked leaf name; the server's paths and `as` names are never joined to a folder.

use super::kind::{extension_of, Extension};
use super::limits::MAX_ASSET_NAME;

/// The extension whose names may also hold [`CLIP_DICTIONARY_MARK`]: the game names its
/// animation dictionaries with it (`your@dictionary`), and a streamed clip dictionary is
/// known by its file's name.
const CLIP_DICTIONARY_EXTENSION: &str = "zcd";

/// The character the game's animation dictionary names are made with, taken in a `.zcd` stem.
const CLIP_DICTIONARY_MARK: char = '@';

/// Names Windows keeps for devices, whatever their extension: never a file name.
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Why an asset's name, path or `as` is refused, in words for whoever wrote it.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NameProblem {
    #[error("`{0}` is longer than {MAX_ASSET_NAME} bytes")]
    NameTooLong(String),
    #[error("`{0}` must have exactly one dot, before its extension")]
    Dots(String),
    #[error("`{0}` has no name before its extension")]
    NoStem(String),
    #[error(
        "`{0}` contains `{1}`; asset names use ASCII letters, digits, `_`, `-` and one `.` only \
         (a clip dictionary, `.zcd`, may also use `@`)"
    )]
    Character(String, char),
    #[error("`{0}` is a name Windows keeps for a device; choose another")]
    Reserved(String),
    #[error(
        "`{0}` is not an asset file this place takes (code, scripts and unknown kinds never are)"
    )]
    Extension(String),
}

/// Check an asset's leaf name (`garage_shelf.zdr`); its allowed extension.
pub fn check_leaf(name: &str) -> Result<&'static Extension, NameProblem> {
    if name.len() > MAX_ASSET_NAME {
        return Err(NameProblem::NameTooLong(name.to_owned()));
    }
    let clip_dictionary = is_clip_dictionary(name);
    if let Some(bad) = name.chars().find(|c| {
        !(c.is_ascii_alphanumeric()
            || matches!(c, '.' | '_' | '-')
            || (clip_dictionary && *c == CLIP_DICTIONARY_MARK))
    }) {
        return Err(NameProblem::Character(name.to_owned(), bad));
    }
    if name.matches('.').count() != 1 {
        return Err(NameProblem::Dots(name.to_owned()));
    }
    let (stem, _) = name.split_once('.').unwrap_or((name, ""));
    if stem.is_empty() {
        return Err(NameProblem::NoStem(name.to_owned()));
    }
    if RESERVED.contains(&stem.to_ascii_lowercase().as_str()) {
        return Err(NameProblem::Reserved(name.to_owned()));
    }
    extension_of(name).ok_or_else(|| NameProblem::Extension(name.to_owned()))
}

/// Whether `name` ends in the clip dictionary's extension (any case).
fn is_clip_dictionary(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case(CLIP_DICTIONARY_EXTENSION))
}

#[cfg(test)]
mod tests {
    use super::super::kind::Kind;
    use super::{check_leaf, NameProblem};

    #[test]
    fn only_a_clip_dictionary_may_hold_the_at_sign() {
        assert_eq!(check_leaf("a@b@c.zcd").unwrap().kind, Kind::Animation);
        assert_eq!(
            check_leaf("Your@Dictionary.ZCD").unwrap().kind,
            Kind::Animation
        );
        assert!(!check_leaf("a@b@c.zcd").unwrap().registers);
        for name in ["a@b.ztd", "a@b.zdr", "a@b.ztyp"] {
            assert!(
                matches!(check_leaf(name), Err(NameProblem::Character(_, '@'))),
                "{name}"
            );
        }
        assert!(matches!(
            check_leaf("a b.zcd"),
            Err(NameProblem::Character(_, ' '))
        ));
    }
}
