// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Direct connect: a server joined by the address the player typed ([`super::typed`]).
//!
//! **Whom it trusts.** The connection proves that the server holds the key it shows, and nothing
//! about whose server it is. So [`look`] only looks: it reads the server's public facts, sends
//! nothing of the player's, and says what the player must be asked first ([`Question`]):
//!
//! - this PC: nothing, as "On this PC";
//! - a server that names a portal id: nothing. The join pins the key shown here and asks the
//!   portal, which must name that very key before the sign-in is sent
//!   ([`super::sign_in::join_with`]);
//! - any other: the player is told that nobody can say whose server it is, with a short
//!   fingerprint of its key. After a yes the whole key is kept with the address, and no other key
//!   is accepted there without asking again ([`Question::Changed`]).
//!
//! [`chosen`] then gives the server to join, only for the key the player was shown.
//!
//! The last addresses joined, with their servers' names and keys, are in `direct-connect.json`
//! beside the settings: on this PC only, told to nobody.

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::local::LocalServer;
use super::quic::{Failure, Link, Trust};
use super::sign_in::CONNECT_TIMEOUT;
use super::typed::{self, Typed};

/// The file beside the settings that keeps the addresses joined.
const FILE: &str = "direct-connect.json";
/// The most addresses kept, the one joined last first.
const KEPT: usize = 8;
/// The most addresses of a host name tried.
const TRIED: usize = 2;
/// How long what a look found may be joined: the player reads the question meanwhile.
const LOOK_HOLDS: Duration = Duration::from_secs(10 * 60);
/// A key's fingerprint is this many of its first digits, in groups.
const FINGERPRINT_DIGITS: usize = 16;
const FINGERPRINT_GROUP: usize = 4;

/// An address the player joined.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Known {
    /// `host:port`, as [`typed::address`] writes it.
    address: String,
    name: String,
    /// The server's key (64 hex).
    key: String,
    /// The portal id it named; none for a server the player vouched for alone.
    #[serde(default)]
    portal_id: Option<String>,
    /// When it was joined last (Unix seconds).
    joined: u64,
}

/// An address joined before, as the window lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Recent {
    pub address: String,
    pub name: String,
}

/// What the player must be asked before the server is joined.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Question {
    /// It names no portal id, so nobody can say whose server it is.
    Unknown { fingerprint: String },
    /// Another key than the one kept for this address, or the portal's word is gone from it.
    Changed { fingerprint: String, before: String },
}

impl Question {
    fn fingerprint(&self) -> &str {
        match self {
            Self::Unknown { fingerprint } | Self::Changed { fingerprint, .. } => fingerprint,
        }
    }
}

/// What the player's text led to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Found {
    /// A server on the portal, by its id: it is joined as from the list.
    Listed { id: String },
    /// A server that answered at `address`.
    Server {
        address: String,
        name: String,
        mode: String,
        players: u32,
        capacity: u32,
        question: Option<Question>,
    },
}

