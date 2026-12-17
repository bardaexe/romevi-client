// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Where a socket is seen from outside its router: a STUN Binding request (RFC 8489) to a public
//! STUN server, from the very socket the join then connects from ([`super::invites`]). Only the
//! answer's XOR-MAPPED-ADDRESS (or the older MAPPED-ADDRESS) is read; nothing is sent but the
//! bare request.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

/// A Binding request's message type.
const BINDING_REQUEST: u16 = 0x0001;
/// A Binding success answer's message type.
const BINDING_SUCCESS: u16 = 0x0101;
/// The magic cookie every STUN message carries.
const COOKIE: u32 = 0x2112_A442;
/// The bytes of a message's header.
const HEADER: usize = 20;
/// The bytes of a transaction id.
const TRANSACTION: usize = 12;
/// The MAPPED-ADDRESS attribute.
const MAPPED_ADDRESS: u16 = 0x0001;
/// The XOR-MAPPED-ADDRESS attribute.
const XOR_MAPPED_ADDRESS: u16 = 0x0020;
/// An address attribute's family byte for IPv4 and IPv6.
const FAMILY_V4: u8 = 0x01;
const FAMILY_V6: u8 = 0x02;
/// Attributes are padded to this many bytes.
const ALIGN: usize = 4;
/// The largest answer read.
const LARGEST: usize = 548;
/// How long one question waits before it is sent again (to the next server).
const AGAIN: Duration = Duration::from_millis(500);
/// How long all the questions may take.
pub(crate) const WITHIN: Duration = Duration::from_secs(3);

/// A Binding request with `transaction`.
fn request(transaction: &[u8; TRANSACTION]) -> [u8; HEADER] {
    let mut message = [0u8; HEADER];
    message[..2].copy_from_slice(&BINDING_REQUEST.to_be_bytes());
    message[4..8].copy_from_slice(&COOKIE.to_be_bytes());
    message[8..].copy_from_slice(transaction);
    message
}

/// The address a Binding success answer to `transaction` names, if `answer` is one.
fn outside_address(answer: &[u8], transaction: &[u8; TRANSACTION]) -> Option<SocketAddr> {
    let header = answer.get(..HEADER)?;
    let kind = u16::from_be_bytes([header[0], header[1]]);
    let length = usize::from(u16::from_be_bytes([header[2], header[3]]));
    if kind != BINDING_SUCCESS
        || header[4..8] != COOKIE.to_be_bytes()
        || header[8..] != transaction[..]
    {
        return None;
    }
    let mut attributes = answer.get(HEADER..HEADER + length)?;
    let mut plain = None;
    while attributes.len() >= ALIGN {
        let kind = u16::from_be_bytes([attributes[0], attributes[1]]);
        let size = usize::from(u16::from_be_bytes([attributes[2], attributes[3]]));
        let value = attributes.get(ALIGN..ALIGN + size)?;
        match kind {
            XOR_MAPPED_ADDRESS => return address(value, Some(transaction)),
            MAPPED_ADDRESS => plain = address(value, None),
            _ => {}
        }
        let padded = size.div_ceil(ALIGN) * ALIGN;
        attributes = attributes.get(ALIGN + padded..).unwrap_or_default();
    }
    plain
}

/// An address attribute's value; XOR'd with the cookie (and the transaction for IPv6) when
/// `transaction` is given.
fn address(value: &[u8], transaction: Option<&[u8; TRANSACTION]>) -> Option<SocketAddr> {
    let cookie = COOKIE.to_be_bytes();
    let mut mask = [0u8; 16];
    if let Some(transaction) = transaction {
        mask[..4].copy_from_slice(&cookie);
        mask[4..].copy_from_slice(transaction);
    }
    let port = u16::from_be_bytes([value.get(2)? ^ mask[0], value.get(3)? ^ mask[1]]);
    let ip = match *value.get(1)? {
        FAMILY_V4 => {
            let bytes: [u8; 4] = value.get(4..8)?.try_into().ok()?;
            let unmasked: Vec<u8> = bytes.iter().zip(mask).map(|(b, m)| b ^ m).collect();
            IpAddr::V4(Ipv4Addr::from(<[u8; 4]>::try_from(unmasked).ok()?))
        }
        FAMILY_V6 => {
            let bytes: [u8; 16] = value.get(4..20)?.try_into().ok()?;
            let unmasked: Vec<u8> = bytes.iter().zip(mask).map(|(b, m)| b ^ m).collect();
            IpAddr::V6(Ipv6Addr::from(<[u8; 16]>::try_from(unmasked).ok()?))
        }
        _ => return None,
    };
    Some(SocketAddr::new(ip, port))
}

