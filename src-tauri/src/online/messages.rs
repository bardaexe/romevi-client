// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's messages on the portal: conversations with friends (direct and groups), read and
//! written as on the portal, and their support tickets ([`super::tickets`]) in one inbox.
//!
//! The launcher has no connection to Stream (the portal's message carrier): it asks the portal's
//! `/api/v1/launcher/chat` routes with its bearer token ([`super::account::token`]), and the
//! portal reads Stream as the player. Unread counts and "read" are Stream's own, so the portal's
//! pages and the launcher agree. A portal without messages (`503`) or older than these routes
//! (`404`) reads as "no conversations here", not as an error.

use serde::{Deserialize, Serialize};

use super::account;
use super::friends::Person;
use super::tickets::{self, Ticket};

/// HTTP status: the sign-in is not (or no longer) valid.
const UNAUTHORIZED: u16 = 401;
/// HTTP status: no such conversation or ticket, or a portal older than these routes.
const NOT_FOUND: u16 = 404;
/// HTTP status: the portal asks this player to slow down.
const TOO_MANY_REQUESTS: u16 = 429;
/// HTTP status: the portal has no messages (no Stream keys) or Stream did not answer.
const UNAVAILABLE: u16 = 503;
/// The longest message the portal takes, in characters (the API's `MAX_MESSAGE`).
const MESSAGE_MAX_CHARS: usize = 2000;

/// Someone as a conversation shows them: their nickname and picture (an absolute address).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Speaker {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub image: Option<String>,
}

/// One message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Line {
    pub id: String,
    pub text: String,
    pub user: Speaker,
    /// RFC 3339.
    pub created_at: String,
}

/// One conversation in the list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    /// `direct` or `group`.
    pub kind: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub owner_id: Option<String>,
    #[serde(default)]
    pub members: Vec<Speaker>,
    #[serde(default)]
    pub last: Option<Line>,
    /// When it last moved (RFC 3339).
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub unread: u64,
}

/// What the portal answers for the list.
#[derive(Debug, Deserialize)]
struct Conversations {
    #[serde(default)]
    conversations: Vec<Conversation>,
}

/// Everything the Messages panel lists.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Inbox {
    pub conversations: Vec<Conversation>,
    /// False when the portal has no messages (or is older than the launcher's routes).
    pub chat: bool,
    /// The player's support tickets, the most recently changed first.
    pub tickets: Vec<Ticket>,
}

/// One open conversation: who is in it, whether the player can write, its latest messages.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Thread {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub owner_id: Option<String>,
    #[serde(default)]
    pub members: Vec<Person>,
    #[serde(default)]
    pub can_send: bool,
    /// Why not, when the player cannot write (`not_friends`, `cannot_message`).
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub messages: Vec<Line>,
    #[serde(default)]
    pub unread: u64,
}

impl Thread {
    /// Pictures as absolute addresses on the portal.
    fn absolute(mut self, base: &str) -> Self {
        for member in &mut self.members {
            member.avatar_url = super::servers::absolute(base, member.avatar_url.take());
        }
        self
    }
}

/// A launcher path on the portal.
pub(super) fn url(path: &str) -> String {
    format!("{}/api/v1/launcher{path}", crate::core::brand::portal_url())
}

pub(super) fn token() -> Result<String, String> {
    account::token()
        .ok_or_else(|| msg_str!("Sign in to your ROME VI account to see your messages.").into())
}

/// A failed request as a sentence for the window. A token the portal no longer takes ends the
/// sign-in here too.
pub(super) fn failed(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(UNAUTHORIZED, _) => {
            account::forget();
            msg_str!("Your sign-in has ended. Sign in again to see your messages.").into()
        }
        ureq::Error::Status(NOT_FOUND, _) => {
            msg_str!("That conversation or ticket is gone.").into()
        }
        ureq::Error::Status(TOO_MANY_REQUESTS, _) => {
            msg_str!("Too many requests. Try again in a moment.").into()
        }
        ureq::Error::Status(UNAVAILABLE, _) => {
            msg_str!("Messages are not available on the portal right now. Try again later.").into()
        }
        ureq::Error::Status(_, response) => {
            super::friends::sentence(&account::portal_error(response))
        }
        ureq::Error::Transport(error) => msg!("Could not reach the ROME VI portal: {e}", e = error),
    }
}

/// A conversation or ticket id as the portal writes it (a UUID): anything else is refused before
/// a request.
pub(super) fn checked_id(id: &str) -> Result<String, String> {
    super::servers::server_id(id)
        .ok_or_else(|| msg_str!("That conversation or ticket is gone.").into())
}

