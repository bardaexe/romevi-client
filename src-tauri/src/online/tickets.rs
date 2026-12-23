// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Problem reports sent from the launcher, which arrive at support as tickets. The tickets
//! themselves are read and answered in the window's Support ([`super::social`]).

use serde::Deserialize;

use super::account;

/// HTTP status: the sign-in is not (or no longer) valid.
const UNAUTHORIZED: u16 = 401;

/// A problem report the player read and chose to send: a bug ticket to ROME VI support on the
/// portal, in their name. Answers the ticket's number and its page. Blocks on the network.
pub(crate) fn send_report(subject: &str, body: &str) -> Result<(i64, String), String> {
    #[derive(Deserialize)]
    struct Sent {
        number: i64,
        url: String,
    }
    let token = account::token()
        .ok_or_else(|| msg_str!("Sign in to your ROME VI account to send a report.").to_string())?;
    let response = account::agent()
        .post(&super::social::url("/reports"))
        .set("Authorization", &format!("Bearer {token}"))
        .send_json(serde_json::json!({ "subject": subject, "body": body }));
    match response {
        Ok(response) => response
            .into_json::<Sent>()
            .map(|s| (s.number, s.url))
            .map_err(|e| e.to_string()),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            account::forget();
            Err(msg_str!("Your sign-in has ended. Sign in again to send a report.").into())
        }
        Err(ureq::Error::Status(_, response)) => Err(account::portal_error(response)),
        Err(error) => Err(msg!("Could not reach the ROME VI portal: {e}", e = error)),
    }
}
