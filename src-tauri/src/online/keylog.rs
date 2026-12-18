// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The QUIC connections' TLS secrets ([`super::quic`]), with `ROMEVI_KEYLOGFILE=<path>` in the
//! launcher's environment: appended to that file in the NSS key log format, which Wireshark reads
//! to decrypt QUIC. Off by default; nothing in Settings turns it on.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// `ROMEVI_KEYLOGFILE`: TLS secrets in the NSS key log format.
#[derive(Debug)]
struct KeyLogFile(Mutex<File>);

impl rustls::KeyLog for KeyLogFile {
    fn log(&self, label: &str, client_random: &[u8], secret: &[u8]) {
        let hex = |bytes: &[u8]| -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() };
        let line = format!("{label} {} {}\n", hex(client_random), hex(secret));
        let mut file = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = file.write_all(line.as_bytes());
    }
}

/// The key log, when `ROMEVI_KEYLOGFILE` names a file; opened once.
pub(super) fn key_log() -> Option<Arc<dyn rustls::KeyLog>> {
    static KEY_LOG: OnceLock<Option<Arc<KeyLogFile>>> = OnceLock::new();
    let log = KEY_LOG.get_or_init(|| {
        let path = std::env::var_os("ROMEVI_KEYLOGFILE").filter(|p| !p.is_empty())?;
        let shown = std::path::Path::new(&path).display().to_string();
        match OpenOptions::new().create(true).append(true).open(&path) {
            Ok(file) => {
                eprintln!(
                    "TLS keys are written to {shown}; anyone with that file can read the launcher's traffic"
                );
                Some(Arc::new(KeyLogFile(Mutex::new(file))))
            }
            Err(error) => {
                eprintln!("ROMEVI_KEYLOGFILE: could not open {shown}: {error}");
                None
            }
        }
    });
    log.clone().map(|log| log as Arc<dyn rustls::KeyLog>)
}
