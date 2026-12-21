// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Before the game starts into a server: its streamed assets into the game's cache, as the
//! player allows ([`super::assets`]), on the connection of the launcher's own join
//! ([`super::preflight`]). Nothing here stops Play: a server that streams none, an older
//! server, or a download that fails leaves the rest to the game, which downloads what it still
//! lacks itself (unless the player said never).

use super::assets::{self, Cache, Choice, CONSENT_ENV, MIB, NEVER};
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
#[derive(Debug, Default)]
pub(crate) struct Prepared {
    pub env: Vec<(&'static str, String)>,
    pub log: Vec<String>,
}

/// The server's assets into the cache under `home`, on the connection of the preflight's join
/// (`joined`, [`super::preflight`]), asked at session protocol `protocol`: `allowed` is what the
/// player allows and the most the cache may keep. `progress` hears the bytes fetched and the
/// total.
pub(crate) fn over(
    joined: &Joined,
    protocol: &str,
    home: &Path,
    allowed: Assets,
    progress: &mut dyn FnMut(u64, u64),
) -> Prepared {
    let mut prepared = Prepared::default();
    if allowed.choice == Choice::Never {
        prepared.env.push((CONSENT_ENV, NEVER.into()));
        return prepared;
    }
    match fetch(joined, protocol, home, allowed, progress) {
        Ok(Some(line)) => prepared.log.push(line),
        Ok(None) => {}
        Err(Refused(line)) => {
            prepared.env.push((CONSENT_ENV, NEVER.into()));
            prepared.log.push(line);
        }
    }
    prepared
}

/// The player's choice refused the download: what they are told.
struct Refused(String);

/// The asset stream on `joined`'s connection, with the index it lists; none when the server
/// streams none to launchers.
fn index(
    joined: &Joined,
    protocol: &str,
) -> Result<Option<(Vec<assets::Listed>, super::quic::Line)>, String> {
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

fn fetch(
    joined: &Joined,
    protocol: &str,
    home: &Path,
    allowed: Assets,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Option<String>, Refused> {
    let (choice, cache_gb) = (allowed.choice, allowed.cache_gb);
    let (files, mut line) = match index(joined, protocol) {
        Ok(Some(found)) => found,
        Ok(None) => return Ok(None),
        Err(error) => {
            return Ok(Some(format!(
                "Streamed assets: not downloaded here ({error}); the game fetches them."
            )))
        }
    };
    if files.is_empty() {
        return Ok(None);
    }
    let cache = Cache::new(home);
    let missing = cache.missing(&files);
    let total: u64 = files.iter().map(|file| file.size).sum();
    if let Choice::UpTo(most) = choice {
        if missing > most.saturating_mul(MIB) {
            return Err(Refused(format!(
                "Streamed assets: this server's are {} MB, more than the {most} MB your settings allow; the game starts without them.",
                missing / MIB
            )));
        }
    }
    if missing > 0 {
        let mut done = total - missing;
        progress(done, total);
        let result = assets::download(&mut line, &cache, &files, &mut |bytes| {
            done = (done + bytes).min(total);
            progress(done, total);
        });
        if let Err(error) = result {
            return Ok(Some(format!("Streamed assets: {error}")));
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
    Ok(Some(said))
}
