// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text rules shared by every part of the launcher: a project's key and folder name (slug), a
//! branch a player may build, text cleaned for the window, launch arguments split as typed.

/// Launch arguments as the player typed them: split at spaces, "double quotes" keeping one together.
pub(crate) fn split_args(typed: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    for character in typed.chars() {
        match character {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

/// Whether `name` is a branch a player may build: letters, digits and `._/-`, in git's
/// rules for branch names (no `..`, no empty parts, no leading `-`), checked before git sees it.
/// The longest branch name a player may build, in bytes.
const MAX_BRANCH_LEN: usize = 200;

pub(crate) fn valid_branch(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_BRANCH_LEN
        && !name.starts_with(['-', '/'])
        && !name.ends_with(['/', '.'])
        && !name.ends_with(".lock")
        && !name.contains("..")
        && !name.contains("//")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._/-".contains(&byte))
}

pub(crate) fn project_key(repo: &str) -> String {
    if repo.contains("://") {
        repo.to_owned()
    } else {
        repo.to_ascii_lowercase()
    }
}

/// How many bytes of a git link's SHA-256 name its folder (`git-<hex>`).
const SLUG_HASH_BYTES: usize = 16;

pub(crate) fn slug(repo: &str) -> String {
    if repo.contains("://") {
        let hash = ring::digest::digest(&ring::digest::SHA256, repo.as_bytes());
        let hex: String = hash.as_ref()[..SLUG_HASH_BYTES]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        return format!("git-{hex}");
    }
    repo.replace('/', "_")
}

/// Text from other sites without the game's name: "the game" in its place.
pub(crate) fn clean_text(text: &str) -> String {
    let mut out = text.to_string();
    for pat in hidden(NAMES) {
        let pat = pat.as_str();
        for (from, to) in [
            (format!("{pat}'s"), "the game's".to_string()),
            (pat.to_string(), "the game".to_string()),
        ] {
            out = out.replace(&from, &to);
        }
    }
    out.replace(" PC port of the game", " PC port")
        .replace("the game PC", "the game on PC")
}

/// Words kept out of the source as text: the game's name in the ways other
/// sites write it, to replace or skip (`clean_text`, `names_the_game`), and
/// PortWatch's field name for scores. Each byte is XORed with [`NAMES_KEY`].
const NAMES: &[&[u8]] = &[
    &[
        29, 40, 59, 52, 62, 122, 14, 50, 63, 60, 46, 122, 27, 47, 46, 53, 122, 12, 19,
    ],
    &[
        29, 40, 59, 52, 62, 122, 14, 50, 63, 60, 46, 122, 27, 47, 46, 53, 122, 108,
    ],
    &[29, 14, 27, 122, 12, 19],
    &[29, 14, 27, 122, 108],
    &[29, 14, 27, 108],
    &[29, 14, 27, 12, 19],
    &[61, 46, 59, 108],
    &[61, 46, 59, 122, 108],
];

/// The byte [`NAMES`] is XORed with.
const NAMES_KEY: u8 = 0x5A;

fn hidden(words: &[&[u8]]) -> Vec<String> {
    words
        .iter()
        .map(|w| w.iter().map(|b| (b ^ NAMES_KEY) as char).collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_branch_must_be_a_plain_git_branch_name() {
        for good in [
            "dev",
            "main",
            "feat/auto-vram",
            "release-1.2",
            "v2026.11.27",
        ] {
            assert!(valid_branch(good), "{good}");
        }
        for bad in [
            "", "-x", "a..b", "a//b", "/a", "a/", "a.lock", "a b", "a;rm", "a$b", "x.", "é",
        ] {
            assert!(!valid_branch(bad), "{bad}");
        }
    }
}
