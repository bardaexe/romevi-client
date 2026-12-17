// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's friends on the portal, as the portal's own friends list shows them: who plays on
//! which server, requests both ways, adding by username and removing.
//!
//! The launcher's routes are the portal's `/api/v1/friends` ones under `/api/v1/launcher/friends`,
//! with the launcher's bearer token ([`super::account::token`]) and the same JSON. Pictures come as
//! paths on the portal and are made absolute here.

use serde::{Deserialize, Serialize};

use super::account;

/// HTTP status: the sign-in is not (or no longer) valid.
const UNAUTHORIZED: u16 = 401;
/// HTTP status: no such thing on the portal.
const NOT_FOUND: u16 = 404;
/// HTTP status: the portal asks this network to slow down.
const TOO_MANY_REQUESTS: u16 = 429;
/// The longest username the portal gives, in characters.
const USERNAME_MAX_CHARS: usize = 32;

/// One person: a friend, a request either way.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub username: String,
    pub nickname: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
}

/// The listed server a friend plays on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playing {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Friend {
    #[serde(flatten)]
    pub person: Person,
    /// Has the portal or the launcher open, or plays (the portal's `online`).
    #[serde(default)]
    pub online: bool,
    /// On a server now.
    #[serde(default)]
    pub playing: bool,
    /// The server, when it is listed; a private one stays unnamed.
    #[serde(default)]
    pub server: Option<Playing>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Friends {
    #[serde(default)]
    pub friends: Vec<Friend>,
    /// Asking to be friends with the player.
    #[serde(default)]
    pub incoming: Vec<Person>,
    /// The player asked; they have not answered.
    #[serde(default)]
    pub outgoing: Vec<Person>,
}

impl Friends {
    /// Pictures as absolute addresses on the portal.
    fn absolute(mut self, base: &str) -> Self {
        let fix = |url: &mut Option<String>| *url = super::servers::absolute(base, url.take());
        for friend in &mut self.friends {
            fix(&mut friend.person.avatar_url);
            if let Some(server) = &mut friend.server {
                fix(&mut server.icon_url);
            }
        }
        for person in self.incoming.iter_mut().chain(self.outgoing.iter_mut()) {
            fix(&mut person.avatar_url);
        }
        self
    }
}

fn url(path: &str) -> String {
    format!(
        "{}/api/v1/launcher/friends{path}",
        crate::core::brand::portal_url()
    )
}

fn token() -> Result<String, String> {
    account::token()
        .ok_or_else(|| msg_str!("Sign in to your ROME VI account to see your friends.").into())
}

/// A failed request as a sentence for the window. A token the portal no longer takes ends the
/// sign-in here too.
fn failed(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(UNAUTHORIZED, _) => {
            account::forget();
            msg_str!("Your sign-in has ended. Sign in again to see your friends.").into()
        }
        ureq::Error::Status(NOT_FOUND, _) => {
            msg_str!("That player or request is gone, or the portal has no friends list yet.")
                .into()
        }
        ureq::Error::Status(TOO_MANY_REQUESTS, _) => {
            msg_str!("Too many requests. Try again in a moment.").into()
        }
        ureq::Error::Status(_, response) => sentence(&account::portal_error(response)),
        ureq::Error::Transport(error) => msg!("Could not reach the ROME VI portal: {e}", e = error),
    }
}

/// The API's messages are lowercase phrases ("no player has that username"): shown on their own,
/// they read as sentences.
pub(super) fn sentence(message: &str) -> String {
    let mut chars = message.trim().chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut text: String = first.to_uppercase().chain(chars).collect();
    if !text.ends_with(['.', '!', '?']) {
        text.push('.');
    }
    text
}

/// A user id as the portal writes it (a UUID): anything else is refused before a request.
fn user_id(id: &str) -> Result<String, String> {
    super::servers::server_id(id).ok_or_else(|| msg_str!("That is not a ROME VI player.").into())
}

