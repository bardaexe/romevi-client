// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! ROME VI servers on the home network (and on this PC, on any port), found without the portal:
//! Servers shows them as "On this network".
//!
//! The launcher sends `ROMEVI-LAN? 1 <nonce>` in one UDP datagram to each of [`PORTS`] at the
//! network's broadcast addresses and at `127.0.0.1`; each server answers on the first of those
//! ports that was free when it started, from a home address only, with
//! `ROMEVI-LAN! 1 <nonce> <base64 JSON>`: its public facts (as `PUBLIC 1`), the game port to join
//! at the address the answer came from, and its server key. Answers are read for
//! [`LISTEN_FOR`].
//!
//! An answer proves nothing (anyone on the network could send one), so joining pins the key it
//! names: the server that answers must hold it. A server that names a portal id is checked
//! against the key the portal vouches for, as a listed one is ([`super::join`]).

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD_NO_PAD;
use base64::Engine as _;
use serde::Deserialize;

use super::join::ServerInfo;
use super::local::LocalServer;

/// The UDP ports servers answer on (the server's `romevi_session::lan::PORTS`).
pub(crate) const PORTS: RangeInclusive<u16> = 46070..=46077;
/// What a question starts with.
const QUESTION: &str = "ROMEVI-LAN? 1 ";
/// What an answer starts with.
const ANSWER: &str = "ROMEVI-LAN! 1 ";
/// The largest datagram read.
const LARGEST: usize = 1200;
/// Random bytes in a question's nonce (twice as many hex digits).
const NONCE_BYTES: usize = 16;
/// How long answers are read.
pub(crate) const LISTEN_FOR: Duration = Duration::from_millis(600);
/// A server key's hex digits.
const KEY_DIGITS: usize = 64;
/// The most servers taken from one look.
const MOST: usize = 32;
/// An address no packet goes to: connecting a UDP socket there only picks the interface the PC
/// reaches the internet by, whose network is the one asked.
const ROUTE_PROBE: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)), 9);
/// IPv6 unique local (`fc00::/7`) and link-local (`fe80::/10`) addresses: mask and value of the
/// first 16 bits.
const UNIQUE_LOCAL: (u16, u16) = (0xfe00, 0xfc00);
const LINK_LOCAL_V6: (u16, u16) = (0xffc0, 0xfe80);

/// What a server says about itself on the home network.
#[derive(Deserialize)]
struct Found {
    port: u16,
    key: String,
    info: ServerInfo,
}

/// Whether `ip` is this PC or on a home network: loopback, private, link-local (and IPv6's
/// unique local and link-local).
pub(crate) fn is_home(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        IpAddr::V6(ip) => {
            let first = ip.segments()[0];
            ip.is_loopback()
                || first & UNIQUE_LOCAL.0 == UNIQUE_LOCAL.1
                || first & LINK_LOCAL_V6.0 == LINK_LOCAL_V6.1
        }
    }
}

/// What an answer to the question with `nonce` says, if `datagram` is one.
fn read_answer(datagram: &[u8], nonce: &str) -> Option<Found> {
    let text = std::str::from_utf8(datagram).ok()?;
    let (answered, word) = text.strip_prefix(ANSWER)?.split_once(' ')?;
    if answered != nonce {
        return None;
    }
    let found: Found = serde_json::from_slice(&STANDARD_NO_PAD.decode(word).ok()?).ok()?;
    let key_ok = found.key.len() == KEY_DIGITS && found.key.bytes().all(|b| b.is_ascii_hexdigit());
    (found.port != 0 && key_ok).then_some(found)
}

/// The server an answer from `from` names, as Servers shows it: at the answer's address and the
/// port it names, with its key to pin.
fn server(from: IpAddr, found: Found) -> Option<LocalServer> {
    let mut server = super::local::joinable(found.port, found.info)?;
    server.address = SocketAddr::new(from.to_canonical(), found.port).to_string();
    server.key = Some(found.key.to_ascii_lowercase());
    Some(super::local::with_page(server, None))
}

/// Where the question goes: this PC and the broadcast addresses, on every port.
fn targets() -> Vec<SocketAddr> {
    let mut hosts = vec![
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V4(Ipv4Addr::BROADCAST),
    ];
    // The directed broadcast of the network the PC reaches the internet by (a /24 at home).
    let route = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| socket.connect(ROUTE_PROBE).and(socket.local_addr()));
    if let Ok(SocketAddr::V4(local)) = route {
        if local.ip().is_private() {
            let [a, b, c, _] = local.ip().octets();
            hosts.push(IpAddr::V4(Ipv4Addr::new(a, b, c, u8::MAX)));
        }
    }
    hosts
        .into_iter()
        .flat_map(|host| PORTS.map(move |port| SocketAddr::new(host, port)))
        .collect()
}

