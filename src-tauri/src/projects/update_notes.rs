// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only, lazy GitHub comparisons. No git fetch, build, or install writes.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

pub(crate) type Key = (String, Option<String>, String, String);
#[derive(Clone, Serialize)]
pub(crate) struct Notes {
    base: String,
    head: String,
    url: String,
    total: usize,
    files: usize,
    partial: bool,
    category: &'static str,
    commits: Vec<Commit>,
}
#[derive(Clone, Serialize)]
struct Commit {
    sha: String,
    title: String,
    parent_count: usize,
}
#[derive(Deserialize)]
struct Compare {
    status: String,
    total_commits: usize,
    commits: Vec<ApiCommit>,
    files: Vec<File>,
    base_commit: Sha,
    merge_base_commit: Sha,
}
#[derive(Deserialize)]
struct Sha {
    sha: String,
}
#[derive(Deserialize)]
struct ApiCommit {
    sha: String,
    parents: Vec<Sha>,
    commit: Message,
}
#[derive(Deserialize)]
struct Message {
    message: String,
}
#[derive(Deserialize)]
struct File {
    filename: String,
    previous_filename: Option<String>,
}
type Cached = (Instant, Result<Notes, String>);
static CACHE: OnceLock<Mutex<HashMap<Key, Cached>>> = OnceLock::new();

/// A git commit's SHA-1 written as hex, in characters.
const SHA1_HEX_LEN: usize = 40;
/// A repository's path on GitHub: owner and name.
const OWNER_AND_NAME: usize = 2;
/// How long an answer (or a failure) is kept.
const CACHE_TTL: Duration = Duration::from_secs(15 * 60);
/// The most comparisons kept; past it, new ones are refused as a rate limit.
const MAX_CACHED: usize = 32;
/// The commits asked for in a comparison (GitHub's `per_page`), and the most listed.
const PAGE_SIZE: usize = 100;
/// The largest comparison answer read, in bytes.
const MAX_COMPARE_BYTES: u64 = 2_000_000;
/// The most files GitHub lists in a comparison: at that many the list may be cut.
const MAX_COMPARE_FILES: usize = 300;
/// HTTP statuses GitHub answers a comparison with: 403 Forbidden and 429 Too Many Requests
/// (a rate limit), 404 Not Found and 422 Unprocessable (a commit it does not have).
const HTTP_FORBIDDEN: u16 = 403;
const HTTP_TOO_MANY_REQUESTS: u16 = 429;
const HTTP_NOT_FOUND: u16 = 404;
const HTTP_UNPROCESSABLE: u16 = 422;

fn sha(text: &str) -> bool {
    text.len() == SHA1_HEX_LEN && text.bytes().all(|b| b.is_ascii_hexdigit())
}
fn repository(link: &str) -> Option<&str> {
    let path = link
        .strip_prefix("https://github.com/")
        .unwrap_or(link)
        .trim_end_matches(".git");
    let parts: Vec<_> = path.split('/').collect();
    (parts.len() == OWNER_AND_NAME
        && parts.iter().all(|part| {
            !part.is_empty()
                && *part != "."
                && *part != ".."
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        }))
    .then_some(path)
}

pub(crate) fn get(key: Key) -> Result<Notes, String> {
    // Serialize requests on a blocking worker: simultaneous opens share one request.
    // Bound both cache and traffic; failures are cached too (including rate limits).
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap();
    cached(&mut cache, key, fetch)
}

fn cached(
    cache: &mut HashMap<Key, Cached>,
    key: Key,
    fetch: impl FnOnce(&Key) -> Result<Notes, String>,
) -> Result<Notes, String> {
    cache.retain(|_, (at, _)| at.elapsed() < CACHE_TTL);
    if let Some((_, result)) = cache.get(&key) {
        return result.clone();
    }
    if cache.len() >= MAX_CACHED {
        return Err("rateLimit".into());
    }
    let result = fetch(&key);
    cache.insert(key, (Instant::now(), result.clone()));
    result
}

