// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A release's signed manifest: the portal's statement of which build a download is, its
//! SHA-256, and the files inside with theirs (`GET /api/v1/downloads/{id}/manifest`). It is a
//! compact JWS (RFC 7515, `alg` EdDSA), checked against the keys built into this launcher
//! ([`crate::core::brand::RELEASE_KEYS`]), so the portal's answer alone is not enough to pass a
//! file off as a release.
//!
//! A manifest signed with one of those keys that does not name the download refuses it. A
//! release without a manifest, or one signed with a key this launcher does not know, installs on
//! the portal's size and SHA-256 as before, and is said not to be confirmed: an older launcher
//! can always update past a new key.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::signature::{UnparsedPublicKey, ED25519};
use serde::Deserialize;

/// The manifest's `typ`, as the portal writes it.
const MANIFEST_TYPE: &str = "romevi-release-manifest+jws";
/// The form of the payload this launcher reads.
const MANIFEST_FORMAT: u32 = 1;
/// The largest answer read with a manifest in it, in bytes.
pub(crate) const ANSWER_MAX: u64 = 8 * 1024 * 1024;
/// Bytes of an Ed25519 public key.
const KEY_BYTES: usize = 32;
/// Bytes of a public key's SHA-256 that make its id, as the portal makes it.
const KEY_ID_BYTES: usize = 8;

/// One file of a build.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct File {
    /// Relative to the package's root, with `/`.
    pub path: String,
    /// 64 hex digits.
    pub sha256: String,
}

/// The file a release is downloaded as.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub(crate) struct Package {
    pub name: String,
    pub size: u64,
    /// 64 hex digits.
    pub sha256: String,
}

/// What a manifest says, once its signature checked out.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Manifest {
    format: u32,
    pub product: String,
    pub channel: String,
    pub platform: String,
    pub version: String,
    /// Empty in one made on this PC, which names no download.
    #[serde(default)]
    pub package: Package,
    /// The files inside; None when the package does not list them.
    #[serde(default)]
    pub files: Option<Vec<File>>,
}

/// The download a manifest must name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wanted<'a> {
    pub product: &'a str,
    pub channel: &'a str,
    pub platform: &'a str,
    pub version: &'a str,
    pub name: &'a str,
    pub size: u64,
    /// The SHA-256 the download was checked against, 64 hex digits.
    pub sha256: &'a str,
}

/// What checking a release came to. A release that must not be used is an error instead.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Checked {
    /// The manifest is signed with one of the launcher's keys and names this download. The
    /// text is the manifest as signed, to keep beside the build.
    Official(String),
    /// Nothing confirms the release, and nothing speaks against it.
    Unconfirmed(Unconfirmed),
}

/// Why a release is not confirmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unconfirmed {
    /// This launcher carries no release key.
    NoKey,
    /// The portal gave no manifest.
    NoManifest,
    /// It is signed with a key this launcher does not carry.
    UnknownKey,
}

impl Unconfirmed {
    /// For the job's log.
    pub(crate) fn reason(self) -> &'static str {
        match self {
            Unconfirmed::NoKey => "this launcher carries no release key yet",
            Unconfirmed::NoManifest => "it has no signed manifest",
            Unconfirmed::UnknownKey => {
                "its manifest is signed with a key this launcher does not know"
            }
        }
    }
}

/// Why a manifest was not read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    UnknownKey,
    /// Not a manifest, or its signature is wrong.
    Invalid,
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    typ: String,
    kid: String,
}

#[derive(Deserialize)]
struct Answer {
    manifest: String,
}

/// The manifest in the portal's answer; None when it is not one.
pub(crate) fn of_answer(bytes: &[u8]) -> Option<String> {
    serde_json::from_slice::<Answer>(bytes)
        .ok()
        .map(|answer| answer.manifest)
}

fn decode(text: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(text).ok()
}

/// The key (base64url, as the portal's key set gives its `x`) with this id, among `keys`.
fn key_with_id(keys: &[&str], id: &str) -> Option<Vec<u8>> {
    keys.iter()
        .filter_map(|key| decode(key).filter(|key| key.len() == KEY_BYTES))
        .find(|key| {
            let digest = ring::digest::digest(&ring::digest::SHA256, key);
            let hex: String = digest.as_ref()[..KEY_ID_BYTES]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            hex == id
        })
}

