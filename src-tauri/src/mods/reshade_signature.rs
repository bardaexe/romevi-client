// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! ReShade's DLL is taken only with ReShade's own signature. Its certificate is one it made itself, so
//! Windows does not know it; it is the same for every version since 2019 and good until 2040. A new
//! version needs no change here, a new certificate does.

use std::path::Path;

/// The SHA-256 of ReShade's certificate (`CN=ReShade, E=info@reshade.me`).
const CERTIFICATE: &str = "445802bcb04e18e4ee6aadc00fb79ac39a17cb5f57b2b34dd69fed9383395790";

/// Gives `dll` back when ReShade signed it. Windows looks at files only, so it lies in `store` for
/// the look; nothing loads it from there.
pub(super) fn signed(store: &Path, dll: Vec<u8>) -> Result<Vec<u8>, String> {
    let failed = |error: std::io::Error| msg!("Could not change ReShade's files: {error}");
    std::fs::create_dir_all(store).map_err(failed)?;
    let file = store.join(format!("unchecked-{}.bin", std::process::id()));
    let written = std::fs::write(&file, &dll);
    let certificate = crate::platform::signing_certificate(&file);
    let _ = std::fs::remove_file(&file);
    written.map_err(failed)?;
    if certificate.is_some_and(|found| super::reshade::sha256(&found) == CERTIFICATE) {
        Ok(dll)
    } else {
        Err(
            msg_str!("The download from reshade.me is not signed by ReShade: nothing was kept.")
                .into(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of the test's own.
    fn store(name: &str) -> std::path::PathBuf {
        let name = format!("romevi-reshade-{name}-{}", std::process::id());
        std::env::temp_dir().join(name)
    }

    #[test]
    fn a_dll_reshade_did_not_sign_is_refused_and_not_kept() {
        let store = store("unsigned");
        assert!(signed(&store, b"MZ no signature".to_vec()).is_err());
        assert_eq!(std::fs::read_dir(&store).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&store);
    }

    /// ReShade's own DLL is taken, and refused with one byte changed. ReShade is not shipped here:
    /// `ROMEVI_TEST_RESHADE_DLL` names a `ReShade64.dll` out of its setup.
    #[test]
    #[ignore = "needs a ReShade64.dll"]
    fn reshades_own_dll_is_taken_until_it_is_changed() {
        let store = store("own");
        let file = std::env::var_os("ROMEVI_TEST_RESHADE_DLL").expect("the DLL's path");
        let mut dll = std::fs::read(file).unwrap();
        assert!(signed(&store, dll.clone()).is_ok());
        let middle = dll.len() / 2;
        dll[middle] ^= 1;
        assert!(signed(&store, dll).is_err());
        let _ = std::fs::remove_dir_all(&store);
    }
}