/// The servers that answer within [`LISTEN_FOR`]; blocks that long.
pub(crate) fn find() -> Vec<LocalServer> {
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else {
        return Vec::new();
    };
    let _ = socket.set_broadcast(true);
    let Ok(nonce) = super::join::random::<NONCE_BYTES>() else {
        return Vec::new();
    };
    let nonce = super::join::hex(&nonce);
    let question = format!("{QUESTION}{nonce}");
    for target in targets() {
        let _ = socket.send_to(question.as_bytes(), target);
    }
    listen(&socket, &nonce, Instant::now() + LISTEN_FOR)
}

/// The answers `socket` reads until `deadline`, each server once.
fn listen(socket: &UdpSocket, nonce: &str, deadline: Instant) -> Vec<LocalServer> {
    let mut seen = HashSet::new();
    let mut servers = Vec::new();
    let mut buffer = [0u8; LARGEST];
    while servers.len() < MOST {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || socket.set_read_timeout(Some(left)).is_err() {
            break;
        }
        let Ok((read, from)) = socket.recv_from(&mut buffer) else {
            break;
        };
        if !is_home(from.ip()) {
            continue;
        }
        let Some(found) = read_answer(&buffer[..read], nonce) else {
            continue;
        };
        if let Some(server) = server(from.ip(), found) {
            if seen.insert(server.address.clone()) {
                servers.push(server);
            }
        }
    }
    servers.sort_by(|a, b| a.name.cmp(&b.name).then(a.address.cmp(&b.address)));
    servers
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NONCE: &str = "00112233445566778899aabbccddeeff";

    fn answer(nonce: &str, port: u16) -> Vec<u8> {
        let found = json!({
            "port": port, "key": "AB".repeat(32),
            "info": { "name": "Home", "protocol": "19", "mode": "free-roam", "players": 1,
                "capacity": 8, "password": false, "sign_in": true, "launcher": true,
                "public_key": "cd".repeat(32) }
        });
        let word = STANDARD_NO_PAD.encode(found.to_string());
        format!("{ANSWER}{nonce} {word}").into_bytes()
    }

    #[test]
    fn only_home_addresses_count() {
        for home in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.9",
            "169.254.1.1",
        ] {
            assert!(is_home(home.parse().unwrap()), "{home}");
        }
        for home in ["fd00::1", "fe80::1", "::1", "::ffff:192.168.1.9"] {
            assert!(is_home(home.parse().unwrap()), "{home}");
        }
        for away in ["8.8.8.8", "100.64.0.1", "2001:db8::1"] {
            assert!(!is_home(away.parse().unwrap()), "{away}");
        }
    }

    #[test]
    fn an_answer_counts_for_its_own_question_only() {
        let found = read_answer(&answer(NONCE, 46060), NONCE).unwrap();
        assert_eq!(found.port, 46060);
        assert!(read_answer(&answer(NONCE, 46060), "ffeeddccbbaa99887766554433221100").is_none());
        assert!(read_answer(&answer(NONCE, 0), NONCE).is_none());
        assert!(read_answer(b"ROMEVI-LAN! 1 nonsense", NONCE).is_none());
    }

    #[test]
    fn a_server_answering_on_this_pc_is_found_with_its_key_to_pin() {
        let server_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let target = server_socket.local_addr().unwrap();
        let asker = UdpSocket::bind("127.0.0.1:0").unwrap();
        let replying = std::thread::spawn(move || {
            let mut buffer = [0u8; LARGEST];
            let (read, from) = server_socket.recv_from(&mut buffer).unwrap();
            let question = std::str::from_utf8(&buffer[..read]).unwrap().to_owned();
            let nonce = question.strip_prefix(QUESTION).unwrap();
            server_socket.send_to(&answer(nonce, 46061), from).unwrap();
            server_socket.send_to(&answer(nonce, 46061), from).unwrap();
        });
        asker
            .send_to(format!("{QUESTION}{NONCE}").as_bytes(), target)
            .unwrap();
        let found = listen(&asker, NONCE, Instant::now() + Duration::from_secs(2));
        replying.join().unwrap();
        assert_eq!(found.len(), 1, "the same server once");
        assert_eq!(found[0].address, "127.0.0.1:46061");
        assert_eq!(found[0].key.as_deref(), Some("ab".repeat(32).as_str()));
        assert_eq!(found[0].name, "Home");
    }
}
