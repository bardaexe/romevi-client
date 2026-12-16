// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The signed feeds: which build each channel (Release, Beta, Alpha, Dev) offers, and which
//! launcher is current. Ported from the old Electron launcher's `release-feed.cjs` (schema 1) and
//! extended with channels (schema 2).
//!
//! # Where they are
//!
//! `<base>/Channels/<channel>/latest.json` for a channel's build and `<base>/Launcher/latest.json`
//! for the launcher, served by the operator's host (romevi-server's `updates.rs`). The Dev feed
//! and its downloads ask for a download token (`Authorization: Bearer <token>`), which the
//! account server gives only to members.
//!
//! # What one says
//!
//! `latest.json` is an envelope, `{ "payload": <base64>, "signature": <base64> }`: an Ed25519
//! signature, made by the operator's offline key, over the payload's bytes. The payload is JSON:
//!
//! ```json
//! { "schema": 2, "product": "build", "channel": "beta", "version": "0.1.16-beta.2",
//!   "serial": 41, "file": "romevi-beta-0.1.16-beta.2.zip", "size": 123456789,
//!   "digest": "sha256:<64 hex>", "expires": 1767225600, "published": 1765497600,
//!   "minimumLauncher": "3.0.0", "protocol": 10, "notes": "…" }
//! ```
//!
//! Nothing in it is trusted until the signature checks out against the key built into the
//! launcher. Then: the product and channel must be the ones asked for (a Beta file can't be
//! served as Release), the file name must be the one the version gives (so the host can't point
//! the launcher at another file), it must not have expired (an old, signed feed can't be
//! replayed forever), and its serial must not be lower than the last one this PC accepted for that
//! feed ([`Serials`]), so a host can't roll a player back to an older signed build.
//!
//! The download is then checked against `size` and `digest` (download.rs's and release.rs's
//! readers do the same for theirs), so the host only ever carries bytes the key signed for.

use ring::signature::{UnparsedPublicKey, ED25519};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// HTTP status: the feed needs a sign-in.
const UNAUTHORIZED: u16 = 401;
/// HTTP status: the feed is not for this sign-in.
const FORBIDDEN: u16 = 403;
/// HTTP status: no such feed (nothing released there yet).
const NOT_FOUND: u16 = 404;
/// An Ed25519 public key, in bytes.
const KEY_LEN: usize = 32;
/// An Ed25519 signature, in bytes.
const SIGNATURE_LEN: usize = 64;
/// The longest base64 signature an envelope may carry, in characters.
const SIGNATURE_TEXT_MAX: usize = 100;
/// A key or SHA-256 in hex is this many characters.
const HEX_LEN: usize = 64;
/// Hex digits per byte.
const HEX_DIGITS_PER_BYTE: usize = 2;
/// Base64 turns each group of this many bytes into [`GROUP_CHARS`] characters.
const GROUP_BYTES: usize = 3;
/// Characters a group of bytes becomes in base64.
const GROUP_CHARS: usize = 4;
/// Bits one base64 character holds.
const CHAR_BITS: u32 = 6;
/// Base64 pads a group with at most this many `=`.
const MAX_PADDING: usize = 2;
/// The standard base64 alphabet.
const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// `MAJOR.MINOR.PATCH`: the numbers of a version's core.
const VERSION_CORE_PARTS: usize = 3;
/// The longest version, in bytes.
const VERSION_MAX_LEN: usize = 64;
/// The most digits of one number in a version.
const VERSION_NUMBER_MAX_DIGITS: usize = 9;

/// The update feed.
pub(crate) const FEED_HTTP: crate::net::http::Http = crate::net::http::Http::total(15).redirects(0);

/// The payload's schema version this launcher reads.
const SCHEMA: u32 = 2;
/// The largest `latest.json` read.
const MAX_ENVELOPE: u64 = 16 * 1024;
/// The largest payload, before base64.
const MAX_PAYLOAD: usize = 12_000;
/// The largest build package: the runtime and the framework, with headroom.
pub(crate) const MAX_BUILD: u64 = 4 * 1024 * 1024 * 1024;
/// The largest launcher download.
pub(crate) const MAX_LAUNCHER: u64 = 1024 * 1024 * 1024;
/// Release notes are cut to this many characters.
const MAX_NOTES: usize = 4096;

