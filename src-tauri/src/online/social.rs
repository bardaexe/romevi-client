// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Friends, messages, profiles, reports and support tickets: the calls the portal's shared UI
//! (`@romevi/social`, its `SocialApi`) makes, sent to the portal's launcher routes.
//!
//! The window asks with a [`Call`]; the launcher adds its bearer token ([`super::account::token`]),
//! which the window never sees, and hands back the portal's own JSON unchanged but for the
//! pictures, whose paths on the portal become whole addresses. A refusal keeps the portal's
//! status, code and message ([`Failure`]): the shared UI decides by them. New messages come over the
//! portal's open answer ([`super::live`]), which [`Call::News`] waits at.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::account;
use super::remembered::{self, Flights, Kind};

/// HTTP status: the sign-in is not (or no longer) valid.
const UNAUTHORIZED: u16 = 401;
/// HTTP status: no such thing on the portal.
const NOT_FOUND: u16 = 404;
/// HTTP status: the portal has messages turned off.
const UNAVAILABLE: u16 = 503;
/// In place of an HTTP status: the portal did not answer (as the portal's own pages say it).
const NO_ANSWER: u16 = 0;
/// The longest id or username put in an address, in characters.
const USER_MAX_CHARS: usize = 36;
/// The longest id of a message, in characters (the portal's own limit).
const MESSAGE_MAX_CHARS: usize = 128;
/// The player's conversations, under the launcher's API.
const CONVERSATIONS: &str = "/chat/conversations";
/// The JSON fields that hold a picture's address.
const PICTURES: [&str; 4] = ["avatar_url", "icon_url", "banner_url", "image"];

/// One call of the shared UI, by its name there (`{"name": "sendMessage", ...}`).
#[derive(Debug, Clone, Deserialize)]
#[serde(
    tag = "name",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Call {
    Friends,
    RequestFriend {
        username: String,
    },
    AcceptFriend {
        user: String,
    },
    RemoveFriend {
        user: String,
    },
    BlockPerson {
        user: String,
    },
    UnblockPerson {
        user: String,
    },
    Profile {
        user: String,
    },
    Report {
        kind: String,
        target: String,
        reason: String,
        details: String,
    },
    Conversations,
    /// A conversation's latest messages, or those before the message `before`.
    Thread {
        id: String,
        before: Option<String>,
    },
    /// A conversation as it was last known, `{at, value}` or null: answered here, at once.
    LastThread {
        id: String,
    },
    /// What happened since the place `after` ([`super::live::news`]): answered here.
    News {
        after: Option<String>,
    },
    Conversation {
        id: String,
    },
    SendMessage {
        conversation: String,
        text: String,
    },
    MarkRead {
        conversation: String,
    },
    StartDirect {
        user: String,
    },
    CreateGroup {
        group: String,
        members: Vec<String>,
    },
    RenameGroup {
        id: String,
        group: String,
    },
    AddMembers {
        id: String,
        members: Vec<String>,
    },
    RemoveMember {
        id: String,
        user: String,
    },
    DeleteGroup {
        id: String,
    },
    Tickets,
    Ticket {
        id: String,
    },
    OpenTicket {
        subject: String,
        category: String,
        body: String,
    },
    ReplyToTicket {
        id: String,
        body: String,
    },
    CloseTicket {
        id: String,
    },
}

/// Why a call did not work: the portal's status, code and message, or `status` 0 when it could
/// not be reached.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Failure {
    pub status: u16,
    pub code: String,
    pub message: String,
}

impl Failure {
    fn new(status: u16, code: &str, message: impl Into<String>) -> Self {
        Self {
            status,
            code: code.into(),
            message: message.into(),
        }
    }

    fn signed_out() -> Self {
        Self::new(
            UNAUTHORIZED,
            "signed_out",
            msg_str!("Sign in to your ROME VI account."),
        )
    }

    fn not_found() -> Self {
        Self::new(NOT_FOUND, "not_found", msg_str!("That is gone."))
    }

