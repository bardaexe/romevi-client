// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! ROME VI servers on the home network (and on this PC, on any port), found without the portal:
//! Servers shows them as "On this network". A virtual network (Radmin VPN, Hamachi, ZeroTier,
//! Tailscale and the like) counts as well: its adapter is one of this PC's networks.
//!
//! The launcher sends `ROMEVI-LAN? 1 <nonce>` in one UDP datagram to each of [`PORTS`] at the
//! broadcast address of each of this PC's networks and at `127.0.0.1`; each server answers on the
//! first of those ports that was free when it started, to "this network" only ([`on_network`]:
//! a home address, or a host on the network of one of the PC's interfaces), with
//! `ROMEVI-LAN! 1 <nonce> <base64 JSON>`: its public facts (as `PUBLIC 1`), the game port to join
//! at the address the answer came from, and its server key. Answers are read for
//! [`LISTEN_FOR`].
//!
//! An answer proves nothing (anyone on the network could send one), so joining pins the key it
//! names: the server that answers must hold it. A server that names a portal id is checked
//! against the key the portal vouches for, as a listed one is ([`super::join`]).

use std::collections::HashSet;
use std::io::ErrorKind;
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
/// How long reading rests after an error of the socket, so that one that stays does not keep it busy.
const AFTER_AN_ERROR: Duration = Duration::from_millis(10);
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
/// The widest IPv4 network of an interface that counts as "this network": a /8, as virtual
/// networks such as Radmin VPN (26.0.0.0/8) and Hamachi (25.0.0.0/8) give their adapters (the
/// server's `romevi_session::lan::WIDEST_V4`).
const WIDEST_V4: u8 = 8;
/// The widest IPv6 network of an interface that counts: a /64, one link's network.
const WIDEST_V6: u8 = 64;
/// IPv4 prefixes from this length on (/31, /32) are point-to-point: no broadcast address.
const POINT_TO_POINT_V4: u8 = 31;

/// A network one of this PC's interfaces is on: the interface's address and its prefix length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Subnet {
    address: IpAddr,
    prefix: u8,
}

impl Subnet {
    /// The IPv4 network mask, if this is an IPv4 network no wider than [`WIDEST_V4`].
    fn mask_v4(&self) -> Option<(Ipv4Addr, u32)> {
        match self.address.to_canonical() {
            IpAddr::V4(own) if (WIDEST_V4..=32).contains(&self.prefix) => Some((
                own,
                u32::MAX
                    .checked_shl(32 - u32::from(self.prefix))
                    .unwrap_or(0),
            )),
            _ => None,
        }
    }

    /// Whether `ip` is a single host on this network (not its broadcast, multicast or
    /// unspecified address), the network no wider than [`WIDEST_V4`] / [`WIDEST_V6`].
    fn contains(&self, ip: IpAddr) -> bool {
        match (self.address.to_canonical(), ip.to_canonical()) {
            (IpAddr::V4(_), IpAddr::V4(ip)) => {
                let Some((own, mask)) = self.mask_v4() else {
                    return false;
                };
                let broadcast = self.prefix < POINT_TO_POINT_V4 && u32::from(ip) | mask == u32::MAX;
                !ip.is_unspecified()
                    && (own == ip
                        || (u32::from(own) & mask == u32::from(ip) & mask
                            && !broadcast
                            && !ip.is_multicast()
                            && !ip.is_broadcast()))
            }
            (IpAddr::V6(own), IpAddr::V6(ip)) => {
                if !(WIDEST_V6..=128).contains(&self.prefix) || ip.is_unspecified() {
                    return false;
                }
                let mask = u128::MAX
                    .checked_shl(128 - u32::from(self.prefix))
                    .unwrap_or(0);
                own == ip || (u128::from(own) & mask == u128::from(ip) & mask && !ip.is_multicast())
            }
            _ => false,
        }
    }

    /// The directed broadcast address of an IPv4 network that has one.
    fn broadcast(&self) -> Option<Ipv4Addr> {
        let (own, mask) = self.mask_v4()?;
        (self.prefix < POINT_TO_POINT_V4).then(|| Ipv4Addr::from(u32::from(own) | !mask))
    }
}

