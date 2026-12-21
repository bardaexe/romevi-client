// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a server says about itself to anyone (`PUBLIC 1`), read before a join and when the
//! launcher looks at a server on this PC.

use std::net::{SocketAddr, ToSocketAddrs};
use std::time::Duration;

use base64::engine::general_purpose::STANDARD_NO_PAD;
use base64::Engine as _;
use serde::Deserialize;

use super::quic::{Key, Link, Trust};
use super::sign_in::TIMEOUT;

/// What a server says about itself to anyone (`PUBLIC 1`). Read whole: joining uses the sign-in
/// facts and the protocol, and the rest stays for the log and the tests.
#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
pub(crate) struct ServerInfo {
    pub name: String,
    /// The session protocol it speaks, in digits (romevi-session's `VERSION`); empty from a
    /// server that does not say.
    #[serde(default)]
    pub protocol: String,
    pub mode: String,
    pub players: usize,
    pub capacity: usize,
    /// Players sign in with their ROME VI account.
    pub sign_in: bool,
    /// Players need the launcher open (a lease).
    pub launcher: bool,
    /// The server's sign-in key (64 hex).
    pub public_key: Option<String>,
    /// Its portal id, once it holds its license lease (newer servers); only read for a server on
    /// this PC (romevi/local.rs).
    #[serde(default)]
    pub id: Option<String>,
}

/// The address of `host:port`.
pub(crate) fn resolve(address: &str) -> Result<SocketAddr, String> {
    address
        .to_socket_addrs()
        .ok()
        .and_then(|mut all| all.next())
        .ok_or_else(|| msg!("The server address {address} could not be found."))
}

/// The server's public facts and sign-in key (`PUBLIC 1` on a stream of `link`).
pub(crate) fn server_info(link: &Link) -> Result<ServerInfo, String> {
    public(&link.open(TIMEOUT)?.exchange("PUBLIC 1")?)
}

/// `SERVER 1 <base64 JSON>`.
fn public(answer: &str) -> Result<ServerInfo, String> {
    let encoded = answer
        .strip_prefix("SERVER 1 ")
        .ok_or_else(|| msg_str!("The server did not answer.").to_string())?;
    let bytes = STANDARD_NO_PAD
        .decode(encoded.trim_end_matches('='))
        .map_err(|_| msg_str!("The server did not answer.").to_string())?;
    serde_json::from_slice(&bytes).map_err(|_| msg_str!("The server did not answer.").into())
}

/// A quick look at a server on this PC ([`super::local`]): its public facts and the key it
/// showed, trusting any key on loopback, giving up after `timeout` at each step.
pub(crate) fn look_local(
    address: SocketAddr,
    timeout: Duration,
) -> Result<(ServerInfo, Key), String> {
    let link = Link::connect(address, Trust::Loopback, timeout)
        .map_err(|failure| failure.message(address))?;
    let info = public(&link.open(timeout)?.exchange("PUBLIC 1")?)?;
    Ok((info, link.key()))
}