/// What the last look found, until it is joined.
struct Held {
    address: String,
    server: LocalServer,
    question: Option<Question>,
    /// The key the server proved (64 hex).
    key: String,
    at: Instant,
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

/// The first digits of `key`, as a person compares them.
fn fingerprint(key: &str) -> String {
    let digits: Vec<char> = key.chars().take(FINGERPRINT_DIGITS).collect();
    let groups: Vec<String> = digits
        .chunks(FINGERPRINT_GROUP)
        .map(|group| group.iter().collect())
        .collect();
    groups.join(" ")
}

/// What the player is asked about the server at `ip`, which names the portal id `claimed` and
/// proved `key`; `known` is what was kept for the address.
fn question(
    ip: IpAddr,
    claimed: Option<&str>,
    key: &str,
    known: Option<&Known>,
) -> Option<Question> {
    if ip.is_loopback() || claimed.is_some() {
        return None;
    }
    match known {
        Some(known) if known.key == key && known.portal_id.is_none() => None,
        Some(known) => Some(Question::Changed {
            fingerprint: fingerprint(key),
            before: fingerprint(&known.key),
        }),
        None => Some(Question::Unknown {
            fingerprint: fingerprint(key),
        }),
    }
}

/// Looks at the server the player's text names. Nothing of the player's is sent. Blocks on the
/// network.
pub(crate) fn look(text: &str) -> Result<Found, String> {
    let (host, port) = match typed::read(text, &crate::core::brand::portal_url())? {
        Typed::Listed(id) => return Ok(Found::Listed { id }),
        Typed::At { host, port } => (host, port),
    };
    if super::account::token().is_none() {
        return Err(msg_str!("Sign in to your ROME VI account to play online.").into());
    }
    look_at(&host, port, CONNECT_TIMEOUT, &kept(&file()))
}

fn look_at(host: &str, port: u16, timeout: Duration, known: &[Known]) -> Result<Found, String> {
    let address = typed::address(host, port);
    let link = connect(host, port, &address, timeout)?;
    let ip = link.address().ip();
    let info = super::server_info::server_info(&link)
        .map_err(|_| msg!("What answers at {address} is not a ROME VI server."))?;
    let key = link.key().to_string();
    link.close();
    let mut server = super::local::joinable(port, info)
        .ok_or_else(|| msg_str!("This server does not take ROME VI accounts.").to_owned())?;
    server.address = SocketAddr::new(ip.to_canonical(), port).to_string();
    // On this PC any key is trusted, as "On this PC" does.
    server.key = (!ip.is_loopback()).then(|| key.clone());
    let known = known.iter().find(|known| known.address == address);
    let question = question(ip, server.claimed.as_deref(), &key, known);
    let found = Found::Server {
        address: address.clone(),
        name: server.name.clone(),
        mode: server.mode.clone(),
        players: server.players,
        capacity: server.capacity,
        question: question.clone(),
    };
    *HELD.lock().unwrap_or_else(|e| e.into_inner()) = Some(Held {
        address,
        server,
        question,
        key,
        at: Instant::now(),
    });
    Ok(found)
}

/// A connection to the first of the host's addresses that answers, whatever key it shows.
fn connect(host: &str, port: u16, address: &str, timeout: Duration) -> Result<Link, String> {
    let mut all: Vec<SocketAddr> = (host, port)
        .to_socket_addrs()
        .map(Iterator::collect)
        .unwrap_or_default();
    // Most servers listen on IPv4.
    all.sort_by_key(SocketAddr::is_ipv6);
    let mut failed = None;
    for at in all.into_iter().take(TRIED) {
        let trust = if at.ip().is_loopback() {
            Trust::Loopback
        } else {
            Trust::Shown
        };
        match Link::connect(at, trust, timeout) {
            Ok(link) => return Ok(link),
            Err(failure) => failed = failed.or(Some((at, failure))),
        }
    }
    Err(match failed {
        Some((at, failure)) => why_not(at, &failure, address, timeout),
        None => msg!("The server address {address} could not be found."),
    })
}

/// Why no server could be reached at `at`, which the player typed as `address`.
fn why_not(at: SocketAddr, failure: &Failure, address: &str, timeout: Duration) -> String {
    let seconds = timeout.as_secs();
    match failure {
        Failure::TimedOut if at.ip().is_loopback() => {
            msg!("No ROME VI server answers at {address} on this PC. Start it, then try again.")
        }
        Failure::TimedOut if super::lan::on_network(at.ip()) => msg!(
            "No answer from {address} within {seconds} seconds. If the server runs, the firewall on its PC may block it: Windows has to allow romevi-server there on private and on public networks."
        ),
        Failure::TimedOut => msg!(
            "No answer from {address} within {seconds} seconds. The server may be off, or its UDP port is not open to the internet."
        ),
        Failure::Version => {
            msg!("What answers at {address} is not a ROME VI server, or it needs a newer launcher.")
        }
        other => other.message(at),
    }
}

/// The server [`look`] found at `address`, to join. `agreed` is the fingerprint the player said
/// yes to; a server the player must be asked about is given for that one only.
pub(crate) fn chosen(address: &str, agreed: Option<&str>) -> Result<LocalServer, String> {
    let held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    let held = held
        .as_ref()
        .filter(|held| held.address == address && held.at.elapsed() < LOOK_HOLDS)
        .ok_or(msg_str!(
            "The launcher has to look at this server again. Press Join again."
        ))?;
    match &held.question {
        Some(question) if agreed != Some(question.fingerprint()) => {
            Err(msg_str!("Say first that you trust this server.").into())
        }
        _ => Ok(super::local::with_page(held.server.clone(), None)),
    }
}

/// The server at `address` is being joined: it is the first of those kept.
pub(crate) fn joined(address: &str) {
    let held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    let Some(held) = held.as_ref().filter(|held| held.address == address) else {
        return;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let known = Known {
        address: held.address.clone(),
        name: held.server.name.clone(),
        key: held.key.clone(),
        portal_id: held.server.claimed.clone(),
        joined: now,
    };
    let path = file();
    write(&path, &with(kept(&path), known));
}

/// `all` with `known` first and its address once.
fn with(mut all: Vec<Known>, known: Known) -> Vec<Known> {
    all.retain(|other| other.address != known.address);
    all.insert(0, known);
    all.truncate(KEPT);
    all
}

/// The addresses joined last, the newest first.
pub(crate) fn recent() -> Vec<Recent> {
    let recent = |known: Known| Recent {
        address: known.address,
        name: known.name,
    };
    kept(&file()).into_iter().map(recent).collect()
}

/// The IP addresses among those joined last.
pub(super) fn known_hosts() -> Vec<IpAddr> {
    let ip = |known: Known| known.address.parse().ok().map(|at: SocketAddr| at.ip());
    kept(&file()).into_iter().filter_map(ip).collect()
}

/// Forgets `address` and the key kept for it.
pub(crate) fn forget(address: &str) {
    let path = file();
    let mut all = kept(&path);
    all.retain(|known| known.address != address);
    write(&path, &all);
}

fn file() -> PathBuf {
    crate::core::dirs::settings_folder().join(FILE)
}

/// What `path` keeps; read each time, since the launcher and the one beside a game share it.
fn kept(path: &Path) -> Vec<Known> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Writes the addresses (a new file, then a rename).
fn write(path: &Path, all: &[Known]) {
    let Ok(json) = serde_json::to_string_pretty(all) else {
        return;
    };
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let temporary = path.with_extension("json.tmp");
    if std::fs::write(&temporary, json).is_ok() {
        let _ = crate::platform::rename_when_free(&temporary, path);
    }
}

#[cfg(test)]
#[path = "direct_tests.rs"]
mod tests;