/// The conversations; `Ok(None)` while signed out, `Ok(Some(None))` when the portal has none to
/// give (no messages there).
fn conversations(token: &str) -> Result<Option<Option<Vec<Conversation>>>, String> {
    match account::agent()
        .get(&url("/chat/conversations"))
        .set("Authorization", &format!("Bearer {token}"))
        .call()
    {
        Ok(response) => response
            .into_json::<Conversations>()
            .map(|list| Some(Some(list.conversations)))
            .map_err(|_| msg_str!("Your messages could not be loaded.").into()),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            account::forget();
            Ok(None)
        }
        Err(ureq::Error::Status(NOT_FOUND | UNAVAILABLE, _)) => Ok(Some(None)),
        Err(error) => Err(failed(error)),
    }
}

/// The inbox: conversations and support tickets; `None` while signed out. Blocks on the network.
pub fn inbox() -> Result<Option<Inbox>, String> {
    let Some(token) = account::token() else {
        return Ok(None);
    };
    let Some(conversations) = conversations(&token)? else {
        return Ok(None);
    };
    let Some(tickets) = tickets::list(&token)? else {
        return Ok(None);
    };
    Ok(Some(Inbox {
        chat: conversations.is_some(),
        conversations: conversations.unwrap_or_default(),
        tickets,
    }))
}

/// One conversation with its latest messages.
pub fn thread(id: &str) -> Result<Thread, String> {
    let id = checked_id(id)?;
    let token = token()?;
    account::agent()
        .get(&url(&format!("/chat/conversations/{id}")))
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(failed)?
        .into_json::<Thread>()
        .map(|thread| thread.absolute(&crate::core::brand::portal_url()))
        .map_err(|_| msg_str!("This conversation could not be loaded.").into())
}

/// Writes `text` in a conversation, as the player.
pub fn send(id: &str, text: &str) -> Result<(), String> {
    let id = checked_id(id)?;
    let text = text.trim();
    if text.is_empty() {
        return Err(msg_str!("Write something first.").into());
    }
    if text.chars().count() > MESSAGE_MAX_CHARS {
        return Err(msg!(
            "A message has at most {max} characters.",
            max = MESSAGE_MAX_CHARS
        ));
    }
    let token = token()?;
    account::agent()
        .post(&url(&format!("/chat/conversations/{id}/messages")))
        .set("Authorization", &format!("Bearer {token}"))
        .send_json(serde_json::json!({ "text": text }))
        .map(|_| ())
        .map_err(failed)
}

/// Marks a conversation read, on the portal too.
pub fn mark_read(id: &str) -> Result<(), String> {
    let id = checked_id(id)?;
    let token = token()?;
    account::agent()
        .post(&url(&format!("/chat/conversations/{id}/read")))
        .set("Authorization", &format!("Bearer {token}"))
        .send_json(serde_json::json!({}))
        .map(|_| ())
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_portal_list_parses() {
        let list: Conversations = serde_json::from_str(
            r#"{"conversations":[{"id":"0193b3f2-7c1a-7d2e-9f00-1234567890ab","kind":"group","name":"Crew","owner_id":"u1","members":[{"id":"u1","name":"Ana","image":"https://portal.romevi.net/a.png"},{"id":"u2","name":"Ben","image":null}],"last":{"id":"m1","text":"hi","user":{"id":"u2","name":"Ben","image":null},"created_at":"2026-12-17T09:00:00Z"},"at":"2026-12-17T09:00:00Z","unread":2}],"unread":2}"#,
        )
        .unwrap();
        let crew = &list.conversations[0];
        assert_eq!((crew.kind.as_str(), crew.unread), ("group", 2));
        assert_eq!(crew.last.as_ref().unwrap().user.name, "Ben");
        assert_eq!(crew.members[1].image, None);
    }

    #[test]
    fn a_thread_parses_with_absolute_pictures() {
        let thread: Thread = serde_json::from_str(
            r#"{"id":"c1","kind":"direct","name":null,"owner_id":null,"members":[{"id":"u2","username":"ben","nickname":"Ben","avatar_url":"/api/v1/public/avatars/u2/t"}],"can_send":false,"reason":"not_friends","messages":[{"id":"m1","text":"hi","user":{"id":"u2","name":"Ben"},"created_at":"2026-12-17T09:00:00Z"}],"unread":1}"#,
        )
        .unwrap();
        let thread = thread.absolute("https://portal.romevi.net");
        assert_eq!(
            thread.members[0].avatar_url.as_deref(),
            Some("https://portal.romevi.net/api/v1/public/avatars/u2/t")
        );
        assert_eq!(thread.reason.as_deref(), Some("not_friends"));
        assert!(!thread.can_send);
        assert_eq!(thread.messages[0].user.image, None);
    }

    #[test]
    fn only_ids_are_sent() {
        assert!(checked_id("0193b3f2-7c1a-7d2e-9f00-1234567890ab").is_ok());
        assert!(checked_id("../read").is_err());
    }

    #[test]
    fn empty_and_long_messages_are_refused_before_a_request() {
        let id = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";
        assert_eq!(send(id, "   ").unwrap_err(), "Write something first.");
        assert!(send(id, &"x".repeat(MESSAGE_MAX_CHARS + 1)).is_err());
    }
}
