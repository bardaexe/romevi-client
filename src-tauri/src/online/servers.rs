// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The public server list, read from the ROME VI portal (`GET /api/v1/public/servers`).
//!
//! Servers are listed by the portal while they hold their license lease; the address is the one
//! they reach the portal from. The list is public: no account and no secret are sent.

use serde::{Deserialize, Serialize};

use super::remembered::{self, Flights, Kind};

/// HTTP status: no such thing on the portal.
const NOT_FOUND: u16 = 404;
/// HTTP status: the portal asks this network to slow down.
const TOO_MANY_REQUESTS: u16 = 429;
/// A UUID as text, in characters.
const UUID_LEN: usize = 36;
/// Where a UUID's text has its dashes.
const UUID_DASHES: [usize; 4] = [8, 13, 18, 23];
/// The most a server's page may be, in bytes.
const PAGE_MAX_BYTES: u64 = 1 << 20;
/// The most the server list may be, in bytes.
const LIST_MAX_BYTES: u64 = 4 << 20;

/// The server list. Its user agent is the launcher's (`ROMEVI/<version>`).
pub(crate) const SERVERS_HTTP: crate::net::http::Http = crate::net::http::Http::total(15)
    .connect(8)
    .proxy_from_env();

/// One page of the list, busiest first.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    pub total: usize,
    pub servers: Vec<Listing>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Listing {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub owner: String,
    /// The owner's user id on the portal (not shown).
    #[serde(default)]
    pub owner_id: Option<String>,
    /// The server's country (ISO 3166-1 two letters), or empty.
    #[serde(default)]
    pub region: String,
    pub address: String,
    pub port: u16,
    pub players: u32,
    pub max_players: u32,
    #[serde(default)]
    pub game_mode: String,
    #[serde(default)]
    pub upvotes: i64,
    #[serde(default)]
    pub online_since: Option<String>,
    /// The server's icon, made absolute on the portal ([`absolute`]).
    #[serde(default)]
    pub icon_url: Option<String>,
}

/// The longest search the portal accepts; longer text is cut, not refused.
const MAX_QUERY: usize = 64;
/// The most the portal sends at once: the window searches and filters the whole list itself,
/// as the portal's own page does.
pub const PAGE: usize = 500;

fn url(base: &str, query: &str, offset: usize) -> String {
    let mut url = format!("{base}/api/v1/public/servers?limit={PAGE}&offset={offset}");
    let query: String = query.trim().chars().take(MAX_QUERY).collect();
    if !query.is_empty() {
        url.push_str("&q=");
        url.push_str(&urlencoding(&query));
    }
    url
}

fn urlencoding(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// One server as a `romevi://connect/<id>` link or Join names it, and as its page in the window
/// shows it (`GET /api/v1/public/servers/{id}/page`): what the window shows before joining, and
/// where the game goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Joinable {
    pub id: String,
    pub name: String,
    pub owner: String,
    #[serde(default, deserialize_with = "nullable")]
    pub players: u32,
    #[serde(default, deserialize_with = "nullable")]
    pub max_players: u32,
    /// `None` while the server is not running (the portal gives no address then).
    pub address: Option<String>,
    pub port: Option<u16>,
    pub icon_url: Option<String>,
    #[serde(default)]
    pub banner_url: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub description: String,
    #[serde(default, deserialize_with = "nullable")]
    pub tags: Vec<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub region: String,
    /// What the owner wrote about the server: label and value, as text.
    #[serde(default, deserialize_with = "nullable")]
    pub details: Vec<Detail>,
    #[serde(default, deserialize_with = "nullable")]
    pub upvotes: i64,
    #[serde(default, deserialize_with = "nullable")]
    pub online: bool,
    #[serde(default)]
    pub online_since: Option<String>,
    /// The most players at once in the last 24 hours.
    #[serde(default, deserialize_with = "nullable")]
    pub peak_24h: u32,
    /// The server key the portal vouches for (64 hex), while it is online; null for a server too
    /// old to speak QUIC. Join pins it (romevi/online.rs). Not sent to the window.
    #[serde(default, skip_serializing)]
    pub key: Option<String>,
    /// While online: the server is behind a router players punch through to join, and `port` is
    /// the port the router shows outside (romevi/punch.rs). Not sent to the window.
    #[serde(default, deserialize_with = "nullable", skip_serializing)]
    pub punch: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Detail {
    pub label: String,
    pub value: String,
}

/// A field the portal sends as null when it has no value (an offline server's players): its
/// default.
fn nullable<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Option::unwrap_or_default)
}

/// A picture's address on the portal, made absolute: the portal sends paths (`/api/v1/...`).
/// Anything but a path or an https address is dropped.
pub(crate) fn absolute(base: &str, url: Option<String>) -> Option<String> {
    let url = url?;
    if url.starts_with('/') && !url.starts_with("//") {
        Some(format!("{base}{url}"))
    } else if url.starts_with("https://") {
        Some(url)
    } else {
        None
    }
}

