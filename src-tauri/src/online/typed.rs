// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a player types or pastes into Direct connect, read: a server's page on the portal, a
//! `romevi://connect/<id>` link or its bare id, or an address: `localhost`, an IPv4 or IPv6
//! address or a host name, with a port or without one. Spaces, a pasted `https://` and what
//! follows the address are forgiven. Nothing is looked up here.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::local::DEFAULT_PORT;

/// The longest text read.
const TEXT_MAX_LEN: usize = 512;
/// The longest host name.
const HOST_MAX_LEN: usize = 253;
/// What the path of a server's page on the portal starts with.
const PAGE_PATH: &str = "browse/";

/// Where the player wants to go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Typed {
    /// The server with this portal id.
    Listed(String),
    /// The server at this address.
    At { host: String, port: u16 },
}

/// `host:port`, an IPv6 host in brackets.
pub(crate) fn address(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

fn not_an_address() -> String {
    msg_str!("That is not a server address. Type an address such as 192.168.1.20 or play.example.com:46060, or paste a server's link.").to_owned()
}

/// Reads `text`; `portal` is the portal's web address.
pub(crate) fn read(text: &str, portal: &str) -> Result<Typed, String> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if text.is_empty() || text.len() > TEXT_MAX_LEN {
        return Err(not_an_address());
    }
    if let Some(id) = super::servers::server_id(&text) {
        return Ok(Typed::Listed(id));
    }
    let rest = match text.split_once("://") {
        Some((scheme, _)) if scheme.eq_ignore_ascii_case("romevi") => {
            return super::links::server_of(&text)
                .map(Typed::Listed)
                .ok_or_else(|| msg_str!("That is not a ROME VI server link.").to_owned());
        }
        Some((scheme, rest))
            if scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http") =>
        {
            rest
        }
        Some(_) => return Err(not_an_address()),
        None => text.as_str(),
    };
    let (authority, path) = match rest.find(['/', '?', '#']) {
        Some(end) => (&rest[..end], &rest[end..]),
        None => (rest, ""),
    };
    let portals_host = portal.split_once("://").map_or(portal, |(_, host)| host);
    if authority.eq_ignore_ascii_case(portals_host) {
        return page(path).map(Typed::Listed).ok_or_else(|| {
            msg_str!("That address is the ROME VI portal's own. Open the server's page there and paste that page's address.").to_owned()
        });
    }
    let (host, port) = host_and_port(authority).ok_or_else(not_an_address)?;
    Ok(Typed::At { host, port })
}

/// The server whose page on the portal has this path.
fn page(path: &str) -> Option<String> {
    let id = path.strip_prefix('/')?.strip_prefix(PAGE_PATH)?;
    let end = id.find(['/', '?', '#']).unwrap_or(id.len());
    super::servers::server_id(&id[..end])
}

fn host_and_port(authority: &str) -> Option<(String, u16)> {
    // An IPv6 address without brackets has no port.
    if authority.parse::<Ipv6Addr>().is_ok() {
        return Some((host_of(authority)?, DEFAULT_PORT));
    }
    let (host, port) = match authority.strip_prefix('[') {
        Some(rest) => {
            let (host, after) = rest.split_once(']')?;
            host.parse::<Ipv6Addr>().ok()?;
            match after {
                "" => (host, None),
                _ => (host, Some(after.strip_prefix(':')?)),
            }
        }
        None => match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        },
    };
    let port = match port {
        Some(port) => port.parse().ok().filter(|port| *port != 0)?,
        None => DEFAULT_PORT,
    };
    Some((host_of(host)?, port))
}