/// The networks of this PC's interfaces that are up (none when they cannot be read).
fn interfaces() -> Vec<Subnet> {
    let Ok(interfaces) = if_addrs::get_if_addrs() else {
        return Vec::new();
    };
    interfaces
        .into_iter()
        .filter(|interface| interface.is_oper_up() && !interface.is_loopback())
        .map(|interface| match interface.addr {
            if_addrs::IfAddr::V4(v4) => Subnet {
                address: v4.ip.into(),
                prefix: v4.prefixlen,
            },
            if_addrs::IfAddr::V6(v6) => Subnet {
                address: v6.ip.into(),
                prefix: v6.prefixlen,
            },
        })
        .collect()
}

/// Whether `ip` is a home address or a host on one of `subnets`.
fn on_network_of(ip: IpAddr, subnets: &[Subnet]) -> bool {
    is_home(ip) || subnets.iter().any(|subnet| subnet.contains(ip))
}

/// Whether `ip` is on "this network": a home address, or a host on the network of one of this
/// PC's interfaces that are up (a virtual network's adapter, such as Radmin VPN's, is one).
pub(crate) fn on_network(ip: IpAddr) -> bool {
    on_network_of(ip, &interfaces())
}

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
    Some(server)
}

/// The hosts the question goes to: this PC, the limited broadcast (Windows sends it out of one
/// interface only), the /24 of the network the PC reaches the internet by (`route`, at home), and
/// the directed broadcast of each of `subnets` (each network, virtual ones included).
fn hosts(route: Option<Ipv4Addr>, subnets: &[Subnet]) -> Vec<IpAddr> {
    let mut hosts = vec![Ipv4Addr::LOCALHOST, Ipv4Addr::BROADCAST];
    if let Some(local) = route.filter(Ipv4Addr::is_private) {
        let [a, b, c, _] = local.octets();
        hosts.push(Ipv4Addr::new(a, b, c, u8::MAX));
    }
    hosts.extend(subnets.iter().filter_map(Subnet::broadcast));
    let mut seen = HashSet::new();
    hosts.retain(|host| seen.insert(*host));
    hosts.into_iter().map(IpAddr::V4).collect()
}

/// Where the question goes: [`hosts`], on every port.
fn targets(subnets: &[Subnet]) -> Vec<SocketAddr> {
    let route = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| socket.connect(ROUTE_PROBE).and(socket.local_addr()));
    let route = match route {
        Ok(SocketAddr::V4(local)) => Some(*local.ip()),
        _ => None,
    };
    hosts(route, subnets)
        .into_iter()
        .flat_map(|host| PORTS.map(move |port| SocketAddr::new(host, port)))
        .collect()
}

/// The servers on this network to join, each by the portal id it names; blocks for
/// [`LISTEN_FOR`].
pub(crate) fn find() -> Vec<LocalServer> {
    let named = |server| super::local::with_page(server, None);
    answers().into_iter().map(named).collect()
}

/// [`find`] for Servers: with their portal pages, as far as they are known
/// ([`super::local::for_list`]).
pub(crate) fn find_for_list() -> Vec<LocalServer> {
    let shown = super::local::for_list;
    answers().into_iter().map(shown).collect()
}

/// The servers that answer within [`LISTEN_FOR`], by their local ids; blocks that long.
pub(super) fn answers() -> Vec<LocalServer> {
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else {
        return Vec::new();
    };
    let _ = socket.set_broadcast(true);
    let Ok(nonce) = super::join::random::<NONCE_BYTES>() else {
        return Vec::new();
    };
    let nonce = super::join::hex(&nonce);
    let question = format!("{QUESTION}{nonce}");
    let subnets = interfaces();
    for target in targets(&subnets) {
        let _ = socket.send_to(question.as_bytes(), target);
    }
    listen(&socket, &nonce, &subnets, Instant::now() + LISTEN_FOR)
}