/// A server id as the portal writes it: a UUID, lowercase. Anything else is refused before any
/// request is made, so a link can't put text into the portal's address.
pub fn server_id(text: &str) -> Option<String> {
    let id = text.trim().to_ascii_lowercase();
    let shape = id.len() == UUID_LEN
        && id.bytes().enumerate().all(|(i, byte)| {
            if UUID_DASHES.contains(&i) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        });
    shape.then_some(id)
}

/// The world a server's online saves are kept under (`ROMEVI_SERVER_WORLD`): its id's 32 hex
/// digits.
pub fn world_of(id: &str) -> String {
    id.replace('-', "")
}

/// One listed server's page on the portal (`GET /api/v1/public/servers/{id}/page`).
pub fn by_id(id: &str) -> Result<Joinable, String> {
    let id = server_id(id).ok_or(msg_str!("That is not a ROME VI server link."))?;
    let url = format!(
        "{}/api/v1/public/servers/{id}/page",
        crate::core::brand::portal_url()
    );
    match agent().get(&url).call() {
        Ok(response) => {
            let mut body = Vec::new();
            use std::io::Read;
            response
                .into_reader()
                .take(PAGE_MAX_BYTES)
                .read_to_end(&mut body)
                .map_err(|_| msg_str!("The server's page could not be read.").to_owned())?;
            let mut server: Joinable = serde_json::from_slice(&body)
                .map_err(|_| msg_str!("The server's page could not be read.").to_owned())?;
            if server.id != id {
                return Err(msg_str!("The server's page could not be read.").to_owned());
            }
            if server.address.as_deref().is_some_and(str::is_empty) || server.port == Some(0) {
                server.address = None;
                server.port = None;
            }
            let base = crate::core::brand::portal_url();
            server.icon_url = absolute(&base, server.icon_url.take());
            server.banner_url = absolute(&base, server.banner_url.take());
            Ok(server)
        }
        Err(ureq::Error::Status(NOT_FOUND, _)) => Err(msg_str!(
            "This server is not on the server list: it may be private or gone."
        )
        .to_owned()),
        Err(ureq::Error::Status(TOO_MANY_REQUESTS, _)) => {
            Err(msg_str!("Too many requests. Try again in a moment.").to_owned())
        }
        Err(ureq::Error::Status(..)) => {
            Err(msg_str!("The server list is unavailable right now.").to_owned())
        }
        Err(ureq::Error::Transport(_)) => {
            Err(msg_str!("Can't reach the server list. Check your connection.").to_owned())
        }
    }
}

fn agent() -> ureq::Agent {
    SERVERS_HTTP.agent()
}

/// The whole list: from here while it was asked for just now, else from the portal, which one
/// request asks at a time. Joining never reads it ([`by_id`]).
pub fn list() -> Result<Page, String> {
    static ON_ITS_WAY: Flights<Result<Page, String>> = Flights::new();
    let here = remembered::here();
    let known = || {
        let known = here.current("", &Kind::Servers, None)?;
        serde_json::from_value(known).ok()
    };
    let read = || {
        if let Some(known) = known() {
            return Ok(known);
        }
        let changes = here.changes();
        let page = fetch("", 0)?;
        if let Ok(value) = serde_json::to_value(&page) {
            here.keep("", &Kind::Servers, value, Some(0), changes);
        }
        Ok(page)
    };
    ON_ITS_WAY.ask(&Kind::Servers.key(), || 0, read)
}

