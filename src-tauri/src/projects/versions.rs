// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! The versions of a project the player can install from the Changes tab: recent commits on
//! the branch it is built from (with their tags), or, for a project installed from its GitHub
//! release, its releases that have a download for this PC. Install this version builds the
//! picked commit through the normal install (the build it replaces is kept by previous.rs, so
//! Restore swaps back), or installs the picked release through the normal release path.
//!
//! Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), launcher/src/core/RunnerUpdate.cpp
//! (the version list: commits named by their tags, or releases with an asset for this PC).
//!
//! The list is read only when the player asks for it, and kept 15 minutes (GitHub's rate limit,
//! see github.rs). The window names a version only by an id from the last list it was given;
//! [`listed`] checks that before anything is installed.

use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Commits and tags read per list.
const COMMITS: usize = 20;
/// Tags read per list.
const TAGS: usize = 30;
/// Releases read per list.
const RELEASES: usize = 20;
/// Tags that are not among the recent commits, listed after them.
const OLDER_TAGS: usize = 10;
/// How long an answer is kept.
const KEPT: Duration = Duration::from_secs(15 * 60);
/// The most lists kept; past it, new ones are refused as a rate limit.
const MAX_CACHED: usize = 32;
/// The largest GitHub API answer read, in bytes.
const MAX_API_BYTES: u64 = 4 * 1024 * 1024;
/// The most numbers of a tag compared when tags are ordered.
const MAX_TAG_NUMBERS: usize = 8;
/// A commit's SHA-1 and SHA-256, written as hex, in characters.
const SHA1_HEX_LEN: usize = 40;
const SHA256_HEX_LEN: usize = 64;
/// HTTP statuses GitHub answers with: 403 Forbidden and 429 Too Many Requests (a rate limit),
/// 404 Not Found and 451 Unavailable For Legal Reasons (taken down).
const HTTP_FORBIDDEN: u16 = 403;
const HTTP_TOO_MANY_REQUESTS: u16 = 429;
const HTTP_NOT_FOUND: u16 = 404;
const HTTP_LEGAL_REASONS: u16 = 451;

/// Where a project's versions come from; resolved by the launcher, never by the window.
#[derive(Clone, Debug)]
pub(crate) struct Source {
    /// `owner/name` on GitHub; None for other hosts and mirrors (asked with `git ls-remote`).
    pub github: Option<String>,
    pub branch: Option<String>,
    pub clone_url: String,
    /// Installed from its release: its releases are listed, for this PC.
    pub releases: Option<crate::build::release::Pc>,
}