    /// The launcher's own trouble, not the portal's.
    pub(crate) fn here(message: impl Into<String>) -> Self {
        Self::new(NO_ANSWER, "launcher", message)
    }

    /// The portal's refusal. A token it no longer takes ends the sign-in here too.
    fn refused(status: u16, response: ureq::Response) -> Self {
        if status == UNAUTHORIZED {
            account::forget();
            return Self::new(
                UNAUTHORIZED,
                "signed_out",
                msg_str!("Your sign-in has ended. Sign in again."),
            );
        }
        let error = response
            .into_json::<Value>()
            .map(|mut answer| answer["error"].take())
            .unwrap_or_default();
        let message = error["message"].as_str().map_or_else(
            || msg!("The ROME VI portal answered {status}."),
            str::to_owned,
        );
        Self::new(status, error["code"].as_str().unwrap_or("error"), message)
    }
}

/// What a call asks of the portal.
#[derive(Debug, PartialEq)]
struct Request {
    method: &'static str,
    /// Under `/api/v1/launcher`.
    path: String,
    body: Option<Value>,
}

/// An address on the portal's launcher API.
pub(super) fn url(path: &str) -> String {
    format!("{}/api/v1/launcher{path}", crate::core::brand::portal_url())
}

/// An id as the portal writes it (a UUID): anything else is refused before a request, so nothing
/// a page holds can name another address.
fn id(text: &str) -> Result<String, Failure> {
    super::servers::server_id(text).ok_or_else(Failure::not_found)
}

/// An id or a username, as the portal's profiles take either.
fn user(text: &str) -> Result<&str, Failure> {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-');
    let fits = !text.is_empty() && text.len() <= USER_MAX_CHARS && text.bytes().all(plain);
    fits.then_some(text).ok_or_else(Failure::not_found)
}

/// A message's id, as Stream makes them.
fn message(text: &str) -> Result<&str, Failure> {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-');
    let fits = !text.is_empty() && text.len() <= MESSAGE_MAX_CHARS && text.bytes().all(plain);
    fits.then_some(text).ok_or_else(Failure::not_found)
}

fn request(call: &Call) -> Result<Request, Failure> {
    let ask = |method, path: String, body| Request { method, path, body };
    let get = |path: String| ask("GET", path, None);
    let post = |path: String, body| ask("POST", path, Some(body));
    let delete = |path: String| ask("DELETE", path, None);
    Ok(match call {
        Call::Friends => get("/friends".into()),
        Call::RequestFriend { username } => {
            post("/friends/requests".into(), json!({ "username": username }))
        }
        Call::AcceptFriend { user } => post(format!("/friends/{}/accept", id(user)?), json!({})),
        Call::RemoveFriend { user } => delete(format!("/friends/{}", id(user)?)),
        Call::BlockPerson { user } => ask(
            "PUT",
            format!("/friends/{}/block", id(user)?),
            Some(json!({})),
        ),
        Call::UnblockPerson { user } => delete(format!("/friends/{}/block", id(user)?)),
        Call::Profile { user: name } => get(format!("/users/{}", user(name)?)),
        Call::Report {
            kind,
            target,
            reason,
            details,
        } => post(
            "/player-reports".into(),
            json!({ "kind": kind, "target": target, "reason": reason, "details": details }),
        ),
        Call::Conversations => get(CONVERSATIONS.into()),
        Call::Thread { id: talk, before } => {
            let latest = format!("{CONVERSATIONS}/{}", id(talk)?);
            get(match before {
                Some(before) => format!("{latest}?before={}", message(before)?),
                None => latest,
            })
        }
        Call::LastThread { .. } | Call::News { .. } => return Err(Failure::not_found()),
        Call::Conversation { id: talk } => get(format!("/chat/conversations/{}", id(talk)?)),
        Call::SendMessage { conversation, text } => post(
            format!("/chat/conversations/{}/messages", id(conversation)?),
            json!({ "text": text }),
        ),
        Call::MarkRead { conversation } => post(
            format!("/chat/conversations/{}/read", id(conversation)?),
            json!({}),
        ),
        Call::StartDirect { user } => post("/chat/direct".into(), json!({ "user": user })),
        Call::CreateGroup { group, members } => post(
            "/chat/groups".into(),
            json!({ "name": group, "members": members }),
        ),
        Call::RenameGroup { id: talk, group } => ask(
            "PATCH",
            format!("/chat/groups/{}", id(talk)?),
            Some(json!({ "name": group })),
        ),
        Call::AddMembers { id: talk, members } => post(
            format!("/chat/groups/{}/members", id(talk)?),
            json!({ "members": members }),
        ),
        Call::RemoveMember { id: talk, user } => {
            delete(format!("/chat/groups/{}/members/{}", id(talk)?, id(user)?))
        }
        Call::DeleteGroup { id: talk } => delete(format!("/chat/groups/{}", id(talk)?)),
        Call::Tickets => get("/support/tickets".into()),
        Call::Ticket { id: ticket } => get(format!("/support/tickets/{}", id(ticket)?)),
        Call::OpenTicket {
            subject,
            category,
            body,
        } => post(
            "/support/tickets".into(),
            json!({ "subject": subject, "category": category, "body": body }),
        ),
        Call::ReplyToTicket { id: ticket, body } => post(
            format!("/support/tickets/{}/messages", id(ticket)?),
            json!({ "body": body }),
        ),
        Call::CloseTicket { id: ticket } => {
            post(format!("/support/tickets/{}/close", id(ticket)?), json!({}))
        }
    })
}

