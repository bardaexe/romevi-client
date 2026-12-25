// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The devices on this PC's networks that are asked one by one: those Windows remembers having met, the
//! servers that answered before and those joined by their address. They hear the same question as
//! everyone on the network does ([`super`]), and only on this PC's own networks.

use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Mutex, PoisonError};

use super::{on_network_of, LocalServer, Subnet, PORTS};

/// The most devices Windows remembers that are asked on one network.
const MOST_NEIGHBOURS: usize = 32;
/// How many of [`PORTS`] a device is asked on that may be no server at all: a PC's first servers.
const PORTS_OF_NEIGHBOURS: usize = 2;
/// The most servers that answered before that are asked again.
const MOST_ANSWERED: usize = 32;

/// The servers that answered since the launcher started, the last one first.
static ANSWERED: Mutex<Vec<IpAddr>> = Mutex::new(Vec::new());

/// Where the devices known are asked.
pub(super) fn targets(subnets: &[Subnet]) -> Vec<SocketAddr> {
    let answered = ANSWERED.lock().unwrap_or_else(PoisonError::into_inner);
    let mut servers = answered.clone();
    drop(answered);
    servers.extend(crate::online::direct::known_hosts());
    let neighbours = crate::platform::neighbours();
    chosen(
        &servers,
        neighbours.into_iter().map(IpAddr::V4).collect(),
        subnets,
    )
}

/// `servers` on every port and `neighbours` on the first ones, each once and only on `subnets`.
fn chosen(servers: &[IpAddr], neighbours: Vec<IpAddr>, subnets: &[Subnet]) -> Vec<SocketAddr> {
    let mut seen: HashSet<IpAddr> = subnets.iter().map(|subnet| subnet.address).collect();
    let mut targets = Vec::new();
    for ip in servers {
        // The socket that asks speaks IPv4.
        let near = ip.is_ipv4() && !ip.is_loopback() && on_network_of(*ip, subnets);
        if near && seen.insert(*ip) {
            targets.extend(PORTS.map(|port| SocketAddr::new(*ip, port)));
        }
    }
    for subnet in subnets {
        let near: Vec<IpAddr> = neighbours
            .iter()
            .copied()
            .filter(|ip| subnet.contains(*ip) && seen.insert(*ip))
            .take(MOST_NEIGHBOURS)
            .collect();
        for ip in near {
            let ports = PORTS.take(PORTS_OF_NEIGHBOURS);
            targets.extend(ports.map(|port| SocketAddr::new(ip, port)));
        }
    }
    targets
}

/// `servers` answered: they are asked themselves from now on.
pub(super) fn answered(servers: &[LocalServer]) {
    let mut answered = ANSWERED.lock().unwrap_or_else(PoisonError::into_inner);
    for server in servers {
        let Ok(at) = server.address.parse::<SocketAddr>() else {
            continue;
        };
        answered.retain(|ip| *ip != at.ip());
        answered.insert(0, at.ip());
    }
    answered.truncate(MOST_ANSWERED);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn vpn() -> Subnet {
        Subnet {
            address: ip("26.10.20.30"),
            prefix: 8,
        }
    }

    #[test]
    fn only_devices_on_this_pcs_networks_are_asked_and_each_once() {
        let servers = [
            ip("26.1.1.1"),
            ip("8.8.8.8"),
            ip("127.0.0.1"),
            ip("26.1.1.1"),
        ];
        let neighbours = vec![
            ip("26.1.1.1"),
            ip("26.2.2.2"),
            ip("26.10.20.30"),
            ip("26.255.255.255"),
            ip("224.0.0.22"),
            ip("5.5.5.5"),
        ];
        let targets = chosen(&servers, neighbours, &[vpn()]);
        let of = |host: &str| targets.iter().filter(|at| at.ip() == ip(host)).count();
        assert_eq!(of("26.1.1.1"), PORTS.count(), "a server, on every port");
        assert_eq!(of("26.2.2.2"), PORTS_OF_NEIGHBOURS);
        assert_eq!(targets.len(), PORTS.count() + PORTS_OF_NEIGHBOURS);
    }

    #[test]
    fn a_crowded_network_does_not_make_a_flood() {
        let crowd = (1..=200).map(|n| ip(&format!("26.3.3.{n}"))).collect();
        let targets = chosen(&[], crowd, &[vpn()]);
        assert_eq!(targets.len(), MOST_NEIGHBOURS * PORTS_OF_NEIGHBOURS);
    }
}