/// A build channel. A player follows any of them side by side; Dev only with a member account.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Channel {
    Release,
    Beta,
    Alpha,
    Dev,
}

impl Channel {
    /// In the order the library lists them: the safest first.
    pub(crate) const ALL: [Channel; 4] = [
        Channel::Release,
        Channel::Beta,
        Channel::Alpha,
        Channel::Dev,
    ];

    pub(crate) fn id(self) -> &'static str {
        match self {
            Channel::Release => "release",
            Channel::Beta => "beta",
            Channel::Alpha => "alpha",
            Channel::Dev => "dev",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == text)
    }

    /// Whether its feed and downloads need a member's download token.
    pub(crate) fn members_only(self) -> bool {
        self == Channel::Dev
    }
}

/// What a feed is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Product {
    /// A channel's build: the runtime and the framework, in one package.
    Build(Channel),
    /// The launcher itself.
    Launcher,
}

impl Product {
    fn id(self) -> &'static str {
        match self {
            Product::Build(_) => "build",
            Product::Launcher => "launcher",
        }
    }

    /// The feed's folder under the base address.
    fn folder(self) -> String {
        match self {
            Product::Build(channel) => format!("Channels/{}", channel.id()),
            Product::Launcher => "Launcher".to_owned(),
        }
    }

    /// The only file name a payload for `version` may name.
    fn file_name(self, version: &str) -> String {
        match self {
            Product::Build(channel) => format!("romevi-{}-{version}.zip", channel.id()),
            Product::Launcher => format!("romevi-{version}.exe"),
        }
    }

    fn max_size(self) -> u64 {
        match self {
            Product::Build(_) => MAX_BUILD,
            Product::Launcher => MAX_LAUNCHER,
        }
    }

    /// The key [`Serials`] keeps this feed's last serial under.
    fn serial_key(self) -> String {
        match self {
            Product::Build(channel) => format!("build/{}", channel.id()),
            Product::Launcher => "launcher".to_owned(),
        }
    }
}

/// Where the feeds are and the key that signs them.
#[derive(Clone, Debug)]
pub(crate) struct Config {
    /// Ends with `/`.
    pub base: url::Url,
    /// The raw 32-byte Ed25519 public key.
    pub key: [u8; KEY_LEN],
}

impl Config {
    /// `base` must be http(s), with no user, query or fragment.
    pub(crate) fn new(base: &str, key_hex: &str) -> Result<Self, String> {
        let mut base =
            url::Url::parse(base.trim()).map_err(|_| "The update host is not set.".to_owned())?;
        if !matches!(base.scheme(), "http" | "https")
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return Err("The update host is not set.".to_owned());
        }
        if !base.path().ends_with('/') {
            let path = format!("{}/", base.path());
            base.set_path(&path);
        }
        let key = parse_key(key_hex).ok_or_else(|| "The update key is not set.".to_owned())?;
        Ok(Config { base, key })
    }

    fn feed_url(&self, product: Product) -> url::Url {
        self.base
            .join(&format!("{}/latest.json", product.folder()))
            .expect("a fixed relative path joins")
    }

    fn file_url(&self, product: Product, file: &str) -> url::Url {
        self.base
            .join(&format!("{}/{file}", product.folder()))
            .expect("a checked file name joins")
    }
}

/// 64 hex digits, the raw key; or the old client's PEM/base64 SPKI (`MCowBQYDK2VwAyEA…`).
fn parse_key(text: &str) -> Option<[u8; KEY_LEN]> {
    let text = text.trim();
    if text.len() == HEX_LEN {
        return hex32(text);
    }
    let body: String = text
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect::<String>()
        .replace("\\n", "");
    let der = base64_decode(body.trim())?;
    // An Ed25519 SubjectPublicKeyInfo: this 12-byte prefix, then the key.
    const SPKI: [u8; 12] = [
        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
    ];
    (der.len() == SPKI.len() + KEY_LEN && der[..SPKI.len()] == SPKI)
        .then(|| der[SPKI.len()..].try_into().unwrap())
}

