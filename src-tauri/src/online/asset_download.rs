// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Before the game starts into a server: its streamed assets into the game's cache, as the
//! player allows ([`super::assets`], [`super::asset_consent`]), on the connection of the
//! launcher's own join ([`super::preflight`]). When the player must be asked first, the join
//! stops at what it found ([`Over::Ask`]) and the preflight asks. Nothing else here stops Play:
//! a server that streams none, an older server, or a download that fails leaves the rest to the
//! game, which downloads what it still lacks itself (unless the player said no).

use super::asset_consent::{self, Decision, Survey};
use super::assets::{self, Cache, Listed, Source, CONSENT_ENV, MIB, NEVER};
use super::join::Joined;
use super::preflight::Assets;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

/// How long one answer of the server may take.
const ANSWER: Duration = Duration::from_secs(30);
/// Bytes in a GiB.
const GIB: u64 = 1024 * MIB;

/// What the game starts with, and what the player is told.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Prepared {
    pub env: Vec<(&'static str, String)>,
    pub log: Vec<String>,
}

impl Prepared {
    /// The game starts without the server's files (`ROMEVI_ASSETS=never`); `line` says why.
    pub(crate) fn without(line: String) -> Self {
        Self {
            env: vec![(CONSENT_ENV, NEVER.into())],
            log: vec![line],
        }
    }
}

/// How the assets of one join ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Over {
    Done(Prepared),
    /// The player must say first: nothing was downloaded.
    Ask(Survey),
}

/// The server's assets into the cache under `home`, on the connection of the preflight's join
/// (`joined`), asked at session protocol `protocol`: `allowed` is what the player allows and the
/// most the cache may keep, `approved_now` a yes given on this start for that many bytes in all.
/// `progress` hears the bytes fetched and the total.
pub(crate) fn over(
    joined: &Joined,
    protocol: &str,
    home: &Path,
    allowed: &Assets,
    approved_now: Option<u64>,
    progress: &mut dyn FnMut(u64, u64),
) -> Over {
    if allowed.choice == assets::Choice::Never {
        return Over::Done(Prepared {
            env: vec![(CONSENT_ENV, NEVER.into())],
            log: Vec::new(),
        });
    }
    let (files, mut line) = match index(joined, protocol) {
        Ok(Some(found)) => found,
        Ok(None) => return Over::Done(Prepared::default()),
        Err(error) => {
            return Over::Done(said(format!(
                "Streamed assets: not downloaded here ({error}); the game fetches them."
            )))
        }
    };
    settle(&mut line, &files, home, allowed, approved_now, progress)
}

/// What the player is told, and nothing else.
fn said(line: String) -> Prepared {
    Prepared {
        env: Vec::new(),
        log: vec![line],
    }
}

/// The asset stream on `joined`'s connection, with the index it lists; none when the server
/// streams none to launchers.
fn index(
    joined: &Joined,
    protocol: &str,
) -> Result<Option<(Vec<Listed>, super::quic::Line)>, String> {
    let Some(lease) = joined.lease.as_ref() else {
        return Ok(None);
    };
    let mut line = joined.link.open(ANSWER)?;
    if !assets::open(&mut line, protocol, &lease.token)? {
        return Ok(None);
    }
    let files = assets::index(&mut line)?;
    Ok(Some((files, line)))
}

/// What `files` need of the cache.
fn survey(cache: &Cache, files: &[Listed]) -> Survey {
    Survey {
        files: files.iter().filter(|file| !cache.has(file)).count(),
        missing: cache.missing(files),
        total: files.iter().map(|file| file.size).sum(),
    }
}

/// The index read: decided by the player's choice and answers, then downloaded from `source`.
fn settle(
    source: &mut dyn Source,
    files: &[Listed],
    home: &Path,
    allowed: &Assets,
    approved_now: Option<u64>,
    progress: &mut dyn FnMut(u64, u64),
) -> Over {
    if files.is_empty() {
        return Over::Done(Prepared::default());
    }
    let cache = Cache::new(home);
    let survey = survey(&cache, files);
    match asset_consent::decide(allowed.choice, allowed.remembered, approved_now, &survey) {
        Decision::Ask => Over::Ask(survey),
        Decision::Without => Over::Done(Prepared::without(
            "Streamed assets: you said not to download this server's; the game starts without them."
                .into(),
        )),
        Decision::Download => Over::Done(said(fetch(
            source,
            &cache,
            files,
            &survey,
            allowed.cache_gb,
            progress,
        ))),
    }
}

/// Downloads what the cache lacks and keeps the cache under `cache_gb`: what the log says.
fn fetch(
    source: &mut dyn Source,
    cache: &Cache,
    files: &[Listed],
    survey: &Survey,
    cache_gb: u64,
    progress: &mut dyn FnMut(u64, u64),
) -> String {
    let (missing, total) = (survey.missing, survey.total);
    if missing > 0 {
        let mut done = total - missing;
        progress(done, total);
        let result = assets::download(source, cache, files, &mut |bytes| {
            done = (done + bytes).min(total);
            progress(done, total);
        });
        if let Err(error) = result {
            return format!("Streamed assets: {error}");
        }
    }
    let keep: BTreeSet<String> = files.iter().map(|file| file.hash.clone()).collect();
    let freed = cache.evict(cache_gb.saturating_mul(GIB), &keep);
    let mut said = format!(
        "Streamed assets: {} MB ready ({} MB downloaded).",
        total / MIB,
        missing / MIB
    );
    if freed > 0 {
        said.push_str(&format!(
            " {} MB of other servers' assets were removed to keep the cache under {cache_gb} GB.",
            freed / MIB
        ));
    }
    said
}

