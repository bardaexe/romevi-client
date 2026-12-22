// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A downloaded launcher against its signed manifest ([`crate::net::release_manifest`]), before
//! it takes this one's place.

use super::{get, Fetched, Release, ASSET, PLATFORM};
use crate::core::brand::{portal_url, RELEASE_KEYS};
use crate::net::release_manifest::{check, of_answer, Wanted};

/// Refuses a download that is not what its manifest says. One without a manifest is taken on
/// the portal's size and SHA-256, already checked.
pub(super) fn confirm(release: &Release) -> Result<(), String> {
    if RELEASE_KEYS.is_empty() {
        return Ok(());
    }
    let url = format!("{}/api/v1/downloads/{}/manifest", portal_url(), release.id);
    let manifest = match get(&url) {
        Ok(Fetched::Bytes(bytes)) => of_answer(&bytes),
        Ok(Fetched::Limited(_)) | Err(_) => None,
    };
    check(manifest, &wanted(release), RELEASE_KEYS).map(|_| ())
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
    use crate::net::release_manifest::Checked;

    #[test]
    fn a_launcher_signed_for_this_system_is_taken_and_a_changed_one_refused() {
        let key = TestKey::new();
        let public = key.public();
        let mut release = super::super::release_fixture("2.6.0");
        let sha256 = &release.sha256;
        let manifest = key.sign(&serde_json::json!({
            "format": 1, "product": "launcher", "channel": "release", "platform": PLATFORM, "version": "2.6.0",
            "package": { "name": ASSET, "size": 1, "sha256": sha256 },
            "files": [{ "path": ASSET, "sha256": sha256 }],
        }));
        let taken = check(Some(manifest.clone()), &wanted(&release), &[&public]);
        assert!(matches!(taken, Ok(Checked::Official(_))));
        release.sha256 = "cd".repeat(32);
        assert!(check(Some(manifest), &wanted(&release), &[&public]).is_err());
    }
}