/// The STUN servers' addresses, of `family`'s kind (`host:port` names that do not resolve are
/// left out).
fn servers(names: &[String], v4: bool) -> Vec<SocketAddr> {
    names
        .iter()
        .filter_map(|name| name.to_socket_addrs().ok())
        .flatten()
        .filter(|address| address.is_ipv4() == v4)
        .collect()
}

/// Where `socket` is seen from outside, as the STUN servers `names` say: each asked in turn
/// until one answers, within [`WITHIN`].
pub(crate) fn outside(socket: &UdpSocket, names: &[String]) -> Result<SocketAddr, String> {
    let v4 = socket.local_addr().map_err(|e| e.to_string())?.is_ipv4();
    let servers = servers(names, v4);
    if servers.is_empty() {
        return Err("no STUN server could be found".into());
    }
    let transaction = super::join::random::<TRANSACTION>()?;
    let question = request(&transaction);
    let deadline = Instant::now() + WITHIN;
    let mut buffer = [0u8; LARGEST];
    for server in servers.iter().cycle() {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let _ = socket.send_to(&question, server);
        let until = (now + AGAIN).min(deadline);
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            if left.is_zero() || socket.set_read_timeout(Some(left)).is_err() {
                break;
            }
            match socket.recv_from(&mut buffer) {
                Ok((read, _)) => {
                    if let Some(address) = outside_address(&buffer[..read], &transaction) {
                        return Ok(address);
                    }
                }
                Err(_) => break,
            }
        }
    }
    Err("no STUN server answered".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRANSACTION_ID: [u8; TRANSACTION] = [7; TRANSACTION];

    /// A Binding success answer naming `seen`, with an unknown attribute before it.
    fn answer(seen: SocketAddr, transaction: &[u8; TRANSACTION]) -> Vec<u8> {
        let mut value = vec![0, FAMILY_V4];
        let SocketAddr::V4(seen) = seen else {
            unreachable!()
        };
        let cookie = COOKIE.to_be_bytes();
        value.extend((seen.port() ^ 0x2112).to_be_bytes());
        value.extend(seen.ip().octets().iter().zip(cookie).map(|(b, m)| b ^ m));
        let mut attributes = vec![0x80, 0x22, 0, 3, b'a', b'b', b'c', 0];
        attributes.extend(XOR_MAPPED_ADDRESS.to_be_bytes());
        attributes.extend((value.len() as u16).to_be_bytes());
        attributes.extend(value);
        let mut message = BINDING_SUCCESS.to_be_bytes().to_vec();
        message.extend((attributes.len() as u16).to_be_bytes());
        message.extend(cookie);
        message.extend(transaction);
        message.extend(attributes);
        message
    }

    #[test]
    fn the_answer_names_the_address_outside_and_nothing_else_counts() {
        let seen: SocketAddr = "192.0.2.1:32853".parse().unwrap();
        let good = answer(seen, &TRANSACTION_ID);
        assert_eq!(outside_address(&good, &TRANSACTION_ID), Some(seen));
        assert_eq!(outside_address(&good, &[8; TRANSACTION]), None);
        assert_eq!(outside_address(&good[..HEADER + 4], &TRANSACTION_ID), None);
        assert_eq!(
            outside_address(&request(&TRANSACTION_ID), &TRANSACTION_ID),
            None
        );
    }

    #[test]
    fn a_stun_server_on_this_pc_tells_the_socket_where_it_is() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let named = server.local_addr().unwrap().to_string();
        let answering = std::thread::spawn(move || {
            let mut buffer = [0u8; LARGEST];
            let (read, from) = server.recv_from(&mut buffer).unwrap();
            let transaction: [u8; TRANSACTION] = buffer[8..HEADER].try_into().unwrap();
            assert_eq!(&buffer[..8], &request(&transaction)[..8]);
            assert_eq!(read, HEADER);
            server.send_to(&answer(from, &transaction), from).unwrap();
        });
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let seen = outside(&socket, &[named]).unwrap();
        assert_eq!(seen, socket.local_addr().unwrap());
        answering.join().unwrap();
        assert!(
            outside(&socket, &["[::1]:3478".into()]).is_err(),
            "another family"
        );
    }
}