/// Checks the signature of `text`, a compact JWS of type `typ`, against `keys`: what it says.
pub(crate) fn signed(text: &str, typ: &str, keys: &[&str]) -> Result<Vec<u8>, Refused> {
    let (input, signature) = text.trim().rsplit_once('.').ok_or(Refused::Invalid)?;
    let (header, payload) = input.split_once('.').ok_or(Refused::Invalid)?;
    let header: Header = decode(header)
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or(Refused::Invalid)?;
    if header.alg != "EdDSA" || header.typ != typ {
        return Err(Refused::Invalid);
    }
    let key = key_with_id(keys, &header.kid).ok_or(Refused::UnknownKey)?;
    let signature = decode(signature).ok_or(Refused::Invalid)?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(input.as_bytes(), &signature)
        .map_err(|_| Refused::Invalid)?;
    decode(payload).ok_or(Refused::Invalid)
}

/// Checks a manifest's signature against `keys` and reads it.
pub(crate) fn open(manifest: &str, keys: &[&str]) -> Result<Manifest, Refused> {
    serde_json::from_slice::<Manifest>(&signed(manifest, MANIFEST_TYPE, keys)?)
        .ok()
        .filter(|manifest| manifest.format == MANIFEST_FORMAT)
        .ok_or(Refused::Invalid)
}

/// Whether the manifest is of exactly this download.
pub(crate) fn names(manifest: &Manifest, wanted: &Wanted) -> bool {
    manifest.product == wanted.product
        && manifest.channel == wanted.channel
        && manifest.platform == wanted.platform
        && manifest.version == wanted.version
        && manifest.package.name == wanted.name
        && manifest.package.size == wanted.size
        && manifest.package.sha256.eq_ignore_ascii_case(wanted.sha256)
}

/// Checks a download, already checked against the portal's size and SHA-256, against its
/// manifest. An error is a release that must not be used: signed wrongly, or for another file.
pub(crate) fn check(
    manifest: Option<String>,
    wanted: &Wanted,
    keys: &[&str],
) -> Result<Checked, String> {
    if keys.is_empty() {
        return Ok(Checked::Unconfirmed(Unconfirmed::NoKey));
    }
    let Some(text) = manifest else {
        return Ok(Checked::Unconfirmed(Unconfirmed::NoManifest));
    };
    match open(&text, keys) {
        Ok(manifest) if names(&manifest, wanted) => Ok(Checked::Official(text)),
        Err(Refused::UnknownKey) => Ok(Checked::Unconfirmed(Unconfirmed::UnknownKey)),
        Ok(_) | Err(Refused::Invalid) => Err(msg_str!(
            "The download is not the one ROME VI signed, so it was not used. Try again, or download it from the portal."
        )
        .into()),
    }
}