/// The answers `socket` reads until `deadline` from "this network" (home addresses and hosts on
/// `subnets`), each server once. Nothing but the deadline ends it: Windows tells the socket of every
/// closed port it asked as a failed read (`WSAECONNRESET`), those of this PC at once, long before
/// another PC can answer.
fn listen(
    socket: &UdpSocket,
    nonce: &str,
    subnets: &[Subnet],
    deadline: Instant,
) -> Vec<LocalServer> {
    let mut seen = HashSet::new();
    let mut servers = Vec::new();
    let mut buffer = [0u8; LARGEST];
    while servers.len() < MOST {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || socket.set_read_timeout(Some(left)).is_err() {
            break;
        }
        let (read, from) = match socket.recv_from(&mut buffer) {
            Ok(heard) => heard,
            Err(error) => {
                // These took their time already, or come once for each datagram sent.
                let bounded = matches!(
                    error.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::ConnectionReset
                );
                if !bounded {
                    std::thread::sleep(AFTER_AN_ERROR.min(left));
                }
                continue;
            }
        };
        if !on_network_of(from.ip(), subnets) {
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

    fn subnet(address: &str, prefix: u8) -> Subnet {
        Subnet {
            address: address.parse().unwrap(),
            prefix,
        }
    }

    #[test]
    fn a_virtual_network_of_this_pc_counts() {
        let ours = [
            subnet("26.10.20.30", 8),
            subnet("25.1.2.3", 8),
            subnet("100.101.102.103", 10),
        ];
        for friend in ["26.99.1.2", "25.200.0.9", "100.64.0.1", "::ffff:26.99.1.2"] {
            assert!(on_network_of(friend.parse().unwrap(), &ours), "{friend}");
            assert!(!on_network_of(friend.parse().unwrap(), &[]), "{friend}");
        }
        for away in ["27.0.0.1", "100.128.0.1", "8.8.8.8", "26.255.255.255"] {
            assert!(!on_network_of(away.parse().unwrap(), &ours), "{away}");
        }
        assert!(!subnet("203.0.113.4", 0).contains("8.8.8.8".parse().unwrap()));
        assert!(subnet("2001:db8:1:2::7", 64).contains("2001:db8:1:2::9".parse().unwrap()));
        assert!(!subnet("2001:db8::7", 32).contains("2001:db8:9::1".parse().unwrap()));
    }

    #[test]
    fn the_question_goes_to_every_network_broadcast() {
        let subnets = [
            subnet("192.168.1.9", 24),
            subnet("26.10.20.30", 8),
            subnet("100.80.0.2", 32),
            subnet("2001:db8::7", 64),
            subnet("5.6.7.8", 4),
        ];
        let hosts = hosts(Some("192.168.1.9".parse().unwrap()), &subnets);
        let want: Vec<IpAddr> = [
            "127.0.0.1",
            "255.255.255.255",
            "192.168.1.255",
            "26.255.255.255",
        ]
        .iter()
        .map(|host| host.parse().unwrap())
        .collect();
        assert_eq!(hosts, want);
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
    fn closed_ports_on_this_pc_do_not_end_the_look_before_another_pc_answers() {
        /// Another PC's answer, a long way off; and far longer than it takes on any machine.
        const ANSWERS_AFTER: Duration = Duration::from_millis(300);
        const LOOK: Duration = Duration::from_secs(3);
        let asker = UdpSocket::bind("127.0.0.1:0").unwrap();
        let at = asker.local_addr().unwrap();
        // Ports that were free a moment ago, as many as a look asks here: nobody listens on them.
        let free: Vec<UdpSocket> = PORTS
            .map(|_| UdpSocket::bind("127.0.0.1:0").unwrap())
            .collect();
        let closed: Vec<SocketAddr> = free.iter().map(|s| s.local_addr().unwrap()).collect();
        drop(free);
        for port in closed {
            asker.send_to(b"anybody?", port).unwrap();
        }
        let answering = std::thread::spawn(move || {
            std::thread::sleep(ANSWERS_AFTER);
            let server = UdpSocket::bind("127.0.0.1:0").unwrap();
            server.send_to(&answer(NONCE, 46061), at).unwrap();
        });
        let found = listen(&asker, NONCE, &[], Instant::now() + LOOK);
        answering.join().unwrap();
        assert_eq!(found.len(), 1);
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
        let found = listen(&asker, NONCE, &[], Instant::now() + Duration::from_secs(2));
        replying.join().unwrap();
        assert_eq!(found.len(), 1, "the same server once");
        assert_eq!(found[0].address, "127.0.0.1:46061");
        assert_eq!(found[0].key.as_deref(), Some("ab".repeat(32).as_str()));
        assert_eq!(found[0].name, "Home");
    }
}
