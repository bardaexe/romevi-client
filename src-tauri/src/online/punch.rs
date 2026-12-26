// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Joining a listed server whose router forwards no port.
//!
//! The portal lists such a server when its router keeps one port outside for every address it
//! talks to (the server checks with two STUN servers), with `punch: true` and that port.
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

use serde_json::json;

use super::join::{join_with, lease_heard, Joined, Portal, Purpose};
use super::quic::{Failure, Link, Trust};

/// How long after the portal took the punch the connection starts: the server's knock is on its
/// way by then.
const HEAD_START: Duration = Duration::from_millis(300);
/// How long a punched connection may take: its first packets are sent again until the knock
/// has opened the server's router.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
/// The STUN servers a socket asks where its router puts it: public, and the same ones servers
/// use by default.
pub(crate) const STUN: [&str; 2] = ["stun.cloudflare.com:3478", "stun.l.google.com:19302"];
/// HTTP statuses the portal answers with.
const UNAUTHORIZED: u16 = 401;
const TOO_MANY_REQUESTS: u16 = 429;

/// [`STUN`] as the join keeps it.
pub(crate) fn stun_servers() -> Vec<String> {
    STUN.iter().map(|name| (*name).to_owned()).collect()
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
        Err(ureq::Error::Status(TOO_MANY_REQUESTS, _)) => {
            Err(msg_str!("Too many tries. Wait a minute.").into())
        }
        Err(ureq::Error::Status(_, response)) => Err(super::account::portal_error(response)),
        Err(error) => Err(msg!("Could not reach the ROME VI portal: {e}", e = error)),
    }
}

/// The game's Join answer, with the STUN servers its socket asks when the server is behind a
/// router (`stun`): only then does the game punch.
pub(super) fn with_punch(
    mut answer: serde_json::Value,
    stun: Option<&[String]>,
) -> serde_json::Value {
    if let Some(stun) = stun {
        answer["punch"] = json!({ "stun": stun });
    }
    answer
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
    protocol: Option<&str>,
    stun: &[String],
    purpose: Purpose,
) -> Result<Joined, String> {
    let mut portal = Portal::launchers(purpose);
    let (id, stun) = (server_id.to_owned(), stun.to_vec());
    portal.connect = Box::new(move |address, trust| connect_punched(address, trust, &id, &stun));
    join_with(address, server_id, pinned, protocol, &portal, lease_heard())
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
    fn only_a_join_through_a_router_tells_the_game_to_punch() {
        let answer = json!({ "name": "Autumn_Leaf" });
        assert_eq!(with_punch(answer.clone(), None), answer);
        let stun = ["stun.example:3478".to_owned()];
        assert_eq!(
            with_punch(answer, Some(&stun)),
            json!({ "name": "Autumn_Leaf", "punch": { "stun": ["stun.example:3478"] } })
        );
    }

    #[test]
    fn the_stun_servers_are_host_and_port() {
        assert!(stun_servers().iter().all(|name| name.contains(':')));
    }
}