fn hex32(text: &str) -> Option<[u8; KEY_LEN]> {
    if text.len() != HEX_LEN || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; KEY_LEN];
    for (i, byte) in out.iter_mut().enumerate() {
        let at = i * HEX_DIGITS_PER_BYTE;
        *byte = u8::from_str_radix(&text[at..at + HEX_DIGITS_PER_BYTE], 16).ok()?;
    }
    Some(out)
}

/// Standard base64 with padding; None on anything else.
pub(crate) fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let value = |character: u8| -> Option<u32> {
        let index = BASE64_ALPHABET
            .iter()
            .position(|&known| known == character)?;
        u32::try_from(index).ok()
    };
    let bytes = text.as_bytes();
    if bytes.is_empty() || bytes.len() % GROUP_CHARS != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / GROUP_CHARS * GROUP_BYTES);
    for (index, chunk) in bytes.chunks(GROUP_CHARS).enumerate() {
        let last = index == bytes.len() / GROUP_CHARS - 1;
        let pad = chunk.iter().rev().take_while(|&&c| c == b'=').count();
        if pad > MAX_PADDING || (pad > 0 && !last) {
            return None;
        }
        let mut bits = 0u32;
        for &character in &chunk[..GROUP_CHARS - pad] {
            bits = (bits << CHAR_BITS) | value(character)?;
        }
        bits <<= CHAR_BITS * pad as u32;
        let [_, three @ ..] = bits.to_be_bytes();
        out.extend_from_slice(&three[..GROUP_BYTES - pad]);
    }
    Some(out)
}

/// A release a feed offers, once its signature and rules checked out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Release {
    pub channel: Option<Channel>,
    pub version: String,
    pub serial: u64,
    pub file: String,
    /// Where it downloads from: the base address, the feed's folder, the file.
    pub url: String,
    pub size: u64,
    /// The SHA-256 of the download, 64 lower-case hex digits.
    pub sha256: String,
    /// Unix seconds; 0 when the feed didn't say.
    pub published: u64,
    /// The oldest launcher that may install it.
    pub minimum_launcher: Option<String>,
    /// The game protocol the build speaks (protocol 10 today); None when the feed didn't say.
    pub protocol: Option<u32>,
    pub notes: String,
}