impl Source {
    fn key(&self) -> String {
        format!(
            "{:?}|{:?}|{}|{:?}",
            self.github, self.branch, self.clone_url, self.releases
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Version {
    /// What Install this version is given: `commit:<sha>`, `tag:<name>` or `release:<tag>`.
    pub id: String,
    /// The full commit, when known.
    pub commit: Option<String>,
    pub tag: Option<String>,
    /// The commit's first line or the release's name; empty when not known.
    pub title: String,
    /// ISO 8601, when known.
    pub date: Option<String>,
    pub prerelease: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Versions {
    /// "commits" (built from source) or "releases" (installed from a release).
    pub kind: &'static str,
    pub versions: Vec<Version>,
}

/// A version picked to install.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Wanted {
    Commit(String),
    Tag(String),
    Release(String),
}

impl Wanted {
    /// Reads an id; None for anything a list would not hold.
    pub(crate) fn parse(id: &str) -> Option<Wanted> {
        let (kind, value) = id.split_once(':')?;
        match kind {
            "commit" if is_sha(value) => Some(Wanted::Commit(value.to_ascii_lowercase())),
            "tag" if crate::core::text::valid_branch(value) => Some(Wanted::Tag(value.to_owned())),
            "release" if crate::core::text::valid_branch(value) => {
                Some(Wanted::Release(value.to_owned()))
            }
            _ => None,
        }
    }
}

fn is_sha(text: &str) -> bool {
    matches!(text.len(), SHA1_HEX_LEN | SHA256_HEX_LEN)
        && text.bytes().all(|b| b.is_ascii_hexdigit())
}

type Cached = (Instant, Result<Versions, String>);

fn cache() -> &'static Mutex<HashMap<String, Cached>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Cached>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// The ids of the last list each source answered, for [`listed`]; kept past the cache's time.
fn shown() -> &'static Mutex<HashMap<String, Vec<String>>> {
    static SHOWN: OnceLock<Mutex<HashMap<String, Vec<String>>>> = OnceLock::new();
    SHOWN.get_or_init(Default::default)
}

/// The versions of `source`. Errors are words the window translates: `rateLimit`,
/// `unavailable`, `error`.
pub(crate) fn get(source: &Source) -> Result<Versions, String> {
    let key = source.key();
    {
        let mut cache = cache().lock().unwrap();
        cache.retain(|_, (at, _)| at.elapsed() < KEPT);
        if let Some((_, result)) = cache.get(&key) {
            return result.clone();
        }
        if cache.len() >= MAX_CACHED {
            return Err("rateLimit".into());
        }
    }
    let result = fetch(source);
    if let Ok(list) = &result {
        let ids = list.versions.iter().map(|v| v.id.clone()).collect();
        shown().lock().unwrap().insert(key.clone(), ids);
    }
    cache()
        .lock()
        .unwrap()
        .insert(key, (Instant::now(), result.clone()));
    result
}

/// Whether `id` was in the last list shown for `source`.
pub(crate) fn listed(source: &Source, id: &str) -> bool {
    shown()
        .lock()
        .unwrap()
        .get(&source.key())
        .is_some_and(|ids| ids.iter().any(|listed| listed == id))
}

fn fetch(source: &Source) -> Result<Versions, String> {
    match (&source.github, source.releases) {
        (Some(repo), Some(pc)) => {
            let url = format!("https://api.github.com/repos/{repo}/releases?per_page={RELEASES}");
            let body = api(&url)?;
            Ok(Versions {
                kind: "releases",
                versions: parse_releases(&body, &pc)?,
            })
        }
        (None, Some(_)) => Err("unavailable".into()),
        (Some(repo), None) => {
            let branch = source
                .branch
                .as_deref()
                .map(|b| format!("&sha={b}"))
                .unwrap_or_default();
            let commits = api(&format!(
                "https://api.github.com/repos/{repo}/commits?per_page={COMMITS}{branch}"
            ))?;
            // The tags only name commits: without them the list is still whole.
            let tags = api(&format!(
                "https://api.github.com/repos/{repo}/tags?per_page={TAGS}"
            ))
            .unwrap_or_else(|_| b"[]".to_vec());
            Ok(Versions {
                kind: "commits",
                versions: parse_commits(&commits, &tags)?,
            })
        }
        (None, None) => Ok(Versions {
            kind: "commits",
            versions: parse_ls_remote(&ls_remote(source)?, source.branch.as_deref()),
        }),
    }
}

fn api(url: &str) -> Result<Vec<u8>, String> {
    use crate::net::github::Error;
    crate::net::github::get(url, MAX_API_BYTES).map_err(|error| {
        match error {
            Error::Limited(_) | Error::Status(HTTP_FORBIDDEN | HTTP_TOO_MANY_REQUESTS) => {
                "rateLimit"
            }
            Error::Status(HTTP_NOT_FOUND | HTTP_LEGAL_REASONS) | Error::TooLarge => "unavailable",
            _ => "error",
        }
        .to_owned()
    })
}

/// `git ls-remote` of the branch's head and the tags, for a project on another host.
fn ls_remote(source: &Source) -> Result<String, String> {
    let head = match &source.branch {
        Some(branch) if crate::core::text::valid_branch(branch) => format!("refs/heads/{branch}"),
        _ => "HEAD".to_owned(),
    };
    let mut command = crate::build::tools::git();
    command
        .args(["ls-remote", "--"])
        .arg(&source.clone_url)
        .arg(head)
        .arg("refs/tags/*")
        .env("GIT_TERMINAL_PROMPT", "0");
    crate::platform::hide_window(&mut command);
    let out = command.output().map_err(|_| "error".to_owned())?;
    if !out.status.success() {
        return Err("unavailable".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The branch's head first, then the tags, newest version first.
fn parse_ls_remote(text: &str, branch: Option<&str>) -> Vec<Version> {
    let head_ref = branch.map_or("HEAD".to_owned(), |b| format!("refs/heads/{b}"));
    let mut head = None;
    let mut tags: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let Some((sha, name)) = line.split_once('\t') else {
            continue;
        };
        let (sha, name) = (sha.trim(), name.trim());
        if !is_sha(sha) {
            continue;
        }
        if name == head_ref {
            head = Some(sha.to_ascii_lowercase());
        } else if let Some(tag) = name.strip_prefix("refs/tags/") {
            // An annotated tag is listed twice; its `^{}` line is the commit.
            let (tag, peeled) = match tag.strip_suffix("^{}") {
                Some(tag) => (tag, true),
                None => (tag, false),
            };
            if !crate::core::text::valid_branch(tag) {
                continue;
            }
            match tags.iter_mut().find(|(name, _)| name == tag) {
                Some(entry) if peeled => entry.1 = sha.to_ascii_lowercase(),
                Some(_) => {}
                None => tags.push((tag.to_owned(), sha.to_ascii_lowercase())),
            }
        }
    }
    tags.sort_by(|a, b| newer_first(&a.0, &b.0));
    let mut out: Vec<Version> = head
        .map(|sha| Version {
            id: format!("commit:{sha}"),
            tag: tags.iter().find(|(_, c)| *c == sha).map(|(t, _)| t.clone()),
            commit: Some(sha),
            title: String::new(),
            date: None,
            prerelease: false,
        })
        .into_iter()
        .collect();
    for (tag, sha) in tags {
        if out
            .iter()
            .any(|v| v.commit.as_deref() == Some(sha.as_str()))
        {
            continue;
        }
        out.push(Version {
            id: format!("tag:{tag}"),
            commit: Some(sha),
            tag: Some(tag),
            title: String::new(),
            date: None,
            prerelease: false,
        });
        if out.len() > COMMITS {
            break;
        }
    }
    out
}

/// The numbers in a tag (`v1.2.10` is 1, 2, 10), for ordering tags newest first.
fn numbers(tag: &str) -> Vec<u64> {
    tag.split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .take(MAX_TAG_NUMBERS)
        .filter_map(|part| part.parse().ok())
        .collect()
}

fn newer_first(first: &str, second: &str) -> std::cmp::Ordering {
    let (first_numbers, second_numbers) = (numbers(first), numbers(second));
    // Tags without a number go last.
    second_numbers
        .is_empty()
        .cmp(&first_numbers.is_empty())
        .reverse()
        .then_with(|| second_numbers.cmp(&first_numbers))
        .then_with(|| first.cmp(second))
}

/// GitHub's commits (newest first), named by the tags that point at them; tags on older
/// commits follow.
fn parse_commits(commits: &[u8], tags: &[u8]) -> Result<Vec<Version>, String> {
    let commits: serde_json::Value = serde_json::from_slice(commits).map_err(|_| "error")?;
    let tags: serde_json::Value = serde_json::from_slice(tags).unwrap_or_default();
    let tags: Vec<(String, String)> = tags
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tag| {
            let name = tag["name"].as_str()?.trim();
            let sha = tag["commit"]["sha"].as_str()?;
            (crate::core::text::valid_branch(name) && is_sha(sha))
                .then(|| (name.to_owned(), sha.to_ascii_lowercase()))
        })
        .collect();
    let mut out: Vec<Version> = commits
        .as_array()
        .ok_or("error")?
        .iter()
        .filter_map(|commit| {
            let sha = commit["sha"]
                .as_str()
                .filter(|s| is_sha(s))?
                .to_ascii_lowercase();
            let message = commit["commit"]["message"].as_str().unwrap_or("");
            let date = commit["commit"]["committer"]["date"]
                .as_str()
                .or_else(|| commit["commit"]["author"]["date"].as_str())
                .map(str::to_owned);
            Some(Version {
                id: format!("commit:{sha}"),
                tag: tags.iter().find(|(_, t)| *t == sha).map(|(n, _)| n.clone()),
                commit: Some(sha),
                title: message.lines().next().unwrap_or("").trim().to_owned(),
                date,
                prerelease: false,
            })
        })
        .take(COMMITS)
        .collect();
    let mut older = 0;
    for (name, sha) in &tags {
        if older == OLDER_TAGS {
            break;
        }
        if out
            .iter()
            .any(|v| v.commit.as_deref() == Some(sha.as_str()))
        {
            continue;
        }
        out.push(Version {
            id: format!("tag:{name}"),
            commit: Some(sha.clone()),
            tag: Some(name.clone()),
            title: String::new(),
            date: None,
            prerelease: false,
        });
        older += 1;
    }
    Ok(out)
}

/// GitHub's releases (newest first) that are not drafts and have a download for `pc`.
fn parse_releases(body: &[u8], pc: &crate::build::release::Pc) -> Result<Vec<Version>, String> {
    let json: serde_json::Value = serde_json::from_slice(body).map_err(|_| "error")?;
    Ok(json
        .as_array()
        .ok_or("error")?
        .iter()
        .filter(|r| r["draft"] != true)
        .filter_map(|entry| {
            let release = crate::build::release::parse(&serde_json::to_vec(entry).ok()?).ok()?;
            crate::build::release::choose(&release.assets, pc)?;
            if !crate::core::text::valid_branch(&release.tag) {
                return None;
            }
            let name = entry["name"].as_str().unwrap_or("").trim();
            Some(Version {
                id: format!("release:{}", release.tag),
                commit: None,
                title: if name == release.tag {
                    String::new()
                } else {
                    name.to_owned()
                },
                tag: Some(release.tag),
                date: entry["published_at"].as_str().map(str::to_owned),
                prerelease: entry["prerelease"] == true,
            })
        })
        .collect())
}

// --- The version an install is asked for -------------------------------------------------

fn pins() -> &'static Mutex<HashMap<String, Wanted>> {
    static PINS: OnceLock<Mutex<HashMap<String, Wanted>>> = OnceLock::new();
    PINS.get_or_init(Default::default)
}

/// The next install of `repo` takes `wanted` instead of the newest version.
pub(crate) fn pin(repo: &str, wanted: Wanted) {
    pins().lock().unwrap().insert(repo.to_owned(), wanted);
}

pub(crate) fn unpin(repo: &str) {
    pins().lock().unwrap().remove(repo);
}

fn pinned(repo: &str) -> Option<Wanted> {
    pins().lock().unwrap().get(repo).cloned()
}

/// Held by an install for its whole run: the pin ends with it, whatever way it ends.
pub(crate) struct Held(String);

impl Drop for Held {
    fn drop(&mut self) {
        unpin(&self.0);
    }
}

pub(crate) fn hold(repo: &str) -> Held {
    Held(repo.to_owned())
}

/// What `git fetch` takes for the picked commit or tag; None: the branch's newest.
pub(crate) fn refspec(repo: &str) -> Option<String> {
    match pinned(repo)? {
        Wanted::Commit(sha) => Some(sha),
        Wanted::Tag(tag) => Some(format!("refs/tags/{tag}")),
        Wanted::Release(_) => None,
    }
}

/// The release to install for `repo` (`github` is its `owner/name`): the picked one, else the
/// latest as [`crate::build::release::latest`] finds it.
pub(crate) fn release_wanted(
    repo: &str,
    github: &str,
) -> Result<Option<crate::build::release::Release>, String> {
    let Some(Wanted::Release(tag)) = pinned(repo) else {
        return crate::build::release::latest(github);
    };
    let url = format!("https://api.github.com/repos/{github}/releases/tags/{tag}");
    match crate::net::github::get(&url, MAX_API_BYTES) {
        Ok(body) => crate::build::release::parse(&body).map(Some),
        Err(crate::net::github::Error::Status(HTTP_NOT_FOUND)) => {
            Err(format!("The release {tag} is no longer on GitHub."))
        }
        Err(crate::net::github::Error::Limited(_)) => {
            Err("GitHub limits requests from this network; try again in a few minutes".into())
        }
        Err(error) => Err(format!("Could not read the release {tag}: {error:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha(digit: char) -> String {
        digit.to_string().repeat(SHA1_HEX_LEN)
    }

    #[test]
    fn ids_are_checked_before_git_sees_them() {
        assert_eq!(
            Wanted::parse(&format!("commit:{}", sha('A'))),
            Some(Wanted::Commit(sha('a')))
        );
        assert_eq!(Wanted::parse("tag:v1.2"), Some(Wanted::Tag("v1.2".into())));
        assert_eq!(
            Wanted::parse("release:v1.0.14"),
            Some(Wanted::Release("v1.0.14".into()))
        );
        for bad in [
            "commit:main",
            "commit:abc",
            "tag:--upload-pack=x",
            "tag:a..b",
            "release:",
            "branch:main",
            "v1.2",
        ] {
            assert_eq!(Wanted::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn commits_are_named_by_their_tags_and_older_tags_follow() {
        let commits = format!(
            r#"[{{"sha":"{}","commit":{{"message":"Fix the menu\n\nBody","committer":{{"date":"2026-11-30T10:00:00Z"}}}}}},
                {{"sha":"{}","commit":{{"message":"Second","author":{{"date":"2026-11-29T10:00:00Z"}}}}}},
                {{"sha":"main","commit":{{"message":"not a commit"}}}}]"#,
            sha('b'),
            sha('c')
        );
        let tags = format!(
            r#"[{{"name":"v2.0","commit":{{"sha":"{}"}}}},{{"name":"v1.0","commit":{{"sha":"{}"}}}},{{"name":"--bad","commit":{{"sha":"{}"}}}}]"#,
            sha('c'),
            sha('d'),
            sha('e')
        );
        let list = parse_commits(commits.as_bytes(), tags.as_bytes()).unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].id, format!("commit:{}", sha('b')));
        assert_eq!(list[0].title, "Fix the menu");
        assert_eq!(list[0].date.as_deref(), Some("2026-11-30T10:00:00Z"));
        assert_eq!(list[1].tag.as_deref(), Some("v2.0"));
        assert_eq!(list[1].date.as_deref(), Some("2026-11-29T10:00:00Z"));
        assert_eq!(list[2].id, "tag:v1.0");
        assert_eq!(list[2].commit, Some(sha('d')));
    }

    #[test]
    fn releases_without_a_download_for_this_pc_are_left_out() {
        let body = r#"[
            {"tag_name":"v1.1","name":"Spring","draft":false,"prerelease":true,"published_at":"2026-11-01T00:00:00Z",
             "assets":[{"name":"App_1.1_x64-setup.exe","browser_download_url":"https://github.com/o/r/releases/download/v1.1/App_1.1_x64-setup.exe","size":1}]},
            {"tag_name":"v1.0","name":"v1.0","draft":false,
             "assets":[{"name":"source.tar.gz","browser_download_url":"https://github.com/o/r/releases/download/v1.0/source.tar.gz","size":1}]},
            {"tag_name":"v0.9","draft":true,
             "assets":[{"name":"App_0.9_x64-setup.exe","browser_download_url":"https://github.com/o/r/releases/download/v0.9/App_0.9_x64-setup.exe","size":1}]}
        ]"#;
        let pc = crate::build::release::Pc {
            os: crate::build::release::Os::Windows,
            arm: false,
            windows10: false,
        };
        let list = parse_releases(body.as_bytes(), &pc).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "release:v1.1");
        assert_eq!(list[0].title, "Spring");
        assert!(list[0].prerelease);
    }

    #[test]
    fn ls_remote_lists_the_head_then_tags_newest_first() {
        let text = format!(
            "{b}\trefs/heads/main\n{c}\trefs/tags/v1.2\n{d}\trefs/tags/v1.10\n{e}\trefs/tags/v1.10^{{}}\n{f}\trefs/tags/nightly\n{b}\trefs/tags/v1.11\n",
            b = sha('b'),
            c = sha('c'),
            d = sha('d'),
            e = sha('e'),
            f = sha('f')
        );
        let list = parse_ls_remote(&text, Some("main"));
        let ids: Vec<&str> = list.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                format!("commit:{}", sha('b')).as_str(),
                "tag:v1.10",
                "tag:v1.2",
                "tag:nightly"
            ]
        );
        assert_eq!(list[0].tag.as_deref(), Some("v1.11"));
        // The annotated tag's commit, not the tag object.
        assert_eq!(list[1].commit, Some(sha('e')));
    }

