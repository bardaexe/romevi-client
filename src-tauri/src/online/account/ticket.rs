// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The portal's join ticket: what signs the player in at one game server.

use serde::Deserialize;

use super::{agent, forget, portal_error, token, UNAUTHORIZED};

/// A one-minute join ticket from the portal for the game server whose sign-in key is
/// `audience` (64 hex, from its `PUBLIC 1` answer). Only that server takes it, once; the server
/// never sees the launcher's own tokens. `server` is the server's portal id when the player chose
/// a listed server (empty for one on this PC): the portal starts the player's play session there,
/// which lets that server ask the portal who they are. Blocks on the network.
///
/// With `server`, the answer also names that server's key (64 hex, `key`), read from its live
/// lease at that moment: the launcher and the game connect with it pinned, and the ticket carries
/// it too, so only the server with that key takes it. It is null without `server`, while the
/// server is not running, and for a server too old to speak QUIC.
///
/// `connection` is the key the server proved on the launcher's connection. When the portal has no
/// key of its own to name, the ticket carries that one, so a server that passes the ticket on to
/// another gets nowhere with it.
pub(crate) fn join_ticket(
    audience: &str,
    server: &str,
    connection: &str,
) -> Result<JoinTicket, String> {
    let token = token()
        .ok_or_else(|| msg_str!("Sign in to your ROME VI account to play online.").to_string())?;
    let url = super::super::social::url("/join");
    let bearer = format!("Bearer {token}");
    let response = super::super::pc_check::past_check(|| {
        let request = agent().post(&url).set("Authorization", &bearer);
        let sent = request.send_json(join_body(audience, server, connection));
        sent.map_err(Box::new)
    });
    match response.map_err(|error| *error) {
        Ok(response) => {
            let ticket: JoinTicket = response.into_json().map_err(|e| e.to_string())?;
            super::super::pc_check::granted(ticket.guard_pass_until);
            Ok(ticket)
        }
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            forget();
            Err(msg_str!("Your sign-in has ended. Sign in again to play online.").into())
        }
        Err(ureq::Error::Status(_, response)) => Err(portal_error(response)),
        Err(error) => Err(super::super::preflight::portal_down(error)),
    }
}

/// The portal's answer to `POST /launcher/join`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct JoinTicket {
    pub ticket: String,
    /// The server's key (64 hex) when the portal vouches for one ([`join_ticket`]).
    #[serde(default)]
    pub key: Option<String>,
    /// Until when the portal lets an unproven PC in ([`super::super::pc_check`]).
    #[serde(default)]
    pub guard_pass_until: Option<i64>,
}

/// `POST /launcher/join`'s body: the server's id only when it is one the portal lists, the
/// connection's key, and the anti-cheat's session when there is one.
fn join_body(audience: &str, server: &str, connection: &str) -> serde_json::Value {
    let mut body = serde_json::json!({ "audience": audience, "connection_key": connection });
    if let Some(id) = super::super::servers::server_id(server) {
        body["server"] = id.into();
    }
    super::super::guard::named(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_join_names_the_listed_server_only() {
        let key = "ab".repeat(32);
        let connection = "cd".repeat(32);
        let body = |server| join_body(&key, server, &connection);
        let named = serde_json::json!({
            "audience": key, "connection_key": connection,
            "server": "0193b7d2-4c1e-7a00-8f00-00000000beef"
        });
        assert_eq!(body("0193B7D2-4C1E-7A00-8F00-00000000BEEF"), named);
        // A server on this PC has no portal id: the portal is not told one.
        let unnamed = serde_json::json!({ "audience": key, "connection_key": connection });
        assert_eq!(body(""), unnamed);
        assert_eq!(body("local-abcdef"), unnamed);
    }

    #[test]
    fn the_join_answer_names_the_server_key_or_null() {
        let key = "3f".repeat(32);
        let answer: JoinTicket = serde_json::from_value(
            serde_json::json!({ "ticket": "j.1", "expires_in": 60, "key": key }),
        )
        .unwrap();
        assert_eq!(answer.ticket, "j.1");
        assert_eq!(answer.key.as_deref(), Some(key.as_str()));
        // No server named, not running, or too old for QUIC: null.
        let answer: JoinTicket = serde_json::from_value(
            serde_json::json!({ "ticket": "j.2", "expires_in": 60, "key": null }),
        )
        .unwrap();
        assert_eq!(answer.key, None);
    }
}