/// The friends list; `None` while signed out. Blocks on the network.
pub fn list() -> Result<Option<Friends>, String> {
    let Some(token) = account::token() else {
        return Ok(None);
    };
    match account::agent()
        .get(&url(""))
        .set("Authorization", &format!("Bearer {token}"))
        .call()
    {
        Ok(response) => response
            .into_json::<Friends>()
            .map(|f| Some(f.absolute(&crate::core::brand::portal_url())))
            .map_err(|_| msg_str!("Your friends could not be loaded.").into()),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            account::forget();
            Ok(None)
        }
        Err(error) => Err(failed(error)),
    }
}

/// Asks `username` to be friends. Answers `requested`, or `friends` when they had asked first.
pub fn request(username: &str) -> Result<String, String> {
    #[derive(Deserialize)]
    struct State {
        status: String,
    }
    let username = username.trim().trim_start_matches('@');
    if username.is_empty() || username.chars().count() > USERNAME_MAX_CHARS {
        return Err(msg_str!("Type their username, as on their profile.").into());
    }
    let token = token()?;
    match account::agent()
        .post(&url("/requests"))
        .set("Authorization", &format!("Bearer {token}"))
        .send_json(serde_json::json!({ "username": username }))
    {
        Ok(response) => response
            .into_json::<State>()
            .map(|s| s.status)
            .map_err(|_| msg_str!("That did not work. Try again.").into()),
        Err(ureq::Error::Status(NOT_FOUND, _)) => Err(msg_str!(
            "The portal has no friends list for the launcher yet. Try again later."
        )
        .into()),
        Err(error) => Err(failed(error)),
    }
}

/// Accepts the request from `id`.
pub fn accept(id: &str) -> Result<(), String> {
    let id = user_id(id)?;
    let token = token()?;
    account::agent()
        .post(&url(&format!("/{id}/accept")))
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .map(|_| ())
        .map_err(failed)
}

/// Ends whatever is between the player and `id`: a friendship, their request (decline) or the
/// player's own (cancel).
pub fn remove(id: &str) -> Result<(), String> {
    let id = user_id(id)?;
    let token = token()?;
    account::agent()
        .delete(&url(&format!("/{id}")))
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .map(|_| ())
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_portal_list_parses_with_absolute_pictures() {
        let list: Friends = serde_json::from_str(
            r#"{"friends":[{"id":"0193b3f2-7c1a-7d2e-9f00-1234567890ab","username":"ana","nickname":"Ana","avatar_url":"/api/v1/public/avatars/u/t","online":true,"playing":true,"server":{"id":"0193b3f2-7c1a-7d2e-9f00-1234567890ac","name":"Vice","icon_url":"/api/v1/public/servers/s/pictures/icon/t"}},{"id":"0193b3f2-7c1a-7d2e-9f00-1234567890ad","username":"bo","nickname":"Bo","avatar_url":null,"playing":false,"server":null}],"incoming":[{"id":"0193b3f2-7c1a-7d2e-9f00-1234567890ae","username":"cy","nickname":"Cy","avatar_url":null}],"outgoing":[],"blocked":[]}"#,
        )
        .unwrap();
        let list = list.absolute("https://portal.romevi.net");
        let ana = &list.friends[0];
        assert_eq!(ana.person.nickname, "Ana");
        assert_eq!(
            ana.person.avatar_url.as_deref(),
            Some("https://portal.romevi.net/api/v1/public/avatars/u/t")
        );
        assert_eq!(
            ana.server.as_ref().and_then(|s| s.icon_url.as_deref()),
            Some("https://portal.romevi.net/api/v1/public/servers/s/pictures/icon/t")
        );
        assert!(list.friends[0].online && !list.friends[1].online);
        assert!(!list.friends[1].playing && list.friends[1].server.is_none());
        assert_eq!(list.incoming[0].username, "cy");
        // The window gets the person's fields flat, as the portal sends them.
        let back = serde_json::to_value(&list.friends[0]).unwrap();
        assert_eq!(back["username"], "ana");
        assert_eq!(back["server"]["name"], "Vice");
    }

    #[test]
    fn portal_messages_read_as_sentences() {
        assert_eq!(
            sentence("no player has that username"),
            "No player has that username."
        );
        assert_eq!(sentence("that is you!"), "That is you!");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn only_user_ids_are_sent() {
        assert!(user_id("0193b3f2-7c1a-7d2e-9f00-1234567890ab").is_ok());
        assert!(user_id("../requests").is_err());
    }
}