/// Pictures as whole addresses: the window is not on the portal, where a path would do.
pub(super) fn whole_pictures(answer: &mut Value, base: &str) {
    match answer {
        Value::Array(items) => items.iter_mut().for_each(|item| whole_pictures(item, base)),
        Value::Object(fields) => {
            for (name, value) in fields.iter_mut() {
                if !PICTURES.contains(&name.as_str()) {
                    whole_pictures(value, base);
                } else if let Value::String(address) = value {
                    let address = std::mem::take(address);
                    *value = super::servers::absolute(base, Some(address)).into();
                }
            }
        }
        _ => {}
    }
}

/// How many messages wait for the player, across their conversations; none while signed out or
/// when the portal does not say. Blocks on the network, unless it is known.
pub(super) fn unread() -> Option<u32> {
    let answer = call(&Call::Conversations).ok()?;
    u32::try_from(answer["unread"].as_u64()?).ok()
}

/// Asks the portal, as the player, unless what it would say is known here ([`super::remembered`]).
/// Blocks on the network, or until something happens ([`Call::News`]).
pub fn call(call: &Call) -> Result<Value, Failure> {
    if let Call::News { after } = call {
        let news = super::live::news(after.as_deref()).ok_or_else(Failure::signed_out)?;
        return Ok(json!(news));
    }
    let me = account::current().ok_or_else(Failure::signed_out)?;
    if let Call::LastThread { id: talk } = call {
        let last = remembered::here().last(&me.id, &Kind::Thread(id(talk)?));
        return Ok(json!(last));
    }
    if let Some(kind) = kind(call, &me) {
        return read(call, &kind, &me.id);
    }
    let mut answer = ask(call);
    changed(call, answer.is_ok(), &me.id);
    if let Ok(answer) = &mut answer {
        whole_pictures(answer, &crate::core::brand::portal_url());
    }
    answer
}

/// What a call reads that is remembered. A conversation and its latest messages are one answer of
/// the portal's.
fn kind(call: &Call, me: &account::Account) -> Option<Kind> {
    let own = |user: &str| user == me.id || user.eq_ignore_ascii_case(&me.username);
    Some(match call {
        Call::Friends => Kind::Friends,
        Call::Conversations => Kind::Conversations,
        Call::Tickets => Kind::Tickets,
        Call::Profile { user } if own(user) => Kind::Profile,
        Call::Conversation { id: talk }
        | Call::Thread {
            id: talk,
            before: None,
        } => Kind::Thread(id(talk).ok()?),
        _ => return None,
    })
}