/// The host as it is kept and shown: lower case, this PC always `127.0.0.1` (its name may mean
/// IPv6, where a server need not listen). None for an address of no single PC.
fn host_of(host: &str) -> Option<String> {
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    if host == "localhost" {
        return Some(Ipv4Addr::LOCALHOST.to_string());
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        let ip = ip.to_canonical();
        let one_pc = match ip {
            IpAddr::V4(ip) => !ip.is_unspecified() && !ip.is_multicast() && !ip.is_broadcast(),
            IpAddr::V6(ip) => !ip.is_unspecified() && !ip.is_multicast(),
        };
        return one_pc.then(|| ip.to_string());
    }
    let label_ok = |label: &str| {
        !label.is_empty()
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    };
    // Digits and dots alone are a mistyped IPv4 address, never a name.
    let named = host.bytes().any(|b| b.is_ascii_alphabetic());
    (named && host.len() <= HOST_MAX_LEN && host.split('.').all(label_ok)).then_some(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PORTAL: &str = "https://portal.example";
    const ID: &str = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";

    fn at(text: &str) -> Option<String> {
        match read(text, PORTAL) {
            Ok(Typed::At { host, port }) => Some(address(&host, port)),
            _ => None,
        }
    }

    #[test]
    fn addresses_are_read_as_people_write_them() {
        for (text, meant) in [
            ("localhost", "127.0.0.1:46060"),
            ("LocalHost:46061", "127.0.0.1:46061"),
            ("26.10.20.30", "26.10.20.30:46060"),
            (" 192.168.1.20 : 30120 ", "192.168.1.20:30120"),
            ("https://192.168.1.20:46060/", "192.168.1.20:46060"),
            ("http://Play.Example.com/join?x=1", "play.example.com:46060"),
            ("play.example.com.:46062", "play.example.com:46062"),
            ("my-pc", "my-pc:46060"),
            ("[fd00::1]:46061", "[fd00::1]:46061"),
            ("[fd00::1]", "[fd00::1]:46060"),
            ("fd00::1", "[fd00::1]:46060"),
            ("::1", "[::1]:46060"),
            ("::ffff:192.168.1.9", "192.168.1.9:46060"),
        ] {
            assert_eq!(at(text).as_deref(), Some(meant), "{text}");
        }
    }

    #[test]
    fn what_is_no_address_is_said_so() {
        for text in [
            "",
            "   ",
            "256.1.1.1",
            "1.2.3",
            "46060",
            "0.0.0.0:46060",
            "255.255.255.255",
            "224.0.0.1",
            "host:0",
            "host:99999",
            "host:port",
            "host:1:2",
            "[fd00::1",
            "[host]:46060",
            "a..b",
            "user@host",
            "ftp://host",
            "file:///c:/x",
            "h\u{e4}user.example",
        ] {
            let error = read(text, PORTAL).expect_err(text);
            assert!(
                error.starts_with("That is not a server address"),
                "{text}: {error}"
            );
        }
        assert!(read(&"a".repeat(TEXT_MAX_LEN + 1), PORTAL).is_err());
    }

    #[test]
    fn a_servers_link_page_or_id_names_the_listed_server() {
        for text in [
            format!("romevi://connect/{ID}"),
            format!("ROMEVI://connect/{ID}/"),
            format!("https://portal.example/browse/{ID}"),
            format!("portal.example/browse/{ID}/?tab=about#x"),
            format!(" {} ", ID.to_uppercase()),
        ] {
            assert_eq!(read(&text, PORTAL), Ok(Typed::Listed(ID.into())), "{text}");
        }
        let error = read("romevi://connect/nobody", PORTAL).unwrap_err();
        assert!(error.contains("server link"), "{error}");
        for text in [
            "https://portal.example",
            "https://portal.example/browse/",
            "portal.example/u/dor",
        ] {
            let error = read(text, PORTAL).unwrap_err();
            assert!(error.contains("portal's own"), "{text}: {error}");
        }
        // Another site's page of the same shape is that site's address, not the portal's word.
        assert_eq!(
            at(&format!("https://other.example/browse/{ID}")).as_deref(),
            Some("other.example:46060")
        );
    }
}
