// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The encryption of a sign-in and a lease ([`super::join`]): X25519 with the server's key
//! through HKDF-SHA256 gives one ChaCha20-Poly1305 key for both directions, the server's own
//! construction (`romevi-server` `auth.rs` and `launcher.rs`).

use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305, NONCE_LEN};
use x25519_dalek::{PublicKey, StaticSecret};

use super::join::{hex, random, unhex};

/// Bytes of an X25519 key.
pub(crate) const KEY_LEN: usize = 32;

/// One encrypted conversation with a server: our X25519 key and the AEAD key it gives with the
/// server's.
pub(crate) struct Sealed {
    pub(crate) ours: [u8; KEY_LEN],
    key: LessSafeKey,
}

/// HKDF's output length: one AEAD key.
pub(crate) struct Len32;

impl ring::hkdf::KeyType for Len32 {
    fn len(&self) -> usize {
        KEY_LEN
    }
}

impl Sealed {
    pub(crate) fn new(server_key: &str, info: &[u8]) -> Result<Self, String> {
        Self::with_secret(StaticSecret::from(random::<KEY_LEN>()?), server_key, info)
    }

    pub(crate) fn with_secret(
        mine: StaticSecret,
        server_key: &str,
        info: &[u8],
    ) -> Result<Self, String> {
        let refused = || msg_str!("This server's sign-in key is not valid.").to_string();
        let theirs: [u8; KEY_LEN] = unhex(server_key)
            .and_then(|b| b.try_into().ok())
            .ok_or_else(refused)?;
        let theirs = PublicKey::from(theirs);
        let ours = PublicKey::from(&mine).to_bytes();
        let shared = mine.diffie_hellman(&theirs);
        if !shared.was_contributory() {
            return Err(refused());
        }
        let mut salt = ours.to_vec();
        salt.extend_from_slice(theirs.as_bytes());
        let prk = ring::hkdf::Salt::new(ring::hkdf::HKDF_SHA256, &salt).extract(shared.as_bytes());
        let mut key = [0u8; 32];
        prk.expand(&[info], Len32)
            .and_then(|okm| okm.fill(&mut key))
            .map_err(|_| refused())?;
        let key = UnboundKey::new(&CHACHA20_POLY1305, &key).map_err(|_| refused())?;
        Ok(Self {
            ours,
            key: LessSafeKey::new(key),
        })
    }

    /// `(nonce hex, sealed hex)`.
    pub(crate) fn seal(&self, clear: &[u8]) -> Result<(String, String), String> {
        let nonce = random::<NONCE_LEN>()?;
        let mut buffer = clear.to_vec();
        self.key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::empty(),
                &mut buffer,
            )
            .map_err(|_| msg_str!("Could not join the server.").to_string())?;
        Ok((hex(&nonce), hex(&buffer)))
    }

    pub(crate) fn open(&self, nonce: &str, sealed: &str) -> Option<Vec<u8>> {
        let nonce: [u8; NONCE_LEN] = unhex(nonce)?.try_into().ok()?;
        let mut buffer = unhex(sealed)?;
        let clear = self
            .key
            .open_in_place(
                Nonce::assume_unique_for_key(nonce),
                Aad::empty(),
                &mut buffer,
            )
            .ok()?;
        Some(clear.to_vec())
    }
}