/// Reads what is remembered: from here while it is current, else from the portal, one request
/// of a kind at a time.
fn read(call: &Call, kind: &Kind, who: &str) -> Result<Value, Failure> {
    static ON_THEIR_WAY: Flights<Result<Value, Failure>> = Flights::new();
    let here = remembered::here();
    let asked = format!("{who} {}", kind.key());
    let work = || {
        let steady = super::live::steady();
        if let Some(known) = here.current(who, kind, steady.map(|(stretch, _)| stretch)) {
            return Ok(known);
        }
        let changes = here.changes();
        let mut answer = ask(call).inspect_err(|failure| {
            if [NOT_FOUND, UNAVAILABLE].contains(&failure.status) {
                here.forget(who, kind);
            }
        })?;
        if *kind == Kind::Conversations {
            super::live::learn_address(&answer);
            // The token is sent there: only what the portal just said counts.
            if let Some(fields) = answer.as_object_mut() {
                fields.remove("events_url");
            }
        }
        whole_pictures(&mut answer, &crate::core::brand::portal_url());
        let whole_in = if kind.told() {
            // Something that happened while the portal answered may not be in it.
            let unchanged = super::live::steady() == steady;
            steady.filter(|_| unchanged).map(|(stretch, _)| stretch)
        } else {
            Some(0)
        };
        here.keep(who, kind, answer.clone(), whole_in, changes);
        Ok(answer)
    };
    ON_THEIR_WAY.ask(&asked, || here.changes(), work)
}

/// What a call changed at the portal is asked for again.
fn changed(call: &Call, done: bool, who: &str) {
    let here = remembered::here();
    let talk = |id: &str| [Kind::Conversations, Kind::Thread(id.to_owned())];
    match call {
        // A refused one too: the player may not write there any more.
        Call::SendMessage { conversation, .. } => here.outdate(who, &talk(conversation), false),
        _ if !done => {}
        Call::MarkRead { conversation } => {
            here.read(who, conversation);
            super::live::read_here();
        }
        Call::RequestFriend { .. }
        | Call::AcceptFriend { .. }
        | Call::RemoveFriend { .. }
        | Call::BlockPerson { .. }
        | Call::UnblockPerson { .. } => {
            here.outdate(who, &[Kind::Friends, Kind::Profile], true);
        }
        Call::StartDirect { .. } | Call::CreateGroup { .. } => {
            here.outdate(who, &[Kind::Conversations], false);
        }
        Call::RenameGroup { id, .. } | Call::AddMembers { id, .. } => {
            here.outdate(who, &talk(id), false);
        }
        Call::RemoveMember { id, user } => {
            here.outdate(who, &talk(id), false);
            if user == who {
                here.forget(who, &Kind::Thread(id.clone()));
            }
        }
        Call::DeleteGroup { id } => {
            here.outdate(who, &talk(id), false);
            here.forget(who, &Kind::Thread(id.clone()));
        }
        Call::OpenTicket { .. } | Call::ReplyToTicket { .. } | Call::CloseTicket { .. } => {
            here.outdate(who, &[Kind::Tickets], false);
        }
        _ => {}
    }
}

/// One call at the portal, with the player's token; null when it has nothing to say.
fn ask(call: &Call) -> Result<Value, Failure> {
    let Request { method, path, body } = request(call)?;
    let token = account::token().ok_or_else(Failure::signed_out)?;
    let ask = account::agent()
        .request(method, &url(&path))
        .set("Authorization", &format!("Bearer {token}"));
    let response = match body {
        Some(body) => ask.send_json(body),
        None => ask.call(),
    };
    let text = match response {
        Ok(response) => response
            .into_string()
            .map_err(|error| unreachable(&error))?,
        Err(ureq::Error::Status(status, response)) => {
            return Err(Failure::refused(status, response));
        }
        Err(ureq::Error::Transport(error)) => return Err(unreachable(&error)),
    };
    // 204: done, with nothing to say.
    if text.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text)
        .map_err(|_| Failure::here(msg_str!("The portal's answer could not be read.")))
}

