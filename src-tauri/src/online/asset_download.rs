// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Before the game starts into a server: its streamed assets into the game's cache, as the
//! player allows ([`super::assets`], [`super::asset_consent`]), on the connection of the
//! launcher's own join ([`super::preflight`]). When the player must be asked first, the join
//! stops at what it found ([`Over::Ask`]) and the preflight asks ([`super::join_prompt`]). Nothing else here stops Play:
//! a server that streams none, an older server, or a download that fails leaves the rest to the
//! game, which downloads what it still lacks itself (unless the player said no).

use super::asset_consent::{self, Decision, Survey};
use super::assets::{self, Cache, Listed, Source, MIB};
use super::join::Joined;
use super::permissions::Permission;
use super::preflight::{Assets, Player};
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
    pub log: Vec<String>,
    /// What holds for the game's own downloads on this server ([`super::asset_game`]).
    pub agreed: Agreed,
    /// What the server may do on this visit only ([`super::permissions`]).
    pub this_visit: BTreeSet<Permission>,
    /// The server takes only a game that starts for it: the one that runs restarts.
    pub restart: bool,
    /// The player agreed to a restart on this join.
    pub restart_agreed: bool,
}

/// How the player's answer went into the game's start or switch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Agreed {
    /// The files the launcher was to download, when they may come.
    pub approved: Option<Survey>,
    /// The bytes the launcher downloaded of them.
    pub received: u64,
    /// The game takes none of the server's files.
    pub without: bool,
}

impl Prepared {
    /// The game starts without the server's files; `line` says why.
    pub(crate) fn without(line: String) -> Self {
        Self {
            log: vec![line],
            agreed: Agreed {
                without: true,
                ..Agreed::default()
            },
            this_visit: BTreeSet::new(),
            restart: false,
            restart_agreed: false,
        }
    }
}

/// How the assets of one join ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Over {
    Done(Prepared),
    /// The player must say first: nothing was downloaded.
    Ask(Survey),
    /// They may come down, but something else is asked first: nothing was downloaded.
    Held,
    /// The player pressed Stop while the files came down.
    Stopped,
}

/// The server's assets into the cache under `home`, on the connection of the preflight's join
/// (`joined`), asked at session protocol `protocol`: `allowed` is what the player allows and the
/// most the cache may keep, `approved_now` the sizes a yes on this join was given for. With `hold`
/// nothing comes down yet.
pub(crate) fn over(
    joined: &Joined,
    protocol: &str,
    home: &Path,
    allowed: &Assets,
    (approved_now, hold): (Option<&Survey>, bool),
    player: &mut Player,
) -> Over {
    if allowed.choice == assets::Choice::Never {
        return Over::Done(Prepared {
            log: Vec::new(),
            ..Prepared::without(String::new())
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
    let yes = (approved_now, hold);
    settle(&mut line, &files, home, allowed, yes, player)
}

/// An error while files of the server are still missing: on one with mods the game does without none.
pub(crate) fn whole(joined: &Joined, protocol: &str, home: &Path) -> Result<(), String> {
    let files = index(joined, protocol)?.map_or_else(Vec::new, |(files, _)| files);
    if Cache::new(home).missing(&files) == 0 {
        return Ok(());
    }
    Err(msg_str!("Not every file of this server's mods could be downloaded. Try again.").into())
}

/// What the player is told, and nothing else.
fn said(line: String) -> Prepared {
    Prepared {
        log: vec![line],
        ..Prepared::default()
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
    (approved_now, hold): (Option<&Survey>, bool),
    player: &mut Player,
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
        Decision::Download if hold && survey.missing > 0 => Over::Held,
        Decision::Download => fetch(source, &cache, files, &survey, allowed.cache_gb, player),
    }
}

/// Downloads what the cache lacks and keeps the cache under `cache_gb`.
fn fetch(
    source: &mut dyn Source,
    cache: &Cache,
    files: &[Listed],
    survey: &Survey,
    cache_gb: u64,
    player: &mut Player,
) -> Over {
    let (missing, total) = (survey.missing, survey.total);
    let (mut received, mut stopped) = (0, false);
    if missing > 0 {
        let here = total - missing;
        (player.progress)(here, total);
        let result = assets::download(source, cache, files, &mut |bytes| {
            received += bytes;
            (player.progress)(here + received, total);
            stopped = (player.stopped)();
            if stopped {
                return Err("stopped".into());
            }
            Ok(())
        });
        if stopped {
            return Over::Stopped;
        }
        if let Err(error) = result {
            let line = format!("Streamed assets: {error}");
            return Over::Done(prepared(line, survey, received));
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
    Over::Done(prepared(said, survey, received))
}

/// What the player is told once the launcher downloaded `received` bytes of `survey`: the game may load
/// the rest.
fn prepared(line: String, survey: &Survey, received: u64) -> Prepared {
    Prepared {
        agreed: Agreed {
            approved: Some(*survey),
            received,
            ..Agreed::default()
        },
        ..said(line)
    }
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
        approved_now: Option<Survey>,
    ) -> Over {
        let mut player = Player {
            ask: &mut |_| panic!("asked after the join"),
            progress: &mut |_, _| {},
            stopped: &|| false,
        };
        let approved_now = approved_now.as_ref();
        settle(
            fake,
            files,
            home,
            &allowed,
            (approved_now, false),
            &mut player,
        )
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
            Some(sizes),
        );
        assert!(
            matches!(over, Over::Done(ref p) if p.agreed.received == 16),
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
        assert!(prepared.agreed.without);
        assert_eq!(fake.asked, 0);
        let yes = Some(Remembered {
            allow: true,
            approved_bytes: 6,
        });
        let over = settled(&mut fake, &files, &home, allowed(Choice::Ask, yes), None);
        assert!(matches!(over, Over::Done(ref p) if !p.agreed.without));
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
    fn files_that_may_come_wait_while_something_else_is_asked() {
        let home = home("held");
        let (mut fake, files) = server(&[b"a file"]);
        let always = allowed(Choice::Always, None);
        let mut player = Player {
            ask: &mut |_| panic!("the preflight asks"),
            progress: &mut |_, _| {},
            stopped: &|| false,
        };
        let held = settle(&mut fake, &files, &home, &always, (None, true), &mut player);
        assert_eq!(held, Over::Held);
        assert_eq!(fake.asked, 0);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn sizes_read_as_the_player_reads_them() {
        assert_eq!(size_text(0), "1 MB");
        assert_eq!(size_text(412 * MIB), "412 MB");
        assert_eq!(size_text(GIB * 18 / 10), "1.8 GB");
    }
}
