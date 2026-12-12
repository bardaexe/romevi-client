//! The public server list, read from the ROME VI portal (`GET /api/v1/public/servers`).
//!
//! Servers are listed by the portal while they hold their license lease; the address is the one
//! they reach the portal from. The list is public: no account and no secret are sent.

use std::time::Duration;

use serde::{Deserialize, Serialize};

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
    pub address: String,
    pub port: u16,
    pub players: u32,
    pub max_players: u32,
    #[serde(default)]
    pub game_mode: String,
    #[serde(default)]
    pub version: String,
}

/// The longest search the portal accepts; longer text is cut, not refused.
const MAX_QUERY: usize = 64;
pub const PAGE: usize = 50;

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

/// One server as a `romevi://connect/<id>` link or Join names it: what the window shows before
/// joining, and where the game goes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Joinable {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub players: u32,
    pub max_players: u32,
    /// `None` while the server is not running (the portal gives no address then).
    pub address: Option<String>,
    pub port: Option<u16>,
    pub icon_url: Option<String>,
}

/// A server id as the portal writes it: a UUID, lowercase. Anything else is refused before any
/// request is made, so a link can't put text into the portal's address.
pub fn server_id(text: &str) -> Option<String> {
    let id = text.trim().to_ascii_lowercase();
    let shape = id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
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
        crate::brand::portal_url()
    );
    match agent().get(&url).call() {
        Ok(response) => {
            let mut body = Vec::new();
            use std::io::Read;
            response
                .into_reader()
                .take(1 << 20)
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
            Ok(server)
        }
        Err(ureq::Error::Status(404, _)) => Err(msg_str!(
            "This server is not on the server list: it may be private or gone."
        )
        .to_owned()),
        Err(ureq::Error::Status(429, _)) => {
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
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("ROMEVI/", env!("CARGO_PKG_VERSION")))
        .try_proxy_from_env(true)
        .build()
}

/// Reads one page of the list. Errors are sentences for the window.
pub fn fetch(query: &str, offset: usize) -> Result<Page, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("ROMEVI/", env!("CARGO_PKG_VERSION")))
        .try_proxy_from_env(true)
        .build();
    let response = agent
        .get(&url(&crate::brand::portal_url(), query, offset))
        .call();
    match response {
        Ok(response) => {
            let mut body = Vec::new();
            use std::io::Read;
            response
                .into_reader()
                .take(4 << 20)
                .read_to_end(&mut body)
                .map_err(|_| msg_str!("The server list could not be read.").to_owned())?;
            let mut page: Page = serde_json::from_slice(&body)
                .map_err(|_| msg_str!("The server list could not be read.").to_owned())?;
            page.servers.retain(|s| s.port > 0 && !s.address.is_empty());
            Ok(page)
        }
        Err(ureq::Error::Status(429, _)) => {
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
            "https://p/api/v1/public/servers?limit=50&offset=0"
        );
        assert_eq!(
            url("https://p", " Vice & co ", 50),
            "https://p/api/v1/public/servers?limit=50&offset=50&q=Vice%20%26%20co"
        );
        assert_eq!(
            url("https://p", &"x".repeat(200), 0).len(),
            "https://p/api/v1/public/servers?limit=50&offset=0&q=".len() + MAX_QUERY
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
    }

    #[test]
    fn the_portal_page_parses() {
        let page: Page = serde_json::from_str(r#"{"total":1,"servers":[{"id":"a","name":"Vice","description":"","tags":["rp"],"owner":"o","address":"1.2.3.4","port":46060,"players":3,"max_players":8,"game_mode":"free-roam","version":"10","upvotes":0,"online_since":"2026-12-11T00:00:00Z"}]}"#).unwrap();
        assert_eq!(page.servers[0].port, 46060);
    }
}
