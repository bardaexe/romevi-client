// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Joining a server by invite code, even one whose router forwards no port.
//!
//! The owner makes a code on the server's console (`invite`). The player types it in Servers;
//! the portal says which server it leads to (`POST /launcher/invites/resolve`): its address, the
//! port to connect to, its key (pinned as for a listed server), and whether to punch through its
//! router.
//!
//! **Punching.** Most home routers let a datagram in only from an address the PC inside sent to
//! first. So each socket that connects (the launcher's, for the sign-in and the lease, and the
//! game's own) first asks a public STUN server where its router puts it ([`super::stun`]), tells
//! the portal (`POST /launcher/punches`), and the server, waiting on the portal, sends that
//! address a few datagrams from its game port: its router then lets the player's connection in.
//! The connection's first packets, sent again until they get through, open the player's router
//! the other way. The game asks the launcher to tell the portal for its socket (the pipe's
//! `punch` request, [`super::join`]). A router that changes the port for every address it talks
//! to stops this; the join then fails as an unreachable server does.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

use super::join::{join_with, lease_heard, Joined, Portal};
use super::quic::{Failure, Link, Trust};

/// How long after the portal took the punch the connection starts: the server's knock is on its
/// way by then.
const HEAD_START: Duration = Duration::from_millis(300);
/// How long a punched connection may take: its first packets are sent again until the knock
/// has opened the server's router.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
/// HTTP statuses the portal answers with.
const UNAUTHORIZED: u16 = 401;
const NOT_FOUND: u16 = 404;
const TOO_MANY_REQUESTS: u16 = 429;
/// The most characters of a code sent to the portal.
const CODE_MAX: usize = 32;

/// Where an invite code leads, as the portal says.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Invited {
    pub server_id: String,
    pub name: String,
    pub address: String,
    pub port: u16,
    /// Punch through the server's router before connecting.
    pub punch: bool,
    /// The server key (64 hex), pinned.
    pub key: String,
    /// The STUN servers to ask (`host:port`).
    #[serde(default)]
    pub stun: Vec<String>,
}

impl Invited {
    /// `host:port` to connect to (`[ip]:port` for IPv6).
    pub(crate) fn host_port(&self) -> String {
        match self.address.parse::<IpAddr>() {
            Ok(ip) => SocketAddr::new(ip, self.port).to_string(),
            Err(_) => format!("{}:{}", self.address, self.port),
        }
    }
}

/// A launcher request to the portal with the player's token: its JSON answer.
fn call(path: &str, body: serde_json::Value) -> Result<ureq::Response, String> {
    let token = super::account::token()
        .ok_or_else(|| msg_str!("Sign in to your ROME VI account to play online.").to_string())?;
    let url = format!(
        "{}/api/v1/launcher/{path}",
        crate::core::brand::portal_url()
    );
    match super::account::agent()
        .post(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .send_json(body)
    {
        Ok(response) => Ok(response),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            super::account::forget();
            Err(msg_str!("Your sign-in has ended. Sign in again to play online.").into())
        }
        Err(ureq::Error::Status(NOT_FOUND, _)) => Err(msg_str!(
            "This code does not work. Check it, or ask the server's owner for a new one."
        )
        .into()),
        Err(ureq::Error::Status(TOO_MANY_REQUESTS, _)) => {
            Err(msg_str!("Too many tries. Wait a minute.").into())
        }
        Err(ureq::Error::Status(_, response)) => Err(super::account::portal_error(response)),
        Err(error) => Err(msg!("Could not reach the ROME VI portal: {e}", e = error)),
    }
}

/// The server an invite code leads to.
pub(crate) fn resolve(code: &str) -> Result<Invited, String> {
    let code: String = code.trim().chars().take(CODE_MAX).collect();
    if code.is_empty() {
        return Err(msg_str!("Type the invite code first.").into());
    }
    call("invites/resolve", json!({ "code": code }))?
        .into_json::<Invited>()
        .map_err(|error| error.to_string())
}

/// Asks the portal to have the server knock on `outside`, where a socket of ours is seen.
pub(crate) fn punch(server_id: &str, outside: SocketAddr) -> Result<(), String> {
    call(
        "punches",
        json!({ "server_id": server_id, "address": outside.to_string() }),
    )
    .map(|_| ())
}

/// [`super::join::join`] for a server behind a router: the connection is punched through it.
pub(crate) fn join_punched(
    address: SocketAddr,
    server_id: &str,
    pinned: Option<&str>,
    stun: &[String],
) -> Result<Joined, String> {
    let mut portal = Portal::launchers();
    let (id, stun) = (server_id.to_owned(), stun.to_vec());
    portal.connect = Box::new(move |address, trust| connect_punched(address, trust, &id, &stun));
    join_with(address, server_id, pinned, &portal, lease_heard())
}

/// A connection from a socket of its own, punched through the server's router first.
fn connect_punched(
    address: SocketAddr,
    trust: Trust,
    server_id: &str,
    stun: &[String],
) -> Result<Link, Failure> {
    let Trust::Key(key) = trust else {
        return Link::connect(address, trust, CONNECT_TIMEOUT);
    };
    let any: IpAddr = if address.is_ipv4() {
        Ipv4Addr::UNSPECIFIED.into()
    } else {
        Ipv6Addr::UNSPECIFIED.into()
    };
    let failed = |error: std::io::Error| Failure::Other(error.to_string());
    let socket = UdpSocket::bind((any, 0)).map_err(failed)?;
    let outside = super::stun::outside(&socket, stun).map_err(Failure::Other)?;
    punch(server_id, outside).map_err(Failure::Other)?;
    std::thread::sleep(HEAD_START);
    socket.set_read_timeout(None).map_err(failed)?;
    socket.set_nonblocking(true).map_err(failed)?;
    Link::connect_from(socket, address, key, CONNECT_TIMEOUT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_portal_s_answer_reads_and_names_where_to_connect() {
        let invited: Invited = serde_json::from_value(json!({
            "server_id": "0193b3f2-7c1a-7d2e-9f00-1234567890ab", "name": "Friends",
            "address": "2001:db8::7", "port": 61000, "punch": true, "key": "ab".repeat(32),
            "stun": ["stun.example.net:3478"], "expires_at": "2026-12-18T10:00:00Z"
        }))
        .unwrap();
        assert_eq!(invited.host_port(), "[2001:db8::7]:61000");
        assert!(invited.punch);
        let older: Invited = serde_json::from_value(json!({
            "server_id": "x", "name": "", "address": "203.0.113.4", "port": 46060,
            "punch": false, "key": ""
        }))
        .unwrap();
        assert_eq!(older.host_port(), "203.0.113.4:46060");
        assert!(older.stun.is_empty());
    }

    #[test]
    fn no_code_is_refused_without_asking_the_portal() {
        assert!(resolve("   ").is_err());
    }
}
