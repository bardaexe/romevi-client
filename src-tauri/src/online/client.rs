// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game client's builds, one per channel, from the portal's Downloads: product `client`,
//! system `windows` (the game is Windows only), one ZIP per version. The Release channel's build
//! comes from romevi-client-artifacts' `main` branch, Dev's from its `dev` branch.
//!
//! The list is read with the account's access token when signed in: the portal lists and serves
//! Dev to the developer role only, whoever asks. The download is checked against the size and
//! SHA-256 the portal gives before anything is unpacked.

use std::io::{Read, Write};
use std::path::Path;

use serde::Deserialize;

use super::feed::Channel;
use crate::core::brand::RELEASE_KEYS;
use crate::net::release_manifest::{self, Checked, Wanted};

/// The portal's API.
pub(crate) const CLIENT_HTTP: crate::net::http::Http = crate::net::http::Http::split(15, 60);

/// The program in the client's package (`bin/larp-multiplayer.exe`), the one Play starts.
pub(crate) const PROGRAM: &str = "larp-multiplayer";
/// The package's file name on the portal.
pub(crate) const FILE: &str = "romevi-client-windows.zip";
/// The largest package accepted: a guard against a nonsense size (the checks come after).
const MAX_BYTES: u64 = 8 * 1024 * 1024 * 1024;
/// The largest list or link answer read.
const MAX_ANSWER: u64 = 1024 * 1024;
/// HTTP status: the sign-in is not (or no longer) valid.
const UNAUTHORIZED: u16 = 401;
/// HTTP status: the portal asks this network to slow down.
const TOO_MANY_REQUESTS: u16 = 429;
/// A SHA-256 in hex is this many characters.
const SHA256_HEX_LEN: usize = 64;
/// The longest client version, in bytes.
const VERSION_MAX_LEN: usize = 32;
/// How much of the download is read at a time, in bytes.
const READ_CHUNK: usize = 256 * 1024;
/// The download's progress is told this many times.
const PROGRESS_STEPS: u64 = 20;
/// A whole, in percent.
const PERCENT: u64 = 100;
/// Bytes in a megabyte (MiB).
const BYTES_PER_MB: f64 = 1024.0 * 1024.0;

/// What is looked for in the portal's Downloads: a product, and its package's file name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Offer {
    pub product: &'static str,
    pub file: &'static str,
}

const CLIENT: Offer = Offer {
    product: "client",
    file: FILE,
};

/// A channel's newest build of a product on the portal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Build {
    pub id: String,
    /// The package's file name.
    pub file: &'static str,
    pub version: String,
    pub size: u64,
    /// 64 hex digits.
    pub sha256: String,
}

#[derive(Deserialize)]
struct Listed {
    id: String,
    product: String,
    channel: String,
    platform: String,
    version: String,
    file_name: String,
    size: u64,
    sha256: String,
}

#[derive(Deserialize)]
struct Link {
    url: String,
}

fn agent() -> ureq::Agent {
    CLIENT_HTTP.agent()
}

/// A GET to the portal's API, with the account's token when signed in. A token the portal no
/// longer takes is dropped for this request, so the public channels still read.
fn portal_get(path: &str) -> Result<ureq::Response, String> {
    let url = format!("{}{path}", crate::core::brand::portal_url());
    let token = super::account::token();
    let mut request = agent().get(&url);
    if let Some(token) = &token {
        request = request.set("Authorization", &format!("Bearer {token}"));
    }
    match request.call() {
        Ok(response) => Ok(response),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) if token.is_some() => {
            agent().get(&url).call().map_err(answer_error)
        }
        Err(error) => Err(answer_error(error)),
    }
}

fn answer_error(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(TOO_MANY_REQUESTS, _) => {
            msg_str!("The portal asks this network to wait a little. Try again in a minute.").into()
        }
        ureq::Error::Status(status, _) => {
            msg!("The portal answered with an error (HTTP {status}).")
        }
        ureq::Error::Transport(_) => msg_str!("The portal could not be reached.").into(),
    }
}

fn read_answer(response: ureq::Response) -> Result<Vec<u8>, String> {
    read_up_to(response, MAX_ANSWER)
}

