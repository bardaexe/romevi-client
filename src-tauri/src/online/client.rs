// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game client's builds, one per channel, from the portal's Downloads: product `client`,
//! system `windows` (the game is Windows only), one ZIP per version. The Release channel's build
//! comes from romevi-client-artifacts' `main` branch, Dev's from its `dev` branch.
//!
//! The list is read with the account's access token when signed in: the portal lists and serves
//! Dev to the developer role only, whoever asks. The download is checked against the size and
//! SHA-256 the portal gives before anything is unpacked.

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;

use super::feed::Channel;
use crate::core::brand::RELEASE_KEYS;
use crate::net::release_manifest::{self, Checked, Wanted};
use crate::net::transfer::{self, Miss, Source};

/// The portal's API.
pub(crate) const CLIENT_HTTP: crate::net::http::Http = crate::net::http::Http::split(15, 60);

const PRODUCT: &str = "client";
/// The package's file name on the portal.
///
/// Launchers before 3.0.0 take a build only under [`FILE_BEFORE_3`], and delete the installed
/// package, with the player's saves in it, before they unpack one. Under this name they find no
/// build and change nothing: never publish the client under the old name again.
pub(crate) const FILE: &str = "romevi-game-windows.zip";
/// The name up to 0.1.18, still taken: this launcher keeps the player's files.
const FILE_BEFORE_3: &str = "romevi-client-windows.zip";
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
/// The download's progress is told this many times.
const PROGRESS_STEPS: u64 = 20;
/// A whole, in percent.
const PERCENT: u64 = 100;
/// Bytes in a megabyte (MiB).
const BYTES_PER_MB: f64 = 1024.0 * 1024.0;

/// A channel's newest client build on the portal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Build {
    pub id: String,
    pub version: String,
    pub size: u64,
    /// 64 hex digits.
    pub sha256: String,
    /// The package's name on the portal.
    pub file: String,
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
pub(super) fn portal_get(path: &str) -> Result<ureq::Response, String> {
    portal_get_from(path, 0).map_err(|error| answer_error(*error))
}

