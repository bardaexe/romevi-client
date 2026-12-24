// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Builds already on this PC (Add a build › Find builds on this PC): a folder the player picks is
//! looked through two levels down for builds of the list's projects.
//!
//! - A git checkout matches by its `origin` remote: `https://github.com/owner/name.git`,
//!   `git@github.com:owner/name`, `https://git.gtahub.st/owner/name` and the list's `owner/name`
//!   or `host/owner/name` are the same project when host, owner and name agree (case aside).
//!   It is used where it is: a folder link in the install folder points at it (launcher.rs
//!   `adopt_checkout`), so Update pulls and builds there, and removing the build removes only the
//!   link.
//! - A folder without git (a maker's release, a source download with its build) matches by its
//!   name against the project's (`cool_fox-main` is `cool_fox`, `larp-v1.2.3` is `larp`), and
//!   only with a program inside. That is a guess, said so in the window; its program plays where
//!   it is (`local_exe`).
//!
//! Nothing here changes anything: the player confirms each match first.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// How a folder was matched to a project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum How {
    /// The checkout's `origin` is the project's repository.
    Remote,
    /// The folder's name is the project's: a guess.
    Name,
}

/// Why a match can't be added.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Skip {
    /// The project is installed in the launcher already.
    Installed,
    /// Another folder found is the same project (a remote match wins over a name).
    Duplicate,
}

/// A folder that is a build of a listed project.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Found {
    pub folder: String,
    pub repo: String,
    /// The project's name in the list.
    pub name: String,
    pub how: How,
    /// A git checkout (linked in place) rather than a folder with a program.
    pub checkout: bool,
    /// The program in it, when one is built.
    pub program: Option<String>,
    pub skip: Option<Skip>,
}

/// A listed project, as the matcher needs it.
pub(crate) struct Candidate<'a> {
    pub repo: &'a str,
    pub name: &'a str,
    /// Its copy on another git host (the list's `mirror`), a clone link.
    pub mirror: Option<&'a str>,
}

/// The programs VIctory and its forks are called, besides a project's own name.
const RUNTIMES: [&str; 4] = ["victory", "revictory", "vesper", "valhalla"];

/// Whether a program of this name is a runtime the launcher plays.
fn is_a_runtime(stem: &str) -> bool {
    RUNTIMES.contains(&stem) || crate::runtime::is_program_name(stem)
}

/// Folders never looked into for a program: build intermediates, git's own, packages.
const SKIP_DIRS: [&str; 8] = [
    ".git",
    "deps",
    "build",
    "incremental",
    ".fingerprint",
    "examples",
    "node_modules",
    "src",
];

/// `host/owner/name` in lower case for a remote or a list entry, or None when it isn't one.
/// A bare `owner/name` is GitHub's.
pub(crate) fn normalize_remote(url: &str) -> Option<String> {
    let mut address = url.trim().trim_start_matches("git+").to_owned();
    for scheme in ["https://", "http://", "ssh://", "git://"] {
        if let Some(rest) = address.strip_prefix(scheme) {
            address = rest.to_owned();
            break;
        }
    }
    // user@host:owner/name (scp form) and user@host/owner/name.
    if let Some((_, rest)) = address.split_once('@') {
        address = rest.to_owned();
    }
    if !address.contains('/') {
        return None;
    }
    if let Some((host, path)) = address.split_once(':') {
        if !host.contains('/') && !path.starts_with("//") {
            // host:port/owner/name keeps only the host; host:owner/name is the scp form.
            let path = match path.split_once('/') {
                Some((port, rest)) if port.bytes().all(|b| b.is_ascii_digit()) => rest,
                _ => path,
            };
            address = format!("{host}/{path}");
        }
    }
    let address = address.trim_end_matches('/');
    let address = address
        .strip_suffix(".git")
        .unwrap_or(address)
        .trim_end_matches('/');
    let parts: Vec<&str> = address.split('/').filter(|p| !p.is_empty()).collect();
    let full = match parts.as_slice() {
        [owner, name] if !owner.contains('.') => format!("github.com/{owner}/{name}"),
        [_, _, _, ..] => parts.join("/"),
        _ => return None,
    };
    Some(full.to_lowercase())
}