fn read_up_to(response: ureq::Response, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(limit)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// The newest client build on `channel`, or None when none is published (or, for Dev, when
/// this account may not have it).
pub(crate) fn latest(channel: Channel) -> Result<Option<Build>, String> {
    newest(&CLIENT, channel)
}

/// The newest build of `offer` on `channel`, or None when none is published.
pub(super) fn newest(offer: &Offer, channel: Channel) -> Result<Option<Build>, String> {
    let bytes = read_answer(portal_get("/api/v1/downloads")?)?;
    pick(&bytes, offer, channel)
}

fn pick(bytes: &[u8], offer: &Offer, channel: Channel) -> Result<Option<Build>, String> {
    let listed: Vec<Listed> = serde_json::from_slice(bytes)
        .map_err(|_| msg_str!("The portal’s download list could not be read."))?;
    Ok(listed
        .into_iter()
        .find(|runtime| {
            runtime.product == offer.product
                && runtime.channel == channel.id()
                && runtime.platform == "windows"
                && runtime.file_name == offer.file
                && runtime.size > 0
                && runtime.size <= MAX_BYTES
                && runtime.sha256.len() == SHA256_HEX_LEN
                && runtime.sha256.bytes().all(|b| b.is_ascii_hexdigit())
                && valid_version(&runtime.version)
        })
        .map(|runtime| Build {
            id: runtime.id,
            file: offer.file,
            version: runtime.version,
            size: runtime.size,
            sha256: runtime.sha256.to_ascii_lowercase(),
        }))
}

/// A version as the release CI writes it (`0.1.18`): it names folders and shows in the window.
fn valid_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= VERSION_MAX_LEN
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

/// Downloads `build` to `to`, checking its size and SHA-256 against the portal's; `say` hears
/// the progress about every 5%. Nothing is left at `to` unless it matched.
pub(crate) fn download(build: &Build, to: &Path, say: &dyn Fn(String)) -> Result<(), String> {
    let link = read_answer(portal_get(&format!("/api/v1/downloads/{}", build.id))?)?;
    let link = serde_json::from_slice::<Link>(&link)
        .map_err(|_| msg_str!("The portal’s download link could not be read."))?
        .url;
    // A short-lived link to storage, or (a development portal) a path on the portal itself,
    // which reads with the account's token like the list did.
    let response = if link.starts_with('/') {
        portal_get(&link)?
    } else if link.starts_with("https://") {
        agent().get(&link).call().map_err(answer_error)?
    } else {
        return Err(msg_str!("The portal gave a download link the launcher does not open.").into());
    };
    let temporary = to.with_extension("part");
    let result = save(response, &temporary, build, say);
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
        return result;
    }
    std::fs::rename(&temporary, to).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        error.to_string()
    })
}

/// Checks a downloaded `build` against its signed manifest. An error is a build that must not be
/// installed; a portal that gives no manifest leaves it unconfirmed.
pub(crate) fn confirm(build: &Build, channel: Channel) -> Result<Checked, String> {
    let ask = || {
        let answer = portal_get(&format!("/api/v1/downloads/{}/manifest", build.id)).ok()?;
        release_manifest::of_answer(&read_up_to(answer, release_manifest::ANSWER_MAX).ok()?)
    };
    let manifest = if RELEASE_KEYS.is_empty() { None } else { ask() };
    let wanted = Wanted {
        product: "client",
        channel: channel.id(),
        platform: "windows",
        version: &build.version,
        name: FILE,
        size: build.size,
        sha256: &build.sha256,
    };
    release_manifest::check(manifest, &wanted, RELEASE_KEYS)
}

fn save(
    response: ureq::Response,
    file: &Path,
    build: &Build,
    say: &dyn Fn(String),
) -> Result<(), String> {
    let mut reader = response.into_reader().take(build.size + 1);
    let mut out = std::fs::File::create(file).map_err(|error| error.to_string())?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut chunk = vec![0u8; READ_CHUNK];
    let (mut got, mut told) = (0u64, 0u64);
    let step = (build.size / PROGRESS_STEPS).max(1);
    loop {
        let read = match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(msg!("The download stopped: {error}")),
        };
        out.write_all(&chunk[..read])
            .map_err(|error| msg!("Could not write the download: {error}"))?;
        digest.update(&chunk[..read]);
        got += read as u64;
        if got - told >= step {
            told = got;
            let percent = got.saturating_mul(PERCENT) / build.size;
            say(format!(
                "Downloaded {percent}% of {}",
                mebibytes(build.size)
            ));
        }
    }
    out.flush().map_err(|error| error.to_string())?;
    let hex: String = digest
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if got != build.size || hex != build.sha256 {
        return Err(
            msg_str!("The download did not match the portal’s size and SHA-256 checksum.").into(),
        );
    }
    say(format!(
        "Checked {} against the portal's SHA-256.",
        build.file
    ));
    Ok(())
}

fn mebibytes(bytes: u64) -> String {
    format!("{:.0} MB", bytes as f64 / BYTES_PER_MB)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(channel: &str, product: &str, file: &str, sha: &str) -> serde_json::Value {
        serde_json::json!({ "id": format!("{channel}-{product}"), "product": product, "channel": channel,
            "platform": "windows", "version": "0.1.4", "file_name": file, "size": 10, "sha256": sha,
            "notes": "", "published_at": "2026-12-12T00:00:00Z" })
    }

    #[test]
    fn each_channel_takes_its_own_client_build() {
        let sha = "ab".repeat(32);
        let list = serde_json::json!([
            entry("release", "launcher", "romevi.exe", &sha),
            entry("release", "client", FILE, &sha),
            entry("release", "client", "other.zip", &sha),
            entry("dev", "client", FILE, &sha),
            entry("dev", "client", FILE, "nothex"),
        ]);
        let bytes = serde_json::to_vec(&list).unwrap();
        assert_eq!(
            pick(&bytes, &CLIENT, Channel::Release).unwrap().unwrap().id,
            "release-client"
        );
        assert_eq!(
            pick(&bytes, &CLIENT, Channel::Dev).unwrap().unwrap().id,
            "dev-client"
        );
        // Another file name, or a broken checksum, is not this package.
        let other = serde_json::to_vec(&serde_json::json!([
            entry("release", "client", "other.zip", &sha),
            entry("dev", "client", FILE, "nothex"),
        ]))
        .unwrap();
        assert_eq!(pick(&other, &CLIENT, Channel::Release).unwrap(), None);
        assert_eq!(pick(&other, &CLIENT, Channel::Dev).unwrap(), None);
        assert!(pick(b"<html>", &CLIENT, Channel::Release).is_err());
    }

    #[test]
    fn versions_are_plain() {
        assert!(valid_version("0.1.18"));
        assert!(!valid_version("../x"));
        assert!(!valid_version(""));
    }
}