fn fetch(key: &Key) -> Result<Notes, String> {
    let (repo, _, base, head) = key;
    let repo = repository(repo).ok_or("unavailable")?;
    if !sha(base) || !sha(head) {
        return Err("missingBase".into());
    }
    let endpoint =
        format!("https://api.github.com/repos/{repo}/compare/{base}...{head}?per_page={PAGE_SIZE}");
    // Through `github`: it sends the last answer's ETag and waits out GitHub's rate limit
    // instead of asking again.
    let bytes = crate::net::github::get(&endpoint, MAX_COMPARE_BYTES).map_err(|error| {
        use crate::net::github::Error;
        match error {
            Error::Limited(_) | Error::Status(HTTP_FORBIDDEN | HTTP_TOO_MANY_REQUESTS) => {
                "rateLimit"
            }
            Error::Status(HTTP_NOT_FOUND | HTTP_UNPROCESSABLE) => "missingBase",
            Error::TooLarge => "unavailable",
            _ => "error",
        }
        .to_string()
    })?;
    let data: Compare = serde_json::from_slice(&bytes).map_err(|_| "error")?;
    summarize(repo, base, head, data)
}

fn maintenance(path: &str) -> bool {
    path.starts_with(".github/")
        || path.starts_with("docs/")
        || matches!(
            path,
            "README.md" | "LICENSE" | "LICENSE.md" | ".gitignore" | "CONTRIBUTING.md" | "AGENTS.md"
        )
}
fn summarize(repo: &str, base: &str, head: &str, data: Compare) -> Result<Notes, String> {
    // A three-dot comparison is only the installed-to-new delta for a fast forward.
    if data.status != "ahead" || data.base_commit.sha != base || data.merge_base_commit.sha != base
    {
        return Err("diverged".into());
    }
    let partial = data.files.len() >= MAX_COMPARE_FILES || data.total_commits > data.commits.len();
    let category = if !partial
        && !data.files.is_empty()
        && data.files.iter().all(|file| {
            maintenance(&file.filename) && file.previous_filename.as_deref().is_none_or(maintenance)
        }) {
        "maintenance"
    } else {
        "other"
    };
    Ok(Notes {
        base: base.into(),
        head: head.into(),
        url: format!("https://github.com/{repo}/compare/{base}...{head}"),
        total: data.total_commits,
        files: data.files.len(),
        partial,
        category,
        commits: data
            .commits
            .into_iter()
            .take(PAGE_SIZE)
            .map(|commit| Commit {
                sha: commit.sha,
                parent_count: commit.parents.len(),
                title: commit
                    .commit
                    .message
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_owned(),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn comparison(status: &str, paths: &[(&str, Option<&str>)]) -> Compare {
        Compare {
            status: status.into(),
            total_commits: 2,
            base_commit: Sha {
                sha: "a".repeat(SHA1_HEX_LEN),
            },
            merge_base_commit: Sha {
                sha: "a".repeat(SHA1_HEX_LEN),
            },
            commits: (0..2)
                .map(|_| ApiCommit {
                    sha: "b".repeat(SHA1_HEX_LEN),
                    parents: vec![Sha {
                        sha: "a".repeat(SHA1_HEX_LEN),
                    }],
                    commit: Message {
                        message: "Title\nBody".into(),
                    },
                })
                .collect(),
            files: paths
                .iter()
                .map(|(path, old)| File {
                    filename: (*path).into(),
                    previous_filename: old.map(str::to_owned),
                })
                .collect(),
        }
    }
    #[test]
    fn workflows_are_maintenance_without_runtime_claims() {
        let notes = summarize(
            "owner/repo",
            &"a".repeat(SHA1_HEX_LEN),
            &"b".repeat(SHA1_HEX_LEN),
            comparison("ahead", &[(".github/workflows/game-requests.yml", None)]),
        )
        .unwrap();
        assert_eq!(notes.category, "maintenance");
        assert_eq!(notes.files, 1);
        assert_eq!(notes.total, 2);
        assert_eq!(notes.commits[0].title, "Title");
        assert!(notes.url.ends_with(&format!(
            "{}...{}",
            "a".repeat(SHA1_HEX_LEN),
            "b".repeat(SHA1_HEX_LEN)
        )));
    }

    #[test]
    fn parent_counts_and_complete_titles_survive_the_comparison() {
        let mut compare = comparison("ahead", &[("src/game.cpp", None)]);
        let long_title = format!("Merge is only a word here: {}", "long title ".repeat(50));
        compare.commits[0].commit.message = format!("{long_title}\n\nBody is not a title");
        compare.commits[1].commit.message = "Integrate changes without a merge prefix".into();
        compare.commits[1].parents.push(Sha {
            sha: "c".repeat(SHA1_HEX_LEN),
        });
        let notes = summarize(
            "o/r",
            &"a".repeat(SHA1_HEX_LEN),
            &"b".repeat(SHA1_HEX_LEN),
            compare,
        )
        .unwrap();
        assert_eq!(notes.total, 2);
        assert_eq!(notes.commits[0].parent_count, 1);
        assert_eq!(notes.commits[0].title, long_title);
        assert_eq!(notes.commits[1].parent_count, 2);
        let json = serde_json::to_value(&notes).unwrap();
        assert_eq!(json["commits"][1]["parent_count"], 2);
    }

    #[test]
    fn github_parents_are_required_instead_of_guessing_from_titles() {
        let commit: ApiCommit = serde_json::from_str(r#"{"sha":"abc","parents":[{"sha":"one"},{"sha":"two"},{"sha":"three"}],"commit":{"message":"Integrate"}}"#).unwrap();
        assert_eq!(commit.parents.len(), 3);
        assert!(serde_json::from_str::<ApiCommit>(
            r#"{"sha":"abc","commit":{"message":"Merge branch"}}"#
        )
        .is_err());
    }
    #[test]
    fn unknown_and_renamed_source_are_not_maintenance() {
        for paths in [
            vec![("src/game.cpp", None)],
            vec![("docs/old.cpp", Some("src/game.cpp"))],
        ] {
            assert_eq!(
                summarize(
                    "o/r",
                    &"a".repeat(SHA1_HEX_LEN),
                    &"b".repeat(SHA1_HEX_LEN),
                    comparison("ahead", &paths)
                )
                .unwrap()
                .category,
                "other"
            );
        }
    }
    #[test]
    fn incomplete_and_diverged_are_conservative() {
        let mut compare = comparison("ahead", &[("docs/a.md", None)]);
        compare.total_commits = 101;
        let notes = summarize(
            "o/r",
            &"a".repeat(SHA1_HEX_LEN),
            &"b".repeat(SHA1_HEX_LEN),
            compare,
        )
        .unwrap();
        assert!(notes.partial);
        assert_eq!(notes.category, "other");
        for status in ["diverged", "behind", "identical"] {
            assert!(summarize(
                "o/r",
                &"a".repeat(SHA1_HEX_LEN),
                &"b".repeat(SHA1_HEX_LEN),
                comparison(status, &[])
            )
            .is_err());
        }
    }
    #[test]
    fn hosts_and_refs_are_restricted() {
        for bad in [
            "https://gitlab.com/o/r",
            "https://github.com/o/r?x",
            "../r",
            "o/r/extra",
        ] {
            assert!(repository(bad).is_none());
        }
        assert_eq!(repository("https://github.com/o/r.git"), Some("o/r"));
        assert!(!sha("main"));
        assert!(sha(&"a".repeat(SHA1_HEX_LEN)));
    }

    #[test]
    fn failures_are_cached_and_endpoints_and_branch_are_part_of_key() {
        let mut cache = HashMap::new();
        let key = (
            "o/r".into(),
            None,
            "a".repeat(SHA1_HEX_LEN),
            "b".repeat(SHA1_HEX_LEN),
        );
        assert!(cached(&mut cache, key.clone(), |_| Err("rateLimit".into())).is_err());
        assert_eq!(
            cached(&mut cache, key.clone(), |_| panic!(
                "must reuse cached failure"
            ))
            .err()
            .as_deref(),
            Some("rateLimit")
        );
        for changed in [
            ("other/r".into(), None, key.2.clone(), key.3.clone()),
            (
                key.0.clone(),
                Some("dev".into()),
                key.2.clone(),
                key.3.clone(),
            ),
            (key.0.clone(), None, "c".repeat(SHA1_HEX_LEN), key.3.clone()),
            (key.0.clone(), None, key.2.clone(), "c".repeat(SHA1_HEX_LEN)),
        ] {
            let mut called = false;
            let _ = cached(&mut cache, changed, |_| {
                called = true;
                Err("error".into())
            });
            assert!(called);
        }
        cache.get_mut(&key).unwrap().0 = Instant::now() - (CACHE_TTL + Duration::from_secs(1));
        let mut called = false;
        let _ = cached(&mut cache, key, |_| {
            called = true;
            Err("error".into())
        });
        assert!(called);
    }
}