fn unreachable(error: &dyn std::fmt::Display) -> Failure {
    Failure::new(
        NO_ANSWER,
        "offline",
        msg!("Could not reach the ROME VI portal: {e}", e = error),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";
    const OTHER: &str = "0193b3f2-7c1a-7d2e-9f00-1234567890ac";

    /// The request for a call as the window writes it.
    fn asked(call: Value) -> Result<Request, Failure> {
        request(&serde_json::from_value(call).expect("a known call"))
    }

    fn line(call: Value) -> String {
        let request = asked(call).expect("a request");
        format!("{} {}", request.method, request.path)
    }

    #[test]
    fn the_calls_are_the_portals_routes() {
        assert_eq!(line(json!({ "name": "friends" })), "GET /friends");
        assert_eq!(
            line(json!({ "name": "blockPerson", "user": ONE })),
            format!("PUT /friends/{ONE}/block")
        );
        assert_eq!(
            line(json!({ "name": "removeMember", "id": ONE, "user": OTHER })),
            format!("DELETE /chat/groups/{ONE}/members/{OTHER}")
        );
        assert_eq!(
            line(json!({ "name": "profile", "user": "ana_1" })),
            "GET /users/ana_1"
        );
        let talk = |before: Value| line(json!({ "name": "thread", "id": ONE, "before": before }));
        assert_eq!(talk(Value::Null), format!("GET /chat/conversations/{ONE}"));
        assert_eq!(
            talk(json!("u1-m7")),
            format!("GET /chat/conversations/{ONE}?before=u1-m7")
        );
        let renamed = asked(json!({ "name": "renameGroup", "id": ONE, "group": "Crew" })).unwrap();
        assert_eq!(
            renamed,
            Request {
                method: "PATCH",
                path: format!("/chat/groups/{ONE}"),
                body: Some(json!({ "name": "Crew" })),
            }
        );
    }

    #[test]
    fn nothing_but_an_id_or_a_name_gets_into_an_address() {
        for call in [
            json!({ "name": "conversation", "id": "../token" }),
            json!({ "name": "thread", "id": ONE, "before": "m1&x=1" }),
            json!({ "name": "acceptFriend", "user": "" }),
            json!({ "name": "profile", "user": "a/../../me" }),
            json!({ "name": "profile", "user": ".." }),
            json!({ "name": "closeTicket", "id": format!("{ONE}/x") }),
        ] {
            assert_eq!(asked(call).unwrap_err().status, NOT_FOUND);
        }
        assert!(serde_json::from_value::<Call>(json!({ "name": "me" })).is_err());
    }

    #[test]
    fn pictures_become_whole_addresses_and_the_rest_stays() {
        let mut answer = json!({
            "friends": [{ "id": "u1", "avatar_url": "/a/1", "server": { "icon_url": "/i/1" } }],
            "incoming": [{ "avatar_url": null }],
            "outgoing": [{ "avatar_url": "javascript:alert(1)" }],
            "about": "/not/a/picture",
        });
        whole_pictures(&mut answer, "https://portal.example");
        assert_eq!(
            answer,
            json!({
                "friends": [{ "id": "u1", "avatar_url": "https://portal.example/a/1",
                              "server": { "icon_url": "https://portal.example/i/1" } }],
                "incoming": [{ "avatar_url": null }],
                "outgoing": [{ "avatar_url": null }],
                "about": "/not/a/picture",
            })
        );
    }

    #[test]
    fn a_refusal_keeps_the_portals_status_code_and_words() {
        let answer = r#"{"error":{"code":"not_friends","message":"you are not friends"}}"#;
        let response = ureq::Response::new(403, "Forbidden", answer).unwrap();
        assert_eq!(
            Failure::refused(403, response),
            Failure::new(403, "not_friends", "you are not friends")
        );
        let page = ureq::Response::new(502, "Bad Gateway", "<html>").unwrap();
        assert_eq!(Failure::refused(502, page).code, "error");
    }
}