/// The same, from byte `from` of the answer on.
fn portal_get_from(path: &str, from: u64) -> Result<ureq::Response, Box<ureq::Error>> {
    let url = format!("{}{path}", crate::core::brand::portal_url());
    let ask = |token: Option<&str>| {
        let mut request = agent().get(&url);
        if from > 0 {
            request = request.set("Range", &format!("bytes={from}-"));
        }
        if let Some(token) = token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        request.call().map_err(Box::new)
    };
    let token = super::account::token();
    match ask(token.as_deref()) {
        Err(error) if token.is_some() && matches!(*error, ureq::Error::Status(UNAUTHORIZED, _)) => {
            ask(None)
        }
        answer => answer,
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

pub(super) fn read_answer(response: ureq::Response) -> Result<Vec<u8>, String> {
    read_up_to(response, MAX_ANSWER)
}

pub(super) fn read_up_to(response: ureq::Response, limit: u64) -> Result<Vec<u8>, String> {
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
    let bytes = read_answer(portal_get("/api/v1/downloads")?)?;
    newest_client(&bytes, channel)
}

fn newest_client(list: &[u8], channel: Channel) -> Result<Option<Build>, String> {
    match pick(list, PRODUCT, FILE, channel)? {
        Some(build) => Ok(Some(build)),
        None => pick(list, PRODUCT, FILE_BEFORE_3, channel),
    }
}

/// The newest `product` for Windows on `channel` in the portal's list, when its package is `file`.
pub(super) fn pick(
    bytes: &[u8],
    product: &str,
    file: &str,
    channel: Channel,
) -> Result<Option<Build>, String> {
    let listed: Vec<Listed> = serde_json::from_slice(bytes)
        .map_err(|_| msg_str!("The portal’s download list could not be read."))?;
    Ok(listed
        .into_iter()
        .find(|runtime| {
            runtime.product == product
                && runtime.channel == channel.id()
                && runtime.platform == "windows"
                && runtime.file_name == file
                && runtime.size > 0
                && runtime.size <= MAX_BYTES
                && runtime.sha256.len() == SHA256_HEX_LEN
                && runtime.sha256.bytes().all(|b| b.is_ascii_hexdigit())
                && valid_version(&runtime.version)
        })
        .map(|runtime| Build {
            id: runtime.id,
            version: runtime.version,
            size: runtime.size,
            sha256: runtime.sha256.to_ascii_lowercase(),
            file: runtime.file_name,
        }))
}

/// A version as the release CI writes it (`0.1.18`): it names folders and shows in the window.
pub(super) fn valid_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= VERSION_MAX_LEN
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

/// Downloads `build` to `to`, checking its size and SHA-256 against the portal's; `say` hears
/// the progress about every 5%. Nothing is at `to` unless it matched; what came of it is gone on
/// with the next time ([`transfer`]).
pub(crate) fn download(build: &Build, to: &Path, say: &dyn Fn(String)) -> Result<(), String> {
    let package = Package {
        name: FILE,
        size: build.size,
        sha256: &build.sha256,
    };
    fetch(Released::new(&build.id), &package, to, say)
}

/// A release's file. A link to it works for minutes, so each connection asks for its own.
pub(super) struct Released {
    id: String,
}

impl Released {
    pub(super) fn new(id: &str) -> Arc<Self> {
        Arc::new(Self { id: id.to_owned() })
    }
}

impl Source for Released {
    fn open(&self, from: u64) -> Result<ureq::Response, Miss> {
        let miss = |error| transfer::miss_of(error, answer_error);
        let link = portal_get_from(&format!("/api/v1/downloads/{}", self.id), 0).map_err(miss)?;
        let link = read_answer(link).map_err(Miss::Away)?;
        let link = serde_json::from_slice::<Link>(&link).map_err(|_| {
            Miss::Away(msg_str!("The portal’s download link could not be read.").into())
        })?;
        open_link(&link.url, from)
    }
}

/// Opens the portal's `link`: to storage, or (a development portal) a path on the portal itself,
/// which reads with the account's token like the list did.
pub(super) fn open_link(link: &str, from: u64) -> Result<ureq::Response, Miss> {
    let answer = if link.starts_with('/') {
        portal_get_from(link, from)
    } else if link.starts_with("https://") {
        transfer::get(&agent(), link, from)
    } else {
        return Err(Miss::Never(
            msg_str!("The portal gave a download link the launcher does not open.").into(),
        ));
    };
    answer.map_err(|error| transfer::miss_of(error, answer_error))
}

/// A file the portal links to, and what it must be.
pub(super) struct Package<'a> {
    pub name: &'a str,
    pub size: u64,
    /// 64 lower-case hex digits.
    pub sha256: &'a str,
}

/// Downloads `package` from `source` to `to`, checked as [`download`] says.
pub(super) fn fetch(
    source: Arc<dyn Source>,
    package: &Package,
    to: &Path,
    say: &dyn Fn(String),
) -> Result<(), String> {
    let wanted = transfer::Wanted {
        name: package.name,
        size: Some(package.size),
        max: package.size,
        sha256: Some(package.sha256),
    };
    let step = (package.size / PROGRESS_STEPS).max(1);
    let told = std::cell::Cell::new(0);
    transfer::fetch(&wanted, to, source, &|got, _| {
        if got / step == told.replace(got / step) {
            return;
        }
        let percent = got.saturating_mul(PERCENT) / package.size;
        say(format!(
            "Downloaded {percent}% of {}",
            mebibytes(package.size)
        ));
    })?;
    say(format!(
        "Checked {} against the portal's SHA-256.",
        package.name
    ));
    Ok(())
}

/// Checks a downloaded `build` against its signed manifest, and gives the manifest. An error is a
/// build that must not be installed.
pub(crate) fn confirm(build: &Build, channel: Channel) -> Result<String, String> {
    let answer = portal_get(&format!("/api/v1/downloads/{}/manifest", build.id))?;
    let answer = read_up_to(answer, release_manifest::ANSWER_MAX)?;
    signed(
        release_manifest::of_answer(&answer),
        build,
        channel,
        RELEASE_KEYS,
    )
}

fn signed(
    manifest: Option<String>,
    build: &Build,
    channel: Channel,
    keys: &[&str],
) -> Result<String, String> {
    let wanted = Wanted {
        product: PRODUCT,
        channel: channel.id(),
        platform: "windows",
        version: &build.version,
        name: &build.file,
        size: build.size,
        sha256: &build.sha256,
    };
    match release_manifest::check(manifest, &wanted, keys)? {
        Checked::Official(manifest) => Ok(manifest),
        Checked::Unconfirmed(_) => Err(msg_str!(
            "This build has no signature this launcher knows, so it was not installed. An installed one stays as it is. Update the launcher and try again."
        )
        .into()),
    }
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

    /// Launchers before 3.0.0 delete the player's saves with the package they replace. They look for
    /// this one name, so no build of ours may have it again.
    #[test]
    fn old_launchers_find_no_build_under_the_new_name() {
        assert_ne!(FILE, FILE_BEFORE_3);
        assert_eq!(FILE_BEFORE_3, "romevi-client-windows.zip");
        let of = |file: &str| {
            let list = [entry("release", "client", file, &"ab".repeat(32))];
            newest_client(&serde_json::to_vec(&list).unwrap(), Channel::Release).unwrap()
        };
        for file in [FILE, FILE_BEFORE_3] {
            assert_eq!(of(file).unwrap().file, file);
        }
        assert_eq!(of("other.zip"), None);
    }

    #[test]
    fn only_a_build_signed_for_its_channel_is_installed() {
        let key = crate::net::release_manifest::testing::TestKey::new();
        let (public, sha256) = (key.public(), "ab".repeat(32));
        let build = Build {
            id: "one".into(),
            version: "0.1.4".into(),
            size: 10,
            sha256: sha256.clone(),
            file: FILE.into(),
        };
        let manifest = key.sign(&serde_json::json!({
            "format": 1, "product": PRODUCT, "channel": "release", "platform": "windows",
            "version": "0.1.4", "package": { "name": FILE, "size": 10, "sha256": sha256 },
        }));
        let of = |manifest: Option<&String>, channel, keys: &[&str]| {
            signed(manifest.cloned(), &build, channel, keys)
        };
        let keys: &[&str] = &[&public];
        assert_eq!(
            of(Some(&manifest), Channel::Release, keys),
            Ok(manifest.clone())
        );
        assert!(of(Some(&manifest), Channel::Dev, keys).is_err());
        assert!(of(None, Channel::Release, keys).is_err());
        let another = crate::net::release_manifest::testing::TestKey::new().public();
        assert!(of(Some(&manifest), Channel::Release, &[&another]).is_err());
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
            pick(&bytes, PRODUCT, FILE, Channel::Release)
                .unwrap()
                .unwrap()
                .id,
            "release-client"
        );
        assert_eq!(
            pick(&bytes, PRODUCT, FILE, Channel::Dev)
                .unwrap()
                .unwrap()
                .id,
            "dev-client"
        );
        // Another file name, or a broken checksum, is not this package.
        let other = serde_json::to_vec(&serde_json::json!([
            entry("release", "client", "other.zip", &sha),
            entry("dev", "client", FILE, "nothex"),
        ]))
        .unwrap();
        assert_eq!(pick(&other, PRODUCT, FILE, Channel::Release).unwrap(), None);
        assert_eq!(pick(&other, PRODUCT, FILE, Channel::Dev).unwrap(), None);
        assert!(pick(b"<html>", PRODUCT, FILE, Channel::Release).is_err());
    }

    #[test]
    fn versions_are_plain() {
        assert!(valid_version("0.1.18"));
        assert!(!valid_version("../x"));
        assert!(!valid_version(""));
    }
}
