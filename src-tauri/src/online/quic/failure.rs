// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Why a connection to a server failed, and what the player reads about it.

use std::net::SocketAddr;

use quinn::{ConnectionError, TransportErrorCode};

/// TLS alert `no_application_protocol` as a QUIC error: the server speaks another layout.
const NO_APPLICATION_PROTOCOL: u8 = 120;
/// The server's close code: this player is banned.
pub(super) const CLOSED_BANNED: u64 = 2;
/// The server's close code: it is restarting or shutting down.
pub(super) const CLOSED_RESTARTING: u64 = 6;
/// The server's close code: it is full.
pub(super) const CLOSED_BUSY: u64 = 7;

/// Why a connection could not be made, or ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// No answer on UDP within the time given.
    TimedOut,
    /// The server's key is not the one pinned, or it could not prove it holds it.
    Identity,
    /// The server speaks another ALPN: a newer layout than this launcher knows.
    Version,
    /// The server refused the connection (too many connections, or too many from this address).
    Refused,
    /// [`super::Trust::Loopback`] for an address that is not loopback.
    NotLoopback,
    /// The server closed the connection with this code (session protocol 17's close codes).
    Closed(u64),
    /// A sentence for the player as it is (the server did not answer, or not in time).
    Said(String),
    /// Anything else, in English.
    Other(String),
}

impl Failure {
    pub(super) fn of(error: &ConnectionError) -> Self {
        match error {
            ConnectionError::TimedOut => Self::TimedOut,
            ConnectionError::ConnectionClosed(close)
                if close.error_code == TransportErrorCode::crypto(NO_APPLICATION_PROTOCOL) =>
            {
                Self::Version
            }
            ConnectionError::ConnectionClosed(close)
                if close.error_code == TransportErrorCode::CONNECTION_REFUSED =>
            {
                Self::Refused
            }
            ConnectionError::VersionMismatch => Self::Version,
            ConnectionError::ApplicationClosed(close) => Self::Closed(close.error_code.into()),
            other => Self::Other(other.to_string()),
        }
    }

    /// The sentence for the player.
    pub(crate) fn message(&self, address: SocketAddr) -> String {
        match self {
            Self::TimedOut => msg!(
                "Could not reach the server at {address} (timed out). It may be off, or its UDP port is not open to the internet. Some networks block UDP."
            ),
            Self::Identity => identity_mismatch(),
            Self::Version => {
                msg_str!("Update the ROME VI launcher to join this server.").to_owned()
            }
            Self::Refused | Self::Closed(CLOSED_BUSY) => {
                msg_str!("The server is busy. Try again in a moment.").to_owned()
            }
            Self::Closed(CLOSED_BANNED) => msg_str!("You are banned from this server.").to_owned(),
            Self::Closed(CLOSED_RESTARTING) => {
                msg_str!("The server is restarting or shutting down. Try again in a moment.")
                    .to_owned()
            }
            Self::Closed(_) => msg_str!("The server closed the connection.").to_owned(),
            Self::Said(text) => text.clone(),
            Self::NotLoopback | Self::Other(_) => {
                let error = match self {
                    Self::Other(error) => error.as_str(),
                    _ => "not a server on this PC",
                };
                msg!("Could not reach the server: {error}")
            }
        }
    }
}

/// What a player sees when a server's key is not the one the portal lists.
pub(crate) fn identity_mismatch() -> String {
    msg_str!("This server's identity does not match what the ROME VI portal lists. You were not connected. Try again in a minute; if it stays, tell the server's owner.").to_owned()
}

/// What a player sees when a server the portal does not vouch for is not the one they chose.
pub(crate) fn identity_changed() -> String {
    msg_str!("This server is not the one you chose to join: it has another key now. You were not connected. Press Join again to look at it.").to_owned()
}