/// A release key made for a test, and what it signs.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    pub(crate) struct TestKey(Ed25519KeyPair);

    impl TestKey {
        /// A new key each time.
        pub(crate) fn new() -> Self {
            let random = ring::rand::SystemRandom::new();
            let document = Ed25519KeyPair::generate_pkcs8(&random).unwrap();
            Self(Ed25519KeyPair::from_pkcs8(document.as_ref()).unwrap())
        }

        /// As the launcher's list holds it.
        pub(crate) fn public(&self) -> String {
            URL_SAFE_NO_PAD.encode(self.0.public_key().as_ref())
        }

        pub(crate) fn sign_as(&self, typ: &str, payload: &serde_json::Value) -> String {
            let digest = ring::digest::digest(&ring::digest::SHA256, self.0.public_key().as_ref());
            let id: String = digest.as_ref()[..KEY_ID_BYTES]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            let header = serde_json::json!({ "alg": "EdDSA", "typ": typ, "kid": id });
            let input = format!(
                "{}.{}",
                URL_SAFE_NO_PAD.encode(header.to_string()),
                URL_SAFE_NO_PAD.encode(payload.to_string())
            );
            let signature = URL_SAFE_NO_PAD.encode(self.0.sign(input.as_bytes()));
            format!("{input}.{signature}")
        }

        pub(crate) fn sign(&self, payload: &serde_json::Value) -> String {
            self.sign_as(MANIFEST_TYPE, payload)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::TestKey;
    use super::*;
    use serde_json::{json, Value};

    const SHA: &str = "ab54a98ceb1f0ad2ab54a98ceb1f0ad2ab54a98ceb1f0ad2ab54a98ceb1f0ad2";

    fn payload() -> Value {
        json!({ "format": 1, "product": "client", "channel": "release", "platform": "windows", "version": "0.1.4",
            "package": { "name": "client.zip", "size": 10, "sha256": SHA },
            "files": [{ "path": "bin/launch.ps1", "sha256": SHA }] })
    }

    fn wanted() -> Wanted<'static> {
        Wanted {
            product: "client",
            channel: "release",
            platform: "windows",
            version: "0.1.4",
            name: "client.zip",
            size: 10,
            sha256: SHA,
        }
    }

    #[test]
    fn a_signed_release_is_confirmed_and_its_files_read() {
        let key = TestKey::new();
        let text = key.sign(&payload());
        let public = key.public();
        assert_eq!(
            check(Some(text.clone()), &wanted(), &[&public]).unwrap(),
            Checked::Official(text.clone())
        );
        let manifest = open(&text, &[&public]).unwrap();
        assert_eq!(manifest.files.unwrap()[0].path, "bin/launch.ps1");
    }

    #[test]
    fn a_manifest_of_another_download_refuses_it() {
        let key = TestKey::new();
        let public = key.public();
        for (field, value) in [
            ("/product", json!("launcher")),
            ("/channel", json!("dev")),
            ("/platform", json!("linux")),
            ("/version", json!("0.1.3")),
            ("/package/name", json!("other.zip")),
            ("/package/size", json!(11)),
            ("/package/sha256", json!("00".repeat(32))),
            ("/format", json!(2)),
        ] {
            let mut other = payload();
            *other.pointer_mut(field).unwrap() = value;
            let signed = key.sign(&other);
            assert!(
                check(Some(signed), &wanted(), &[&public]).is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn a_changed_manifest_and_another_type_are_refused() {
        let key = TestKey::new();
        let public = key.public();
        let signed = key.sign(&payload());
        let mut parts: Vec<&str> = signed.split('.').collect();
        let changed = URL_SAFE_NO_PAD.encode(payload().to_string().replace("0.1.4", "0.1.5"));
        parts[1] = &changed;
        for text in [
            parts.join("."),
            key.sign_as("romevi-join+jwt", &payload()),
            "not a manifest".to_owned(),
            String::new(),
        ] {
            assert_eq!(open(&text, &[&public]), Err(Refused::Invalid), "{text}");
            assert!(check(Some(text), &wanted(), &[&public]).is_err());
        }
    }

    #[test]
    fn without_a_key_or_a_manifest_a_release_is_only_not_confirmed() {
        let key = TestKey::new();
        let signed = key.sign(&payload());
        let public = key.public();
        let unconfirmed = |why| Ok(Checked::Unconfirmed(why));
        assert_eq!(
            check(Some(signed.clone()), &wanted(), &[]),
            unconfirmed(Unconfirmed::NoKey)
        );
        assert_eq!(
            check(None, &wanted(), &[&public]),
            unconfirmed(Unconfirmed::NoManifest)
        );
        // The portal moved to a key this launcher is too old to know: it still updates.
        let other = TestKey::new().public();
        assert_eq!(
            check(Some(signed.clone()), &wanted(), &[&other]),
            unconfirmed(Unconfirmed::UnknownKey)
        );
        // Both keys known, while one replaces the other.
        assert!(matches!(
            check(Some(signed), &wanted(), &[&other, &public]),
            Ok(Checked::Official(_))
        ));
    }

    #[test]
    fn the_launchers_own_keys_are_whole() {
        for key in crate::core::brand::RELEASE_KEYS {
            assert_eq!(decode(key).map(|key| key.len()), Some(KEY_BYTES), "{key}");
        }
    }

    #[test]
    fn the_portals_answer_is_read() {
        assert_eq!(of_answer(br#"{"manifest":"a.b.c"}"#).unwrap(), "a.b.c");
        assert!(of_answer(br#"{"error":{"code":"x"}}"#).is_none());
    }
}