/// A folder's or project's name to compare: lower case, letters and digits only, without the
/// `-main`, `-master`, `-release`, `-dl` endings and a version (`-v1.2.3`, `_1.0`).
pub(crate) fn name_key(name: &str) -> String {
    let mut key = name.trim().to_lowercase();
    loop {
        let before = key.len();
        for end in [
            "-main", "-master", "-release", "-dl", "_main", "_master", "_release",
        ] {
            if let Some(rest) = key.strip_suffix(end) {
                key = rest.to_owned();
            }
        }
        // A version at the end: a separator, an optional `v`, then digits and dots.
        if let Some(at) = key.rfind(['-', '_', ' ']) {
            let tail = &key[at + 1..];
            let digits = tail.strip_prefix('v').unwrap_or(tail);
            if !digits.is_empty()
                && digits.starts_with(|c: char| c.is_ascii_digit())
                && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
            {
                key.truncate(at);
            }
        }
        if key.len() == before {
            break;
        }
    }
    key.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// The project whose repository (or mirror) `remote` is.
pub(crate) fn match_remote<'a>(
    remote: &str,
    list: &'a [Candidate<'a>],
) -> Option<&'a Candidate<'a>> {
    let remote = normalize_remote(remote)?;
    list.iter().find(|candidate| {
        normalize_remote(candidate.repo).as_deref() == Some(remote.as_str())
            || candidate.mirror.and_then(normalize_remote).as_deref() == Some(remote.as_str())
    })
}

/// The shortest name key matched by name: shorter ones match too much.
const MIN_NAME_KEY_LEN: usize = 3;

/// The first project (the list's order is its rank) whose repository name or listed name is the
/// folder's.
pub(crate) fn match_name<'a>(folder: &str, list: &'a [Candidate<'a>]) -> Option<&'a Candidate<'a>> {
    let key = name_key(folder);
    if key.len() < MIN_NAME_KEY_LEN {
        return None;
    }
    list.iter().find(|candidate| {
        let repo_name = candidate
            .repo
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or(candidate.repo);
        name_key(repo_name) == key || name_key(candidate.name) == key
    })
}

/// The `origin` remote of the checkout at `dir`, read from its `.git/config`.
pub(crate) fn origin_remote(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(".git").join("config")).ok()?;
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line.replace(' ', "") == "[remote\"origin\"]";
            continue;
        }
        if inside {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim() == "url" {
                    return Some(value.trim().to_owned());
                }
            }
        }
    }
    None
}

/// The program in `dir` (up to four levels down, build intermediates left out) named after the
/// project or a runtime; `prefer` (the project's own name) first. None without one.
pub(crate) fn find_program(dir: &Path, prefer: &str) -> Option<PathBuf> {
    let mut found: Vec<(usize, usize, PathBuf)> = Vec::new();
    let own = name_key(prefer);
    walk(dir, 0, &mut |path, depth| {
        let stem = path.file_stem()?.to_string_lossy().to_lowercase();
        // A Windows program (also played through Proton elsewhere), or on macOS and Linux one
        // without an extension: never `larp.pdb` or `larp.d` beside it.
        let windows_exe = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        if !windows_exe && (cfg!(windows) || path.extension().is_some()) {
            return None;
        }
        let rank = if !own.is_empty() && name_key(&stem) == own {
            0
        } else if is_a_runtime(&stem) {
            1
        } else {
            return None;
        };
        found.push((rank, depth, path.to_owned()));
        None::<()>
    });
    found.sort();
    found.into_iter().next().map(|(_, _, path)| path)
}

/// How many folders down a build's folder is walked for its program.
const MAX_WALK_DEPTH: usize = 4;

fn walk(dir: &Path, depth: usize, on_file: &mut dyn FnMut(&Path, usize) -> Option<()>) {
    if depth > MAX_WALK_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if !SKIP_DIRS.contains(&name.as_str()) {
                walk(&path, depth + 1, on_file);
            }
        } else if kind.is_file() {
            on_file(&path, depth);
        }
    }
}

/// The folders to look at: `root`, its folders and theirs (hidden ones left out).
fn folders(root: &Path) -> Vec<PathBuf> {
    let children = |dir: &Path| -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .map(|e| e.path())
            .collect();
        out.sort();
        out
    };
    let mut out = vec![root.to_owned()];
    for child in children(root) {
        out.push(child.clone());
        out.extend(children(&child));
    }
    out
}