    #[test]
    fn a_pin_names_the_fetch_and_ends_with_the_install() {
        let repo = "test/versions-pin";
        assert_eq!(refspec(repo), None);
        pin(repo, Wanted::Tag("v1.0".into()));
        {
            let _held = hold(repo);
            assert_eq!(refspec(repo).as_deref(), Some("refs/tags/v1.0"));
        }
        assert_eq!(refspec(repo), None);
        pin(repo, Wanted::Commit(sha('a')));
        assert_eq!(refspec(repo), Some(sha('a')));
        pin(repo, Wanted::Release("v2".into()));
        assert_eq!(refspec(repo), None);
        unpin(repo);
    }

    #[test]
    fn only_listed_ids_are_installed() {
        let source = Source {
            github: Some("o/r".into()),
            branch: None,
            clone_url: "https://github.com/o/r.git".into(),
            releases: None,
        };
        assert!(!listed(&source, "tag:v1"));
        shown()
            .lock()
            .unwrap()
            .insert(source.key(), vec!["tag:v1".into()]);
        assert!(listed(&source, "tag:v1"));
        assert!(!listed(&source, "tag:v2"));
        let other = Source {
            branch: Some("dev".into()),
            ..source.clone()
        };
        assert!(!listed(&other, "tag:v1"));
    }
}
