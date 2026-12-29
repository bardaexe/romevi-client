// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A downloaded launcher against its signed manifest ([`crate::net::release_manifest`]), before
//! it takes this one's place.

use super::{get, limit_message, Fetched, Release, ASSET, PLATFORM};
use crate::core::brand::{portal_url, RELEASE_KEYS};
use crate::net::release_manifest::{check, of_answer, Checked, Wanted};

/// Refuses a download that is not signed as this version: the program that takes this one's
/// place is never believed on the portal's word alone.
pub(super) fn confirm(release: &Release) -> Result<(), String> {
    let url = format!("{}/api/v1/downloads/{}/manifest", portal_url(), release.id);
    let manifest = match get(&url)? {
        Fetched::Bytes(bytes) => of_answer(&bytes),
        Fetched::Limited(until) => {
            return Err(limit_message(until, crate::net::github::now()));
        }
    };
    signed(manifest, release, RELEASE_KEYS)
}

fn signed(manifest: Option<String>, release: &Release, keys: &[&str]) -> Result<(), String> {
    match check(manifest, &wanted(release), keys)? {
        Checked::Official(_) => Ok(()),
        Checked::Unconfirmed(_) => Err(msg_str!(
            "This update is not signed with a key this launcher knows, so it was not used. Download it from the portal."
        )
        .into()),
    }
}

fn wanted(release: &Release) -> Wanted<'_> {
    Wanted {
        product: "launcher",
        channel: "release",
        platform: PLATFORM,
        version: &release.tag_name,
        name: ASSET,
        size: release.size,
        sha256: &release.sha256,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::release_manifest::testing::TestKey;

    #[test]
    fn only_a_launcher_signed_for_this_system_is_taken() {
        let key = TestKey::new();
        let public = key.public();
        let mut release = super::super::release_fixture("2.6.0");
        let sha256 = &release.sha256;
        let manifest = key.sign(&serde_json::json!({
            "format": 1, "product": "launcher", "channel": "release", "platform": PLATFORM, "version": "2.6.0",
            "package": { "name": ASSET, "size": 1, "sha256": sha256 },
            "files": [{ "path": ASSET, "sha256": sha256 }],
        }));
        assert_eq!(signed(Some(manifest.clone()), &release, &[&public]), Ok(()));
        let another = TestKey::new().public();
        assert!(signed(Some(manifest.clone()), &release, &[&another]).is_err());
        assert!(signed(None, &release, &[&public]).is_err());
        release.sha256 = "cd".repeat(32);
        assert!(signed(Some(manifest), &release, &[&public]).is_err());
    }
}
