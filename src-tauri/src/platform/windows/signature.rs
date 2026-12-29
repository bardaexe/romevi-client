// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Windows' own check of a file's signature (WinVerifyTrust).

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::CERT_E_UNTRUSTEDROOT;
use windows_sys::Win32::Security::WinTrust::{
    WTHelperGetProvCertFromChain, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData,
    WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_FILE_INFO,
    WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOCATION_CHECK_NONE, WTD_REVOKE_NONE,
    WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};

/// WinVerifyTrust's answer for a file whose signature is right and whose signer Windows trusts.
const TRUSTED: i32 = 0;

pub(crate) fn signing_certificate(file: &Path) -> Option<Vec<u8>> {
    let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: both are plain structures of numbers and pointers, for which zeros are valid.
    let (mut subject, mut asked): (WINTRUST_FILE_INFO, WINTRUST_DATA) =
        unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
    subject.cbStruct = size_of::<WINTRUST_FILE_INFO>() as u32;
    subject.pcwszFilePath = path.as_ptr();
    asked.cbStruct = size_of::<WINTRUST_DATA>() as u32;
    asked.dwUIChoice = WTD_UI_NONE;
    asked.fdwRevocationChecks = WTD_REVOKE_NONE;
    asked.dwUnionChoice = WTD_CHOICE_FILE;
    asked.Anonymous.pFile = &mut subject;
    asked.dwStateAction = WTD_STATEACTION_VERIFY;
    asked.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE;
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let mut verify = |asked: &mut WINTRUST_DATA| {
        // SAFETY: the action, the structures and the path live past the call, and no window is used.
        unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut *asked).cast()) }
    };
    let answer = verify(&mut asked);
    // A signature that is not of this file is another answer. The one for a root Windows does not
    // know comes only once the rest was found right.
    let right = matches!(answer, TRUSTED | CERT_E_UNTRUSTEDROOT);
    let certificate = right.then(|| signer(&asked)).flatten();
    asked.dwStateAction = WTD_STATEACTION_CLOSE;
    verify(&mut asked);
    certificate
}

/// The certificate of the first signer Windows just looked at.
fn signer(asked: &WINTRUST_DATA) -> Option<Vec<u8>> {
    // SAFETY: the state is open (it is closed after this), and what it gives out lives as long. Each
    // pointer is looked at before it is used, and the certificate's bytes are copied.
    unsafe {
        let found = WTHelperProvDataFromStateData(asked.hWVTStateData);
        if found.is_null() {
            return None;
        }
        let signer = WTHelperGetProvSignerFromChain(found, 0, 0, 0);
        if signer.is_null() {
            return None;
        }
        let context = WTHelperGetProvCertFromChain(signer, 0)
            .as_ref()?
            .pCert
            .as_ref()?;
        if context.pbCertEncoded.is_null() {
            return None;
        }
        let bytes =
            std::slice::from_raw_parts(context.pbCertEncoded, context.cbCertEncoded as usize);
        Some(bytes.to_vec())
    }
}