/// What `folder` is, if it is a build of a listed project.
pub(crate) fn identify(folder: &Path, list: &[Candidate]) -> Option<Found> {
    let name = folder.file_name()?.to_string_lossy().into_owned();
    if folder.join(".git").exists() {
        // A checkout of something else (a fork the list doesn't carry) is never guessed by name.
        let candidate = match_remote(&origin_remote(folder)?, list)?;
        let own = candidate.repo.rsplit('/').next().unwrap_or(candidate.repo);
        return Some(Found {
            folder: folder.display().to_string(),
            repo: candidate.repo.to_owned(),
            name: candidate.name.to_owned(),
            how: How::Remote,
            checkout: true,
            program: find_program(folder, own).map(|p| p.display().to_string()),
            skip: None,
        });
    }
    let candidate = match_name(&name, list)?;
    let own = candidate.repo.rsplit('/').next().unwrap_or(candidate.repo);
    let program = find_program(folder, own)?;
    Some(Found {
        folder: folder.display().to_string(),
        repo: candidate.repo.to_owned(),
        name: candidate.name.to_owned(),
        how: How::Name,
        checkout: false,
        program: Some(program.display().to_string()),
        skip: None,
    })
}

/// The builds under `root`, two levels down; inside a match nothing more is looked for.
/// `installed` says whether a project is installed in the launcher already.
pub(crate) fn scan(
    root: &Path,
    list: &[Candidate],
    installed: &dyn Fn(&str) -> bool,
) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    let mut claimed: Vec<PathBuf> = Vec::new();
    for folder in folders(root) {
        if claimed.iter().any(|c| folder.starts_with(c)) {
            continue;
        }
        if let Some(found) = identify(&folder, list) {
            claimed.push(folder);
            out.push(found);
        }
    }
    // One per project: a checkout found by its remote first, then the first in the folder.
    out.sort_by_key(|f| f.how != How::Remote);
    let mut seen: Vec<String> = Vec::new();
    for found in &mut out {
        let key = found.repo.to_lowercase();
        found.skip = if installed(&found.repo) {
            Some(Skip::Installed)
        } else if seen.contains(&key) {
            Some(Skip::Duplicate)
        } else {
            None
        };
        seen.push(key);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Vec<Candidate<'static>> {
        vec![
            Candidate {
                repo: "https://git.gtahub.st/recklessfish/CNF-Larp",
                name: "CNF",
                mirror: None,
            },
            Candidate {
                repo: "larpcity/larp",
                name: "larpcity",
                mirror: None,
            },
            Candidate {
                repo: "https://git.larpcity.xyz/larpcity/larp",
                name: "lab-cnf",
                mirror: None,
            },
            Candidate {
                repo: "DoubleGhosty/cool_fox",
                name: "cgbj",
                mirror: None,
            },
            Candidate {
                repo: "skuza-oss/vodka",
                name: "vodka",
                mirror: None,
            },
            Candidate {
                repo: "Gone/VIctory-Fork",
                name: "Fork",
                mirror: Some("https://git.gtahub.st/mirror/VIctory-Fork.git"),
            },
        ]
    }

    #[test]
    fn remotes_are_the_same_project_however_they_are_written() {
        let normalized = |remote| normalize_remote(remote);
        assert_eq!(
            normalized("larpcity/larp").as_deref(),
            Some("github.com/larpcity/larp")
        );
        for same in [
            "https://github.com/LarpCity/larp.git",
            "https://github.com/larpcity/larp/",
            "git@github.com:larpcity/larp.git",
            "ssh://git@github.com/larpcity/larp",
            "http://github.com/larpcity/larp",
            "git+https://github.com/larpcity/larp.git",
        ] {
            assert_eq!(
                normalized(same).as_deref(),
                Some("github.com/larpcity/larp"),
                "{same}"
            );
        }
        assert_eq!(
            normalized("https://git.gtahub.st/recklessfish/CNF-Larp").as_deref(),
            Some("git.gtahub.st/recklessfish/cnf-larp")
        );
        assert_eq!(
            normalized("ssh://git@host:2222/o/p.git").as_deref(),
            Some("host/o/p")
        );
        assert_eq!(normalized("not a remote"), None);
        assert_eq!(normalized("C:\\\\repos\\\\larp"), None);

        let candidates = list();
        let name = |r: &str| match_remote(r, &candidates).map(|c| c.name);
        assert_eq!(
            name("https://git.gtahub.st/recklessfish/CNF-Larp.git"),
            Some("CNF")
        );
        assert_eq!(name("git@github.com:LARPCITY/larp.git"), Some("larpcity"));
        // Same owner and name on another host is another project.
        assert_eq!(
            name("https://git.larpcity.xyz/larpcity/larp"),
            Some("lab-cnf")
        );
        assert_eq!(name("https://gitlab.com/larpcity/larp"), None);
        // A taken-down repo's mirror is it too.
        assert_eq!(
            name("https://git.gtahub.st/mirror/victory-fork"),
            Some("Fork")
        );
    }

    #[test]
    fn folder_names_lose_their_branch_release_and_version_endings() {
        assert_eq!(name_key("cool_fox-main"), "coolfox");
        assert_eq!(name_key("larp-v1.2.3"), "larp");
        assert_eq!(name_key("CNF-Larp-release"), "cnflarp");
        assert_eq!(name_key("vodka-dl"), "vodka");
        assert_eq!(name_key("larp_1.0-master"), "larp");
        assert_eq!(name_key("GTA6 Build"), "gta6build");
        let candidates = list();
        let name = |f: &str| match_name(f, &candidates).map(|c| c.name);
        assert_eq!(name("cool_fox-main"), Some("cgbj"));
        assert_eq!(name("vodka"), Some("vodka"));
        assert_eq!(name("CNF-Larp-release"), Some("CNF"));
        // Several projects called larp: the list's first (its best ranked).
        assert_eq!(name("larp-v1.2.3"), Some("larpcity"));
        assert_eq!(name("GTA6 exe"), None);
        assert_eq!(name("BuildInstall"), None);
        assert_eq!(name("v1"), None);
    }

    /// Looks through a real folder (read only, nothing taken in):
    /// `VIL_FIND_DIR=D:\\Downloads cargo test scan_a_real_folder -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn scan_a_real_folder() {
        let Some(dir) = std::env::var_os("VIL_FIND_DIR") else {
            return;
        };
        for found in scan(Path::new(&dir), &list(), &|_| false) {
            println!(
                "{:?} {} -> {} ({:?}, checkout {}, skip {:?}) program {:?}",
                found.how,
                found.folder,
                found.name,
                found.repo,
                found.checkout,
                found.skip,
                found.program
            );
        }
    }

    #[test]
    fn a_scan_finds_checkouts_by_remote_and_releases_by_name_with_a_program() {
        let root = std::env::temp_dir().join(format!("romevi-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let exe = crate::platform::exe_name;
        let file = |rel: &str, text: &str| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            crate::platform::make_executable(&path);
        };
        // A checkout of CNF with its build, and the maker's release of it beside.
        file("CNF-Larp/.git/config", "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = https://git.gtahub.st/recklessfish/CNF-Larp\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n");
        file(&format!("CNF-Larp/target/release/{}", exe("larp")), "MZ");
        file(
            &format!("CNF-Larp/target/release/deps/{}", exe("larp")),
            "MZ",
        );
        file("CNF-Larp/target/release/larp.pdb", "symbols");
        file("CNF-Larp/target/release/larp.d", "deps");
        file(&format!("CNF-Larp-release/bin/{}", exe("larp")), "MZ");
        // vodka's release: its own program before its launcher.
        file(&format!("vodka/{}", exe("vodka-launcher")), "MZ");
        file(&format!("vodka/{}", exe("vodka")), "MZ");
        // A larp release two levels down, a folder with no program, and a checkout of a fork.
        file(&format!("old/larp-v1.2.3/Larp/bin/{}", exe("larp")), "MZ");
        file("vodka-dl/readme.txt", "nothing built");
        file(
            "Fork/.git/config",
            "[remote \"origin\"]\n\turl = https://github.com/someone/larp.git\n",
        );
        file(&format!("Fork/target/release/{}", exe("larp")), "MZ");

        let candidates = list();
        let found = scan(&root, &candidates, &|repo| repo == "skuza-oss/vodka");
        let line = |found: &Found| {
            let folder = Path::new(&found.folder)
                .strip_prefix(&root)
                .unwrap()
                .display()
                .to_string()
                .replace('\\', "/");
            (
                folder,
                found.name.clone(),
                found.how,
                found.checkout,
                found.skip,
            )
        };
        let lines: Vec<_> = found.iter().map(line).collect();
        assert_eq!(
            lines,
            vec![
                ("CNF-Larp".into(), "CNF".into(), How::Remote, true, None),
                (
                    "CNF-Larp-release".into(),
                    "CNF".into(),
                    How::Name,
                    false,
                    Some(Skip::Duplicate)
                ),
                (
                    "old/larp-v1.2.3".into(),
                    "larpcity".into(),
                    How::Name,
                    false,
                    None
                ),
                (
                    "vodka".into(),
                    "vodka".into(),
                    How::Name,
                    false,
                    Some(Skip::Installed)
                ),
            ]
        );
        let program = |i: usize| found[i].program.clone().unwrap().replace('\\', "/");
        assert!(program(0).ends_with(&format!("CNF-Larp/target/release/{}", exe("larp"))));
        assert!(program(3).ends_with(&format!("vodka/{}", exe("vodka"))));
        let _ = std::fs::remove_dir_all(&root);
    }
}
