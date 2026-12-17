// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's support tickets on the portal and the staff's answers, read with the launcher's
//! token (`/api/v1/launcher/support/tickets`). Problem reports sent from the launcher arrive as
//! tickets ([`send_report`]). The player answers on the ticket's page on the
//! portal, which [`ticket`] names.

use serde::{Deserialize, Serialize};

use super::account;
use super::messages::{checked_id, failed, token, url};

/// HTTP status: the sign-in is not (or no longer) valid.
const UNAUTHORIZED: u16 = 401;
/// HTTP status: a portal older than the launcher's ticket routes.
const NOT_FOUND: u16 = 404;

/// One ticket. `status`: `open` (waiting for support), `answered` (support answered; waiting
/// for the player) or `closed`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ticket {
    pub id: String,
    pub number: i64,
    pub subject: String,
    pub category: String,
    pub status: String,
    /// RFC 3339.
    pub created_at: String,
    /// RFC 3339: the last message or change.
    pub updated_at: String,
}

/// One message on a ticket: the player's, or support's (`staff`, signed "ROME VI Support").
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketMessage {
    pub id: String,
    #[serde(default)]
    pub staff: bool,
    #[serde(default)]
    pub author: Option<String>,
    pub body: String,
    pub created_at: String,
}

/// A ticket with its messages, oldest first, and its page on the portal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketDetail {
    #[serde(flatten)]
    pub ticket: Ticket,
    #[serde(default)]
    pub messages: Vec<TicketMessage>,
    /// Where the player answers it.
    #[serde(default)]
    pub url: String,
}

/// The ticket's page on the portal.
fn page(id: &str) -> String {
    format!("{}/support/{id}", crate::core::brand::portal_url())
}

/// The player's tickets; `Ok(None)` when the portal no longer takes the token. A portal older
/// than these routes has none to give.
pub(super) fn list(token: &str) -> Result<Option<Vec<Ticket>>, String> {
    match account::agent()
        .get(&url("/support/tickets"))
        .set("Authorization", &format!("Bearer {token}"))
        .call()
    {
        Ok(response) => response
            .into_json::<Vec<Ticket>>()
            .map(Some)
            .map_err(|_| msg_str!("Your support tickets could not be loaded.").into()),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            account::forget();
            Ok(None)
        }
        Err(ureq::Error::Status(NOT_FOUND, _)) => Ok(Some(Vec::new())),
        Err(error) => Err(failed(error)),
    }
}

/// One ticket with its messages.
pub fn ticket(id: &str) -> Result<TicketDetail, String> {
    let id = checked_id(id)?;
    let token = token()?;
    let mut detail = account::agent()
        .get(&url(&format!("/support/tickets/{id}")))
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(failed)?
        .into_json::<TicketDetail>()
        .map_err(|_| msg_str!("This ticket could not be loaded.").to_owned())?;
    detail.url = page(&id);
    Ok(detail)
}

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
        .post(&format!(
            "{}/api/v1/launcher/reports",
            crate::core::brand::portal_url()
        ))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_portal_ticket_parses() {
        let detail: TicketDetail = serde_json::from_str(
            r#"{"id":"0193b3f2-7c1a-7d2e-9f00-1234567890ab","number":12,"subject":"Install failed","category":"bug","status":"answered","username":"ana","created_at":"2026-12-16T09:00:00Z","updated_at":"2026-12-17T09:00:00Z","messages":[{"id":"m1","staff":false,"author":"ana","body":"It broke.","created_at":"2026-12-16T09:00:00Z"},{"id":"m2","staff":true,"author":null,"body":"Try again.","created_at":"2026-12-17T09:00:00Z"}]}"#,
        )
        .unwrap();
        assert_eq!(
            (detail.ticket.number, detail.ticket.status.as_str()),
            (12, "answered")
        );
        assert!(detail.messages[1].staff && detail.messages[1].author.is_none());
        // The window gets the ticket's fields flat, as the portal sends them.
        let back = serde_json::to_value(&detail).unwrap();
        assert_eq!(back["subject"], "Install failed");
        assert!(
            back.get("username").is_none(),
            "the player's own name is not kept"
        );
    }

    #[test]
    fn a_ticket_page_is_on_the_portal() {
        assert!(page("abc").ends_with("/support/abc"));
    }
}
