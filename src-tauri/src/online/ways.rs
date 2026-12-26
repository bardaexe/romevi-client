// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The way to a server known by its portal id: the server on this PC or on this network when it is
//! one of those, else the address the portal lists. So a friend's Play, a link and a Join in the
//! list work for a server the portal cannot reach from the internet too.
//!
//! What a server on the network says of itself is only a claim. It is not taken when the portal
//! lists another key for that id, and the join checks the key with the portal in any case
//! ([`super::sign_in`]).

use super::local::{with_page, LocalServer};
use super::servers::Joinable;

/// The way to a server.
#[derive(Debug, PartialEq)]
pub(crate) enum Way {
    /// It runs on this PC or on this network.
    Near(LocalServer),
    /// The address the portal lists, `host:port`, and its page there.
    Listed(String, Joinable),
}

/// The way to the server with portal id `id`, looked for everywhere at once. Blocks on the
/// network.
pub(crate) fn to(id: &str) -> Result<Way, String> {
    let id = super::servers::server_id(id).ok_or(msg_str!("That is not a ROME VI server link."))?;
    let (here, near, page) = std::thread::scope(|scope| {
        let here = scope.spawn(|| super::local::answers(super::local::PORTS));
        let near =
            scope.spawn(|| super::lan::answers(|server| server.claimed.as_ref() == Some(&id)));
        let page = super::servers::by_id(&id);
        let here = here.join().ok().flatten();
        (here, near.join().unwrap_or_default(), page)
    });
    choose(&id, here.into_iter().chain(near), page)
}

/// The first of `near` that is the server `id`, else its page's address, else why there is none.
fn choose(
    id: &str,
    near: impl IntoIterator<Item = LocalServer>,
    page: Result<Joinable, String>,
) -> Result<Way, String> {
    let known = page.as_ref().ok();
    let found = near
        .into_iter()
        .map(|server| with_page(server, known.cloned()))
        .find(|server| server.id == id);
    if let Some(server) = found {
        return Ok(Way::Near(server));
    }
    let page = page?;
    match (page.address.as_deref(), page.port) {
        (Some(address), Some(port)) => Ok(Way::Listed(super::typed::address(address, port), page)),
        _ => Err(msg!(
            "{name} can't be reached. It is not on this PC or this network, and the ROME VI portal can't reach it from the internet: it may be off, or its owner has not opened its UDP port. If you share a VPN with its owner, try Direct connect with its address there.",
            name = page.name
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ID: &str = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";

    fn page(online: bool, key: Option<&str>) -> Joinable {
        serde_json::from_value(json!({
            "id": ID, "name": "Vice Roleplay", "owner": "dor", "online": online,
            "address": online.then_some("203.0.113.7"), "port": online.then_some(46060),
            "icon_url": null, "key": key
        }))
        .unwrap()
    }

    fn near(address: &str, claims: Option<&str>, key: &str) -> LocalServer {
        LocalServer {
            id: "local-0f3c".into(),
            address: address.into(),
            port: 46060,
            name: "My server".into(),
            mode: String::new(),
            players: 0,
            capacity: 8,
            page: None,
            world: "0f3c".into(),
            claimed: claims.map(str::to_owned),
            key: Some(key.into()),
        }
    }

    fn address(way: Way) -> String {
        match way {
            Way::Near(server) => server.address,
            Way::Listed(address, _) => address,
        }
    }

    #[test]
    fn a_server_nearby_comes_before_the_portals_address() {
        let key = "ab".repeat(32);
        let friends = || near("26.1.2.3:46060", Some(ID), &key);
        let nameless = near("26.1.2.4:46060", None, &key);
        // The portal cannot reach it: it is joined on this network all the same.
        let way = choose(ID, [nameless.clone(), friends()], Ok(page(false, None))).unwrap();
        assert_eq!(address(way), "26.1.2.3:46060");
        let way = choose(ID, [friends()], Ok(page(true, Some(&key)))).unwrap();
        assert_eq!(address(way), "26.1.2.3:46060");
        // Nor does it need the list (unlisted, or the portal slow).
        let way = choose(ID, [friends()], Err("gone".into())).unwrap();
        assert_eq!(address(way), "26.1.2.3:46060");
        // Nothing near: the portal's.
        let way = choose(ID, [nameless], Ok(page(true, Some(&key)))).unwrap();
        assert_eq!(address(way), "203.0.113.7:46060");
    }

    #[test]
    fn a_server_nearby_with_another_key_than_the_portals_is_passed_over() {
        let false_one = near("192.168.1.66:46060", Some(ID), &"cd".repeat(32));
        let way = choose(ID, [false_one], Ok(page(true, Some(&"ab".repeat(32))))).unwrap();
        assert_eq!(address(way), "203.0.113.7:46060");
    }

    #[test]
    fn without_a_way_it_says_why() {
        let error = choose(ID, [], Ok(page(false, None))).unwrap_err();
        assert!(
            error.starts_with("Vice Roleplay can't be reached"),
            "{error}"
        );
        assert_eq!(choose(ID, [], Err("gone".into())).unwrap_err(), "gone");
    }
}