/// A size as the player reads it: "1.8 GB" from a GiB up, else "412 MB" (at least 1).
pub(crate) fn size_text(bytes: u64) -> String {
    if bytes >= GIB {
        format!("{:.1} GB", bytes as f64 / GIB as f64)
    } else {
        format!("{} MB", (bytes / MIB).max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::asset_consent::Remembered;
    use crate::online::assets::Choice;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    /// A server in memory: its files by hash, every one in a single piece.
    struct Fake {
        files: BTreeMap<String, Vec<u8>>,
        asked: usize,
    }

    impl Source for Fake {
        fn line(&mut self, _: &str) -> Result<String, String> {
            Err("no lines here".into())
        }
        fn data(&mut self, line: &str, _: usize) -> Result<Vec<u8>, String> {
            self.asked += 1;
            let hash = line.split_whitespace().nth(1).unwrap_or_default();
            Ok(self.files.get(hash).cloned().unwrap_or_default())
        }
    }

    fn server(contents: &[&[u8]]) -> (Fake, Vec<Listed>) {
        let mut files = BTreeMap::new();
        let mut listed = Vec::new();
        for bytes in contents {
            let hash = blake3::hash(bytes).to_hex().to_string();
            listed.push(Listed {
                size: bytes.len() as u64,
                hash: hash.clone(),
            });
            files.insert(hash, bytes.to_vec());
        }
        (Fake { files, asked: 0 }, listed)
    }

    fn home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!(
            "romevi-asset-download-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&home);
        home
    }

    fn allowed(choice: Choice, remembered: Option<Remembered>) -> Assets {
        Assets {
            choice,
            cache_gb: 1,
            remembered,
        }
    }

    fn settled(
        fake: &mut Fake,
        files: &[Listed],
        home: &Path,
        allowed: Assets,
        approved_now: Option<u64>,
    ) -> Over {
        settle(fake, files, home, &allowed, approved_now, &mut |_, _| {})
    }

    #[test]
    fn ask_stops_with_the_sizes_and_downloads_nothing() {
        let home = home("ask");
        let (mut fake, files) = server(&[b"first file", b"second"]);
        let over = settled(&mut fake, &files, &home, allowed(Choice::Ask, None), None);
        let sizes = Survey {
            files: 2,
            missing: 16,
            total: 16,
        };
        assert_eq!(over, Over::Ask(sizes));
        assert_eq!(fake.asked, 0);
        // The yes given for those sizes downloads them; then nothing is missing and nothing asks.
        let over = settled(
            &mut fake,
            &files,
            &home,
            allowed(Choice::Ask, None),
            Some(16),
        );
        assert!(
            matches!(over, Over::Done(ref p) if p.env.is_empty()),
            "{over:?}"
        );
        assert_eq!(fake.asked, 2);
        let again = settled(&mut fake, &files, &home, allowed(Choice::Ask, None), None);
        assert!(matches!(again, Over::Done(_)));
        assert_eq!(fake.asked, 2);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_kept_answer_is_followed_without_asking() {
        let home = home("kept");
        let (mut fake, files) = server(&[b"a file"]);
        let no = Some(Remembered {
            allow: false,
            approved_bytes: 0,
        });
        let over = settled(&mut fake, &files, &home, allowed(Choice::Ask, no), None);
        let Over::Done(prepared) = over else {
            panic!("asked")
        };
        assert_eq!(prepared.env, [(CONSENT_ENV, NEVER.to_owned())]);
        assert_eq!(fake.asked, 0);
        let yes = Some(Remembered {
            allow: true,
            approved_bytes: 6,
        });
        let over = settled(&mut fake, &files, &home, allowed(Choice::Ask, yes), None);
        assert!(matches!(over, Over::Done(ref p) if p.env.is_empty()));
        assert_eq!(fake.asked, 1);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn always_downloads_and_a_server_without_files_asks_nothing() {
        let home = home("always");
        let (mut fake, files) = server(&[b"a file"]);
        let over = settled(
            &mut fake,
            &files,
            &home,
            allowed(Choice::Always, None),
            None,
        );
        assert!(matches!(over, Over::Done(_)));
        assert_eq!(fake.asked, 1);
        let none = settled(&mut fake, &[], &home, allowed(Choice::Ask, None), None);
        assert_eq!(none, Over::Done(Prepared::default()));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn sizes_read_as_the_player_reads_them() {
        assert_eq!(size_text(0), "1 MB");
        assert_eq!(size_text(412 * MIB), "412 MB");
        assert_eq!(size_text(GIB * 18 / 10), "1.8 GB");
    }
}
