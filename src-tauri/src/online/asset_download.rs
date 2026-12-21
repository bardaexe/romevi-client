// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Before the game starts into a server: its streamed assets into the game's cache, as the
//! player allows ([`super::assets`]). Nothing here stops Play: a server that streams none, an
//! older server, or a download that fails leaves the rest to the game, which downloads what it
//! still lacks itself (unless the player said never).

use super::assets::{self, Cache, Choice, CONSENT_ENV, MIB, NEVER};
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

/// The server the assets come from: where it is, the id the portal knows it by, its key, and
/// the STUN servers when the launcher punches through its router to reach it ([`super::punch`]);
/// and the session protocol the game client build speaks, when its mark says
/// ([`super::build_protocol`]).
pub(crate) struct Source<'a> {
    pub address: &'a str,
    pub server_id: &'a str,
    pub key: Option<&'a str>,
    pub punch: Option<&'a [String]>,
    pub protocol: Option<&'a str>,
}

/// The server's assets into the cache under `home`: `choice` is the player's, `cache_gb` the
/// most the cache may keep. `progress` hears the bytes fetched and the total.
pub(crate) fn before_play(
    source: &Source,
    home: &Path,
    choice: Choice,
    cache_gb: u64,
    progress: &mut dyn FnMut(u64, u64),
) -> Prepared {
    let mut prepared = Prepared::default();
    if choice == Choice::Never {
        prepared.env.push((CONSENT_ENV, NEVER.into()));
        return prepared;
    }
    match fetch(source, home, choice, cache_gb, progress) {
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

fn fetch(
    source: &Source,
    home: &Path,
    choice: Choice,
    cache_gb: u64,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Option<String>, Refused> {
    let attempt = || -> Result<Option<(super::join::Joined, Vec<assets::Listed>, super::quic::Line)>, String> {
        let address = super::join::resolve(source.address)?;
        let joined = match source.punch {
            Some(stun) => super::punch::join_punched(address, source.server_id, source.key, stun)?,
            None => super::join::join(address, source.server_id, source.key)?,
        };
        let Some(lease) = joined.lease.as_ref() else {
            return Ok(None);
        };
        let mut line = joined.link.open(ANSWER)?;
        let protocol = source.protocol.unwrap_or(&joined.protocol);
        if !assets::open(&mut line, protocol, &lease.token)? {
            return Ok(None);
        }
        let files = assets::index(&mut line)?;
        Ok(Some((joined, files, line)))
    };
    let (joined, files, mut line) = match attempt() {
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
            drop(joined);
            return Ok(Some(format!("Streamed assets: {error}")));
        }
    }
    drop(joined);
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
