// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Which servers get the player's email address and their about text. The portal keeps these answers, as
//! it holds the values and gives them to a server itself: `GET /launcher/profile-shares`, and
//! `PUT /launcher/profile-shares/{server}` for one field. Picture, username and nickname go to every
//! server with the join and are no answer of the player's.
//!
//! A field that has an answer there is not asked about again. Only a server the portal knows can ask for them.

use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;

use super::account;
use super::servers::server_id;

/// The portal's word for a field the server gets.
const SHARED: &str = "shared";
const REFUSED: &str = "refused";
/// The portal does not know the sign-in any more.
const UNAUTHORIZED: u16 = 401;

/// The answers about one server.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Shares {
    #[serde(default)]
    pub server_id: String,
    #[serde(default)]
    pub name: String,
    /// `shared`, `refused` or `never` by field; a field without an answer is left out.
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
}

/// What the portal says before a join.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Mine {
    /// Whether the player confirmed their email address: another one is never given to a server.
    #[serde(default)]
    pub email_verified: bool,
    #[serde(default)]
    pub servers: Vec<Shares>,
}

impl Mine {
    /// Whether the player answered about `field` for server `key`.
    pub(super) fn answered(&self, key: &str, field: &str) -> bool {
        let server = self.servers.iter().find(|shares| shares.server_id == key);
        server.is_some_and(|shares| shares.fields.contains_key(field))
    }
}

/// A call of the portal's launcher API at `path`, signed in. Blocks on the network.
fn call(
    method: &str,
    path: &str,
    body: Option<&serde_json::Value>,
) -> Result<ureq::Response, String> {
    let token = account::token()
        .ok_or_else(|| msg_str!("Sign in to your ROME VI account to play online.").to_string())?;
    let request = account::agent()
        .request(method, &super::social::url(path))
        .set("Authorization", &format!("Bearer {token}"));
    let response = match body {
        Some(body) => request.send_json(body),
        None => request.call(),
    };
    match response {
        Ok(response) => Ok(response),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            account::forget();
            Err(msg_str!("Your sign-in has ended. Sign in again to play online.").into())
        }
        Err(ureq::Error::Status(_, response)) => Err(account::portal_error(response)),
        Err(error) => Err(msg!("Could not reach the ROME VI portal: {e}", e = error)),
    }
}

/// The player's answers for every server. Blocks on the network.
pub(crate) fn mine() -> Result<Mine, String> {
    let answer = call("GET", "/profile-shares", None)?;
    answer.into_json().map_err(|e| e.to_string())
}

/// Whether server `key` gets `field` from now on. Blocks on the network.
pub(crate) fn set(key: &str, field: &str, allow: bool) -> Result<(), String> {
    let server = server_id(key)
        .ok_or_else(|| msg_str!("The ROME VI portal does not know this server.").to_owned())?;
    let decision = if allow { SHARED } else { REFUSED };
    let body = json!({ "field": field, "decision": decision });
    let path = format!("/profile-shares/{server}");
    call("PUT", &path, Some(&body)).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_of_any_kind_is_not_asked_for_again() {
        let mine: Mine = serde_json::from_value(json!({
            "email_verified": true,
            "servers": [{ "server_id": "srv", "name": "Leaf City", "updated_at": "2026-12-26T00:00:00Z",
                "fields": { "email": "never", "about": "shared" } }]
        }))
        .unwrap();
        assert!(mine.answered("srv", "email") && mine.answered("srv", "about"));
        assert!(!mine.answered("other", "email"));
        assert!(!Mine::default().answered("srv", "email"));
    }

    #[test]
    fn a_server_the_portal_does_not_know_gets_nothing() {
        assert!(set("127.0.0.1:46060", "email", true).is_err());
    }
}
