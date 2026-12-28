// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's own token for Vice Mods, which they create there and paste into the launcher's window:
//! the way to its files while Vice Mods has given ROME VI no registration of its own
//! ([`super::vice_mods`]).
//!
//! It is kept as ROME VI's own sign-in is ([`crate::online::kept`]) and sent to Vice Mods' API alone, in a
//! request that follows no redirect: not to the address its answer names, a server, the portal or the
//! game. No text of ours has it, and [`Token`] does not print.

use std::path::{Path, PathBuf};

use super::block_list;
use super::blocked::VICE_MODS;
use super::vice_mods::{ticket, NoTicket, DOWNLOADS};
use crate::online::kept::{sealed, unsealed};

/// The file with the token, beside the account's.
const FILE: &str = "vicemods-token";
/// How Vice Mods' personal access tokens begin, and how long one may be, in characters.
const PREFIX: &str = "vmpat_";
const LENGTH: std::ops::RangeInclusive<usize> = 16..=512;
/// The version asked for to check a token. There is none: Vice Mods looks at the token first, and nothing
/// is downloaded.
const NO_VERSION: &str = "romevi-token-check";
/// What Vice Mods answers to a good token that asks for a version there is not.
const NOT_THERE: [u16; 3] = [400, 404, 422];

/// A token in the form Vice Mods gives them.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Token(String);

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{PREFIX}...")
    }
}

impl Token {
    fn of(text: &str) -> Option<Self> {
        let text = text.trim();
        let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"_-.".contains(&byte);
        let fit = text.starts_with(PREFIX) && LENGTH.contains(&text.len());
        (fit && text.bytes().all(plain)).then(|| Self(text.to_owned()))
    }

    /// For the header of a request to Vice Mods, and nothing else.
    pub(super) fn secret(&self) -> &str {
        &self.0
    }
}

fn file() -> PathBuf {
    crate::online::account::folder().join(FILE)
}

fn read(path: &Path) -> Option<Token> {
    Token::of(&unsealed(&std::fs::read_to_string(path).ok()?)?)
}

/// The token the player gave, if there is one.
pub(super) fn kept() -> Option<Token> {
    read(&file())
}

/// Deletes the token here. Vice Mods keeps it until it expires or is revoked there.
pub(super) fn forget() {
    let _ = std::fs::remove_file(file());
}

/// The player pasted `text`: it is kept when Vice Mods accepts it.
pub(crate) fn check_and_save(text: &str) -> Result<(), String> {
    if let Some(why) = block_list::refresh().off(VICE_MODS) {
        return Err(why);
    }
    save(text, DOWNLOADS, &file())
}

fn save(text: &str, downloads: &str, path: &Path) -> Result<(), String> {
    let token = Token::of(text).ok_or_else(|| {
        msg_str!("That is not a token of Vice Mods VI. It begins with vmpat_.").to_owned()
    })?;
    check(downloads, &token)?;
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    crate::platform::write_private(path, sealed(token.secret()).as_bytes())
        .map_err(|error| error.to_string())
}

/// Whether Vice Mods accepts `token`, asked without changing or downloading anything.
fn check(downloads: &str, token: &Token) -> Result<(), String> {
    match ticket(downloads, token.secret(), NO_VERSION, None, &|| false) {
        Ok(_) => Ok(()),
        Err(NoTicket::Said(status, _)) if NOT_THERE.contains(&status) => Ok(()),
        Err(NoTicket::Ended) => Err(msg_str!(
            "Vice Mods does not accept this token. Look whether you copied all of it and whether it has expired."
        )
        .into()),
        Err(other) => Err(other.why()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::vice_mods::testing::stand_in;
    use super::*;

    const TOKEN: &str = "vmpat_0123456789abcdefSECRET";

    #[test]
    fn only_what_looks_like_a_token_is_sent_anywhere() {
        assert_eq!(Token::of(&format!(" {TOKEN}\n")).unwrap().secret(), TOKEN);
        for bad in [
            "",
            "vmpat_",
            "vmpat_short",
            "0123456789abcdefSECRET",
            "vmpat_0123456789\r\nX-Other: 1",
            "vmpat_0123456789 abcdef",
            format!("{PREFIX}{}", "a".repeat(512)).as_str(),
        ] {
            assert!(Token::of(bad).is_none(), "{bad:?}");
        }
        // Nothing listens there: the form is looked at first.
        let path = super::super::testing::folder("vicemods-form").join(FILE);
        let error = save("not a token", "http://127.0.0.1:1/", &path).unwrap_err();
        assert!(error.contains(PREFIX) && !path.exists());
    }

    #[test]
    fn an_accepted_token_is_kept_and_a_refused_one_is_not() {
        let path = super::super::testing::folder("vicemods-token").join(FILE);
        let (url, told) = stand_in(vec![(401, "", ""), (403, "", ""), (404, "", "")]);
        for _ in 0..2 {
            assert!(save(TOKEN, &url, &path).is_err());
            assert!(!path.exists());
        }
        save(TOKEN, &url, &path).unwrap();
        assert_eq!(read(&path).unwrap().secret(), TOKEN);
        let asked = told.recv().unwrap();
        assert!(asked.contains(&format!("Bearer {TOKEN}")));
        assert!(!asked.to_ascii_lowercase().contains("x-vm-client"));
    }

    #[test]
    fn no_text_of_ours_has_the_token() {
        let token = Token::of(TOKEN).unwrap();
        assert!(!format!("{token:?}").contains("SECRET"));
        // An answer that gives it back, whatever its status.
        let body = r#"{"code":"vmpat_0123456789abcdefSECRET","detail":"SECRET"}"#;
        for status in [200, 302, 401, 403, 409, 410, 500] {
            let (url, _told) = stand_in(vec![(status, "", body)]);
            let answer = ticket(&url, token.secret(), "v", None, &|| false);
            let why = answer.err().unwrap().why();
            assert!(!why.contains("SECRET"), "{status}: {why}");
        }
    }

    #[test]
    fn the_token_is_not_taken_along_to_where_a_redirect_leads() {
        let (elsewhere, reached) = stand_in(vec![(200, "", "{}")]);
        let location: &'static str = format!("Location: {elsewhere}\r\n").leak();
        let (url, told) = stand_in(vec![(302, location, ""), (307, location, "")]);
        for _ in 0..2 {
            assert!(ticket(&url, TOKEN, "v", None, &|| false).is_err());
            assert!(told.recv().unwrap().contains(TOKEN));
        }
        assert!(reached.try_recv().is_err(), "nobody asked there");
    }
}