/// Reads one page of the list. Errors are sentences for the window.
pub fn fetch(query: &str, offset: usize) -> Result<Page, String> {
    let agent = agent();
    let response = agent
        .get(&url(&crate::core::brand::portal_url(), query, offset))
        .call();
    match response {
        Ok(response) => {
            let mut body = Vec::new();
            use std::io::Read;
            response
                .into_reader()
                .take(LIST_MAX_BYTES)
                .read_to_end(&mut body)
                .map_err(|_| msg_str!("The server list could not be read.").to_owned())?;
            let mut page: Page = serde_json::from_slice(&body)
                .map_err(|_| msg_str!("The server list could not be read.").to_owned())?;
            page.servers.retain(|s| s.port > 0 && !s.address.is_empty());
            let base = crate::core::brand::portal_url();
            for server in &mut page.servers {
                server.icon_url = absolute(&base, server.icon_url.take());
            }
            Ok(page)
        }
        Err(ureq::Error::Status(TOO_MANY_REQUESTS, _)) => {
            Err(msg_str!("Too many requests. Try again in a moment.").to_owned())
        }
        Err(ureq::Error::Status(..)) => {
            Err(msg_str!("The server list is unavailable right now.").to_owned())
        }
        Err(ureq::Error::Transport(_)) => {
            Err(msg_str!("Can't reach the server list. Check your connection.").to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_are_encoded_and_bounded() {
        assert_eq!(
            url("https://p", "", 0),
            "https://p/api/v1/public/servers?limit=500&offset=0"
        );
        assert_eq!(
            url("https://p", " Vice & co ", 500),
            "https://p/api/v1/public/servers?limit=500&offset=500&q=Vice%20%26%20co"
        );
        assert_eq!(
            url("https://p", &"x".repeat(200), 0).len(),
            "https://p/api/v1/public/servers?limit=500&offset=0&q=".len() + MAX_QUERY
        );
    }

    #[test]
    fn only_server_ids_are_asked_for() {
        let id = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";
        assert_eq!(server_id(&id.to_uppercase()).as_deref(), Some(id));
        assert_eq!(world_of(id), "0193b3f27c1a7d2e9f001234567890ab");
        assert_eq!(server_id("../../admin"), None);
        assert_eq!(server_id("0193b3f2-7c1a-7d2e-9f00-1234567890a?"), None);
        assert_eq!(server_id(""), None);
    }

    #[test]
    fn a_server_page_parses() {
        let page: Joinable = serde_json::from_str(r#"{"id":"0193b3f2-7c1a-7d2e-9f00-1234567890ab","name":"Vice","owner":"o","description":"","tags":[],"region":"","details":[],"upvotes":1,"online":true,"address":"1.2.3.4","port":46060,"players":3,"max_players":8,"version":"10","online_since":null,"peak_24h":4,"icon_url":null,"banner_url":null}"#).unwrap();
        assert_eq!(
            (page.address.as_deref(), page.port),
            (Some("1.2.3.4"), Some(46060))
        );
        assert_eq!(page.key, None, "a page from before server keys");
        let page: Joinable = serde_json::from_str(r#"{"id":"0193b3f2-7c1a-7d2e-9f00-1234567890ab","name":"Vice","owner":"o","online":true,"address":"1.2.3.4","port":46060,"players":3,"max_players":8,"key":"3fa9c1d2e5b6a7980f1e2d3c4b5a69788f9e0d1c2b3a4958677889900aabbcc0","icon_url":null}"#).unwrap();
        assert_eq!(
            page.key.as_deref(),
            Some("3fa9c1d2e5b6a7980f1e2d3c4b5a69788f9e0d1c2b3a4958677889900aabbcc0")
        );
        // The window never gets it.
        assert!(serde_json::to_value(&page).unwrap().get("key").is_none());
        // Offline: no address, and null players.
        let page: Joinable = serde_json::from_str(r#"{"id":"0193b3f2-7c1a-7d2e-9f00-1234567890ab","name":"Vice","owner":"o","description":"","tags":["rp"],"region":"DE","details":[{"label":"Discord","value":"https://discord.gg/x"}],"upvotes":1,"online":false,"address":null,"port":null,"players":null,"max_players":null,"version":null,"online_since":null,"peak_24h":4,"icon_url":null,"banner_url":"/b"}"#).unwrap();
        assert_eq!((page.players, page.max_players, page.online), (0, 0, false));
        assert_eq!(page.details[0].label, "Discord");
    }

    #[test]
    fn the_portal_page_parses() {
        let page: Page = serde_json::from_str(r#"{"total":1,"servers":[{"id":"a","name":"Vice","description":"","tags":["rp"],"owner":"o","address":"1.2.3.4","port":46060,"players":3,"max_players":8,"game_mode":"free-roam","version":"10","upvotes":0,"online_since":"2026-12-11T00:00:00Z"}]}"#).unwrap();
        assert_eq!(page.servers[0].port, 46060);
        // The fields the list shows since the portal's own page does.
        let page: Page = serde_json::from_str(r#"{"total":1,"servers":[{"id":"a","name":"Vice","description":"","tags":[],"owner":"o","owner_id":"0193b3f2-7c1a-7d2e-9f00-1234567890ab","region":"DE","address":"1.2.3.4","port":46060,"players":3,"max_players":8,"game_mode":"free-roam","version":"10","upvotes":2,"online_since":"2026-12-11T00:00:00Z","icon_url":"/api/v1/public/servers/a/pictures/icon/t"}]}"#).unwrap();
        let server = &page.servers[0];
        assert_eq!((server.region.as_str(), server.upvotes), ("DE", 2));
        assert_eq!(
            server.icon_url.as_deref(),
            Some("/api/v1/public/servers/a/pictures/icon/t")
        );
    }

    #[test]
    fn pictures_are_made_absolute_on_the_portal() {
        let base = "https://portal.romevi.net";
        assert_eq!(
            absolute(base, Some("/api/v1/public/avatars/u/t".into())).as_deref(),
            Some("https://portal.romevi.net/api/v1/public/avatars/u/t")
        );
        assert_eq!(
            absolute(base, Some("https://cdn.example/x.png".into())).as_deref(),
            Some("https://cdn.example/x.png")
        );
        assert_eq!(absolute(base, Some("//evil/x".into())), None);
        assert_eq!(absolute(base, Some("javascript:alert(1)".into())), None);
        assert_eq!(absolute(base, None), None);
    }
}