#[derive(Deserialize)]
struct Envelope {
    payload: String,
    signature: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Payload {
    schema: u32,
    product: String,
    #[serde(default)]
    channel: Option<String>,
    version: String,
    serial: u64,
    file: String,
    size: u64,
    digest: String,
    /// Unix seconds.
    expires: u64,
    #[serde(default)]
    published: u64,
    #[serde(default)]
    minimum_launcher: Option<String>,
    #[serde(default)]
    protocol: Option<u32>,
    #[serde(default)]
    notes: Option<String>,
}

/// Checks a `latest.json` envelope for `product` and returns what it offers.
pub(crate) fn verify(
    bytes: &[u8],
    config: &Config,
    product: Product,
    now: u64,
) -> Result<Release, String> {
    let invalid = || "The update feed is invalid.".to_owned();
    let envelope: Envelope = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    if envelope.payload.len() > MAX_PAYLOAD * GROUP_CHARS / GROUP_BYTES + GROUP_CHARS
        || envelope.signature.len() > SIGNATURE_TEXT_MAX
    {
        return Err(invalid());
    }
    let payload = base64_decode(&envelope.payload).ok_or_else(invalid)?;
    let signature = base64_decode(&envelope.signature).ok_or_else(invalid)?;
    if signature.len() != SIGNATURE_LEN
        || UnparsedPublicKey::new(&ED25519, &config.key)
            .verify(&payload, &signature)
            .is_err()
    {
        return Err("The update feed's signature does not match this launcher's key.".to_owned());
    }
    let value: Payload = serde_json::from_slice(&payload).map_err(|_| invalid())?;
    let rules = || "The signed update feed breaks its rules or has expired.".to_owned();
    let channel = value.channel.as_deref().map(Channel::parse);
    let channel_ok = match product {
        Product::Build(wanted) => channel == Some(Some(wanted)),
        Product::Launcher => channel.is_none(),
    };
    let digest = value.digest.strip_prefix("sha256:").filter(|hex| {
        hex.len() == HEX_LEN
            && hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    });
    if value.schema != SCHEMA
        || value.product != product.id()
        || !channel_ok
        || parse_version(&value.version).is_none()
        || value.serial == 0
        || value.size == 0
        || value.size > product.max_size()
        || digest.is_none()
        || value.file != product.file_name(&value.version)
        || value.expires <= now
        || value
            .minimum_launcher
            .as_deref()
            .is_some_and(|v| parse_version(v).is_none())
    {
        return Err(rules());
    }
    let mut notes: String = value
        .notes
        .unwrap_or_default()
        .chars()
        .take(MAX_NOTES)
        .collect();
    notes.retain(|c| c != '\0');
    Ok(Release {
        channel: channel.flatten(),
        url: config.file_url(product, &value.file).to_string(),
        version: value.version,
        serial: value.serial,
        file: value.file,
        size: value.size,
        sha256: digest.unwrap().to_owned(),
        published: value.published,
        minimum_launcher: value.minimum_launcher,
        protocol: value.protocol,
        notes,
    })
}

/// Reads a feed. `Ok(None)`: the host has no release on it yet (404). `token` is the member's
/// download token, sent for the Dev channel only.
pub(crate) fn fetch(
    config: &Config,
    product: Product,
    token: Option<&str>,
    now: u64,
) -> Result<Option<Release>, String> {
    let agent = FEED_HTTP.agent();
    let mut request = agent
        .request_url("GET", &config.feed_url(product))
        .set("Cache-Control", "no-cache");
    if let (Product::Build(channel), Some(token)) = (product, token) {
        if channel.members_only() {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
    }
    let response = match request.call() {
        Ok(response) => response,
        Err(ureq::Error::Status(NOT_FOUND, _)) => return Ok(None),
        Err(ureq::Error::Status(UNAUTHORIZED | FORBIDDEN, _)) => {
            return Err("This channel is for members. Sign in with a member account.".to_owned())
        }
        Err(ureq::Error::Status(code, _)) => {
            return Err(format!("The update host answered HTTP {code}."))
        }
        Err(error) => {
            return Err(format!(
                "The update host could not be reached: {}.",
                error.kind()
            ))
        }
    };
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_ENVELOPE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("The update feed could not be read: {e}."))?;
    if bytes.len() as u64 > MAX_ENVELOPE {
        return Err("The update feed is too large.".to_owned());
    }
    verify(&bytes, config, product, now).map(Some)
}

/// `MAJOR.MINOR.PATCH`, optionally `-` and dot-separated identifiers (`0.1.16-beta.2`). Numbers
/// have no leading zeros, as in SemVer.
pub(crate) fn parse_version(text: &str) -> Option<([u64; VERSION_CORE_PARTS], Vec<&str>)> {
    if text.len() > VERSION_MAX_LEN {
        return None;
    }
    let (core, pre) = match text.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (text, None),
    };
    let number = |part: &str| -> Option<u64> {
        (!part.is_empty()
            && part.len() <= VERSION_NUMBER_MAX_DIGITS
            && part.bytes().all(|b| b.is_ascii_digit())
            && (part == "0" || !part.starts_with('0')))
        .then(|| part.parse().ok())
        .flatten()
    };
    let mut parts = core.split('.');
    let triple = [
        number(parts.next()?)?,
        number(parts.next()?)?,
        number(parts.next()?)?,
    ];
    if parts.next().is_some() {
        return None;
    }
    let pre: Vec<&str> = match pre {
        None => Vec::new(),
        Some(pre) => {
            let ids: Vec<&str> = pre.split('.').collect();
            let ok = ids.iter().all(|id| {
                !id.is_empty()
                    && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    && !(id.bytes().all(|b| b.is_ascii_digit())
                        && id.len() > 1
                        && id.starts_with('0'))
            });
            if !ok {
                return None;
            }
            ids
        }
    };
    Some((triple, pre))
}

/// SemVer precedence. Versions that don't parse sort lowest.
pub(crate) fn compare_versions(left: &str, right: &str) -> Ordering {
    match (parse_version(left), parse_version(right)) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some((left_core, left_pre)), Some((right_core, right_pre))) => left_core
            .cmp(&right_core)
            .then_with(|| match (left_pre.is_empty(), right_pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    for (left_part, right_part) in left_pre.iter().zip(&right_pre) {
                        let order = match (left_part.parse::<u64>(), right_part.parse::<u64>()) {
                            (Ok(left_number), Ok(right_number)) => left_number.cmp(&right_number),
                            (Ok(_), Err(_)) => Ordering::Less,
                            (Err(_), Ok(_)) => Ordering::Greater,
                            (Err(_), Err(_)) => left_part.cmp(right_part),
                        };
                        if order != Ordering::Equal {
                            return order;
                        }
                    }
                    left_pre.len().cmp(&right_pre.len())
                }
            }),
    }
}

/// The last serial this PC accepted from each feed, in `feed-serials.json`. A feed whose serial
/// is lower is refused: the host is trying to roll the player back.
pub(crate) struct Serials {
    path: PathBuf,
    seen: BTreeMap<String, u64>,
}

impl Serials {
    pub(crate) fn load(path: &Path) -> Self {
        let seen = std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Serials {
            path: path.to_owned(),
            seen,
        }
    }

    /// Accepts `release` for `product` if its serial is not lower than the last one, and
    /// remembers it.
    pub(crate) fn accept(&mut self, product: Product, release: &Release) -> Result<(), String> {
        let key = product.serial_key();
        let last = self.seen.get(&key).copied().unwrap_or(0);
        if release.serial < last {
            return Err(
                "The update feed went back to an older release; it was refused.".to_owned(),
            );
        }
        if release.serial > last {
            self.seen.insert(key, release.serial);
            self.save()?;
        }
        Ok(())
    }

    fn save(&self) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let temp = self.path.with_extension("json.new");
        std::fs::write(&temp, serde_json::to_vec_pretty(&self.seen).unwrap())
            .map_err(|e| e.to_string())?;
        std::fs::rename(&temp, &self.path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    const NOW: u64 = 1_765_497_600;

    fn keys() -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[7u8; 32]).unwrap()
    }

    fn config(pair: &Ed25519KeyPair) -> Config {
        let hex: String = pair
            .public_key()
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Config::new("https://updates.example.com/romevi", &hex).unwrap()
    }

    fn b64(bytes: &[u8]) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let group = (chunk[0] as u32) << 16
                | (*chunk.get(1).unwrap_or(&0) as u32) << 8
                | *chunk.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(T[(group >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    fn envelope(pair: &Ed25519KeyPair, payload: serde_json::Value) -> Vec<u8> {
        let bytes = serde_json::to_vec(&payload).unwrap();
        let signature = pair.sign(&bytes);
        serde_json::to_vec(
            &serde_json::json!({ "payload": b64(&bytes), "signature": b64(signature.as_ref()) }),
        )
        .unwrap()
    }

    fn beta() -> serde_json::Value {
        serde_json::json!({
            "schema": 2, "product": "build", "channel": "beta", "version": "0.1.16-beta.2",
            "serial": 41, "file": "romevi-beta-0.1.16-beta.2.zip", "size": 1000,
            "digest": format!("sha256:{}", "ab".repeat(32)), "expires": NOW + 3600,
            "minimumLauncher": "3.0.0", "protocol": 10, "notes": "Fixes"
        })
    }

    #[test]
    fn a_signed_channel_feed_is_read() {
        let pair = keys();
        let release = verify(
            &envelope(&pair, beta()),
            &config(&pair),
            Product::Build(Channel::Beta),
            NOW,
        )
        .unwrap();
        assert_eq!(release.channel, Some(Channel::Beta));
        assert_eq!(release.version, "0.1.16-beta.2");
        assert_eq!(
            release.url,
            "https://updates.example.com/romevi/Channels/beta/romevi-beta-0.1.16-beta.2.zip"
        );
        assert_eq!(release.sha256, "ab".repeat(32));
        assert_eq!(release.protocol, Some(10));
    }

    #[test]
    fn another_key_or_a_changed_payload_is_refused() {
        let pair = keys();
        let other = Ed25519KeyPair::from_seed_unchecked(&[8u8; 32]).unwrap();
        let bytes = envelope(&other, beta());
        assert!(verify(&bytes, &config(&pair), Product::Build(Channel::Beta), NOW).is_err());

        let mut tampered: serde_json::Value =
            serde_json::from_slice(&envelope(&pair, beta())).unwrap();
        let mut payload = serde_json::to_vec(&beta()).unwrap();
        payload[10] ^= 1;
        tampered["payload"] = b64(&payload).into();
        let bytes = serde_json::to_vec(&tampered).unwrap();
        assert!(verify(&bytes, &config(&pair), Product::Build(Channel::Beta), NOW).is_err());
    }

    #[test]
    fn a_feed_for_another_channel_or_product_is_refused() {
        let pair = keys();
        let bytes = envelope(&pair, beta());
        let config = config(&pair);
        assert!(verify(&bytes, &config, Product::Build(Channel::Release), NOW).is_err());
        assert!(verify(&bytes, &config, Product::Launcher, NOW).is_err());
    }

    #[test]
    fn an_expired_feed_or_a_file_name_off_the_version_is_refused() {
        let pair = keys();
        let config = config(&pair);
        let product = Product::Build(Channel::Beta);
        let mut expired = beta();
        expired["expires"] = NOW.into();
        assert!(verify(&envelope(&pair, expired), &config, product, NOW).is_err());
        let mut renamed = beta();
        renamed["file"] = "../../secret.zip".into();
        assert!(verify(&envelope(&pair, renamed), &config, product, NOW).is_err());
        let mut huge = beta();
        huge["size"] = (MAX_BUILD + 1).into();
        assert!(verify(&envelope(&pair, huge), &config, product, NOW).is_err());
    }

    #[test]
    fn the_launcher_feed_has_no_channel() {
        let pair = keys();
        let payload = serde_json::json!({
            "schema": 2, "product": "launcher", "version": "3.0.1", "serial": 3,
            "file": "romevi-3.0.1.exe", "size": 5, "digest": format!("sha256:{}", "00".repeat(32)),
            "expires": NOW + 1
        });
        let release = verify(
            &envelope(&pair, payload),
            &config(&pair),
            Product::Launcher,
            NOW,
        )
        .unwrap();
        assert_eq!(release.channel, None);
        assert_eq!(
            release.url,
            "https://updates.example.com/romevi/Launcher/romevi-3.0.1.exe"
        );
    }

    #[test]
    fn the_old_client_s_pem_key_is_read() {
        let pem = "-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEAIQ7ffirsotTNCBfcPLDPr9ijBh+AozWFFEI1FX5S1HM=\n-----END PUBLIC KEY-----";
        let key = parse_key(pem).unwrap();
        assert_eq!(key[0], 0x21);
        assert!(parse_key("not a key").is_none());
    }

    #[test]
    fn versions_follow_semver_precedence() {
        let ordered = [
            "0.1.9",
            "0.1.16-alpha.1",
            "0.1.16-alpha.2",
            "0.1.16-beta",
            "0.1.16-beta.2",
            "0.1.16-beta.11",
            "0.1.16",
            "1.0.0",
        ];
        for pair in ordered.windows(2) {
            assert_eq!(
                compare_versions(pair[0], pair[1]),
                Ordering::Less,
                "{} < {}",
                pair[0],
                pair[1]
            );
        }
        for bad in [
            "1.0",
            "01.0.0",
            "1.0.0-",
            "1.0.0-a..b",
            "v1.0.0",
            "1.0.0-00",
        ] {
            assert!(parse_version(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_lower_serial_is_refused_and_the_highest_is_kept() {
        let dir = std::env::temp_dir().join(format!("romevi-serials-{}", std::process::id()));
        let path = dir.join("feed-serials.json");
        let _ = std::fs::remove_dir_all(&dir);
        let pair = keys();
        let product = Product::Build(Channel::Beta);
        let release = verify(&envelope(&pair, beta()), &config(&pair), product, NOW).unwrap();
        let mut serials = Serials::load(&path);
        serials.accept(product, &release).unwrap();
        let older = Release {
            serial: 40,
            ..release.clone()
        };
        assert!(Serials::load(&path).accept(product, &older).is_err());
        // Another channel's serials are its own.
        assert!(Serials::load(&path)
            .accept(Product::Build(Channel::Alpha), &older)
            .is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn base64_reads_what_it_should_and_nothing_else() {
        assert_eq!(base64_decode("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(base64_decode("aGk=").unwrap(), b"hi");
        assert!(base64_decode("aGk").is_none());
        assert!(base64_decode("a=Gk").is_none());
        assert!(base64_decode("").is_none());
    }
}
