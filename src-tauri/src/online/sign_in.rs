// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Joining a ROME VI server: what the launcher does before the game (or the launcher's own
//! preflight, [`super::preflight`]) may play there ([`join`]):
//!
//! 1. connects to the server over QUIC ([`super::quic`]) with the server's key pinned: the key
//!    the portal lists for it (its page, read when Join was pressed). A server on this PC is
//!    looked at with loopback trust instead, and the key it shows is recorded. If the key does
//!    not match, the portal's page is read once more (the server may have been reinstalled a
//!    moment ago) and the connection tried once again with that key;
//! 2. reads the server's public facts and sign-in key (`PUBLIC 1`);
//! 3. asks the portal for a join ticket naming that key ([`super::account::join_ticket`]), and
//!    the server's portal id when it is a listed one (where the player plays, for profile
//!    sharing). The answer names the key the portal vouches for now; another key than the
//!    connection's means starting again from 1 with it, once. For a server elsewhere, no key
//!    means it cannot be joined (not running, or too old to speak QUIC);
//! 4. signs in (`AUTH`): the ticket goes encrypted to the server's key, and a ticket of the
//!    server's own comes back, which the game shows when it joins;
//! 5. opens the server's launcher lease (`LAUNCHER`) and keeps it alive while the game plays.
//!    Its answer says how many things the server wants to be allowed; before the game is there the
//!    launcher reads them on it ([`Purpose::Look`], [`super::wishes`]).
//!
//! Steps 2, 4 and 5 are streams on the one connection, and the lease's stream stays open with
//! it. The game hears the key with its join answer and connects with it pinned.
//!
//! Both server requests use a fresh X25519 key per sign-in or lease: X25519 with the server's
//! key through HKDF-SHA256 (salt: our public key, then the server's; info `romevi-auth-1` or
//! `romevi-launcher-presence-1`) gives one ChaCha20-Poly1305 key for both directions. This is
//! the server's own construction (`romevi-server` `auth.rs` and `launcher.rs`).

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::goodbye::{closing, Why};
use super::quic::{identity_mismatch, Failure, Key, Line, Link, Trust, FRAME_LIMIT};
use super::sealed::Sealed;
use super::server_info::server_info;
use super::server_mods::listing::{self, Set};
use super::wishes::{self, Wish};

/// How long each answer may take.
pub(super) const TIMEOUT: Duration = Duration::from_secs(10);
/// How long a server elsewhere may take to answer the connection (its idle limit too).
pub(super) const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
pub(super) const AUTH_INFO: &[u8] = b"romevi-auth-1";
pub(super) const LEASE_INFO: &[u8] = b"romevi-launcher-presence-1";
/// How often a lease is renewed; the server lets one lapse after 8 seconds.
pub(super) const LEASE_PING: Duration = Duration::from_secs(2);
/// Hex digits per byte.
pub(super) const HEX_DIGITS_PER_BYTE: usize = 2;
/// How often the lease thread wakes to look for a stop.
pub(super) const LEASE_TICK: Duration = Duration::from_millis(100);

pub(crate) fn random<const N: usize>() -> Result<[u8; N], String> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; N];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| msg_str!("Could not join the server.").to_string())?;
    Ok(bytes)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(super) fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % HEX_DIGITS_PER_BYTE != 0 || text.len() > HEX_DIGITS_PER_BYTE * FRAME_LIMIT {
        return None;
    }
    (0..text.len())
        .step_by(HEX_DIGITS_PER_BYTE)
        .map(|i| u8::from_str_radix(text.get(i..i + HEX_DIGITS_PER_BYTE)?, 16).ok())
        .collect()
}

/// A sign-in at one server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SignedIn {
    /// The server's own ticket, which the game shows when it joins.
    pub ticket: String,
    /// The player's name on that server.
    pub name: String,
}

/// The sentence for a server's `ERROR` word.
fn refusal(word: &str) -> String {
    match word {
        "banned" => msg_str!("You are banned from this server.").into(),
        "expired" => msg_str!("The sign-in took too long. Try again.").into(),
        "replayed" => msg_str!("That sign-in was already used. Try again.").into(),
        "audience" | "issuer" | "signature" | "portal-key" => {
            msg_str!("This server could not check your ROME VI sign-in. Try again later.").into()
        }
        "portal-names" => msg_str!(
            "This server could not reach the ROME VI portal to learn who you are. Try again in a moment."
        )
        .into(),
        "accounts-off" => msg_str!("This server does not take ROME VI accounts.").into(),
        "busy" | "server" => msg_str!("The server is busy. Try again in a moment.").into(),
        other => msg!("The server refused the sign-in ({other})."),
    }
}

/// Signs in at the server with a portal join ticket (`AUTH`, a stream of `link`).
pub(crate) fn sign_in(
    link: &Link,
    server_key: &str,
    join_ticket: &str,
) -> Result<SignedIn, String> {
    let sealed = Sealed::new(server_key, AUTH_INFO)?;
    let (nonce, body) = sealed.seal(join_ticket.as_bytes())?;
    let frame = format!("AUTH 1 {} {nonce} {body}", hex(&sealed.ours));
    let answer = link.open(TIMEOUT)?.exchange(&frame)?;
    if let Some(word) = answer.strip_prefix("ERROR ") {
        return Err(refusal(word.trim()));
    }
    let mut fields = answer.split(' ');
    let (Some("TICKET"), Some(nonce), Some(body), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return Err(msg_str!("The server did not answer.").into());
    };
    let clear = sealed
        .open(nonce, body)
        .and_then(|c| String::from_utf8(c).ok())
        .ok_or_else(|| msg_str!("The server did not answer.").to_string())?;
    // Servers before ROME VI's free-roam-only release add a third field (a Story character);
    // it means nothing now and is ignored.
    let mut parts = clear.split('\t');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(ticket), Some(name), _, None) if !ticket.is_empty() => Ok(SignedIn {
            ticket: ticket.into(),
            name: name.into(),
        }),
        _ => Err(msg_str!("The server did not answer.").into()),
    }
}

/// Who hears a lease's answers (romevi-server sends `players`, `capacity` and the server's own
/// Discord `presence` in them); none when the lease ended.
pub(super) type Heard = Box<dyn Fn(Option<&Value>) + Send>;

/// A request on a lease's line, and who waits for its answer.
type Call = (Value, Sender<Result<Value, String>>);

/// The server's launcher lease, kept alive on its own thread until dropped (then closed, and the
/// connection with it).
pub(crate) struct Lease {
    pub token: String,
    /// What the server asks the player's permission for, read for a [`Purpose::Look`].
    pub wishes: Vec<Wish>,
    /// The mods every player there has ([`super::server_mods`]).
    pub mods: Set,
    /// The server has something a game takes in only while it starts.
    pub needs_start: bool,
    /// The server asked for it: the game joins with it, and is off the server without it. One a
    /// server did not ask for only tells it how the player comes and goes.
    pub asked: bool,
    /// What the server is told as it closes.
    why: Arc<Mutex<Option<Why>>>,
    /// The server is to be told that the game starts for it.
    starts: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    lost: Arc<AtomicBool>,
    calls: Sender<Call>,
    thread: Option<JoinHandle<()>>,
}

/// What a join is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// The game's own join: it plays with what comes of it.
    Game,
    /// The launcher's before that: whether a join would work, and what the player is asked first. The
    /// lease is opened also where the server needs none, as its files and wishes are told on it.
    Look,
}

/// Who hears a lease's answers in the launcher: the player count and the server's own presence
/// go to Discord (discord.rs).
pub(super) fn lease_heard() -> Heard {
    Box::new(|reply| {
        crate::integrations::discord::server_said(reply);
    })
}

impl Lease {
    /// Opens the lease on a stream of `link`, signed in with the server's `ticket`; `heard` is
    /// told each answer, and none when the lease ends.
    pub(crate) fn open(
        link: &Link,
        server_key: &str,
        ticket: &str,
        heard: Heard,
    ) -> Result<Self, String> {
        Self::open_with(link, server_key, ticket, heard, Purpose::Game)
    }

    /// The lease of the launcher's own look, with the server's wishes.
    fn open_to_look(link: &Link, server_key: &str, ticket: &str) -> Result<Self, String> {
        Self::open_with(link, server_key, ticket, Box::new(|_| {}), Purpose::Look)
    }

    /// The lease on a server that asks for none. It brings the launcher nothing (no presence) and the
    /// game nothing: it is there to tell the server why the game is gone.
    fn open_unasked(link: &Link, server_key: &str, ticket: &str) -> Result<Self, String> {
        let quiet = Box::new(|_: Option<&Value>| {});
        let mut lease = Self::open_with(link, server_key, ticket, quiet, Purpose::Game)?;
        lease.asked = false;
        Ok(lease)
    }

    fn open_with(
        link: &Link,
        server_key: &str,
        ticket: &str,
        heard: Heard,
        purpose: Purpose,
    ) -> Result<Self, String> {
        let sealed = Sealed::new(server_key, LEASE_INFO)?;
        let mut stream = link.open(TIMEOUT)?;
        let link = link.clone();
        let request = json!({ "op": "open", "role": "guest", "ticket": ticket });
        let reply = lease_call(&sealed, &mut stream, &request)?;
        // Launcher, game and server of a release belong together.
        if !reply["wishes"].is_object() {
            return Err(other_version());
        }
        let token = token_of(&reply)?;
        heard(Some(&reply));
        let wishes = match purpose {
            Purpose::Game => Vec::new(),
            Purpose::Look => wishes::read(&reply["wishes"], |at| {
                let ask = json!({ "op": "wishes", "at": at });
                lease_call(&sealed, &mut stream, &ask)
            }),
        };
        let mods = listing::read(&reply["mods"], |at| {
            let ask = json!({ "op": "mods", "at": at });
            lease_call(&sealed, &mut stream, &ask)
        })?;
        let needs_start = needs_start(&reply);
        let (calls, called) = channel::<Call>();
        let stop = Arc::new(AtomicBool::new(false));
        let lost = Arc::new(AtomicBool::new(false));
        let why: Arc<Mutex<Option<Why>>> = Arc::default();
        let starts = Arc::new(AtomicBool::new(false));
        let thread = {
            let (stop, lost) = (stop.clone(), lost.clone());
            let (why, starts) = (why.clone(), starts.clone());
            std::thread::Builder::new()
                .name("romevi-lease".into())
                .spawn(move || {
                    let mut sequence = 0u64;
                    let mut renewed = Instant::now();
                    let tell_start = |stream: &mut Line| {
                        if starts.swap(false, Ordering::AcqRel) {
                            let _ = lease_call(&sealed, stream, &json!({ "op": "start" }));
                        }
                    };
                    while !stop.load(Ordering::Acquire) {
                        match called.recv_timeout(LEASE_TICK) {
                            Ok((request, answers)) => {
                                let answer = lease_call(&sealed, &mut stream, &request);
                                let _ = answers.send(answer);
                            }
                            Err(RecvTimeoutError::Timeout) => {}
                            // Nobody can ask any more.
                            Err(RecvTimeoutError::Disconnected) => std::thread::sleep(LEASE_TICK),
                        }
                        tell_start(&mut stream);
                        if renewed.elapsed() < LEASE_PING {
                            continue;
                        }
                        renewed = Instant::now();
                        sequence += 1;
                        let ping = json!({ "op": "ping", "sequence": sequence });
                        match lease_call(&sealed, &mut stream, &ping) {
                            Ok(reply) => heard(Some(&reply)),
                            Err(_) => {
                                lost.store(true, Ordering::Release);
                                heard(None);
                                return;
                            }
                        }
                    }
                    heard(None);
                    tell_start(&mut stream);
                    let why = *why.lock().unwrap_or_else(PoisonError::into_inner);
                    let _ = lease_call(&sealed, &mut stream, &closing(why));
                    drop(stream);
                    link.close();
                })
                .map_err(|e| e.to_string())?
        };
        Ok(Self {
            token,
            wishes,
            mods,
            needs_start,
            asked: true,
            why,
            starts,
            stop,
            lost,
            calls,
            thread: Some(thread),
        })
    }

    /// Asks the server `request` on the lease's own line.
    pub(super) fn call(&self, request: Value) -> Result<Value, String> {
        let silent = || msg_str!("The server did not answer.").to_owned();
        let (answers, answer) = channel();
        self.calls.send((request, answers)).map_err(|_| silent())?;
        // The line's own limit, and that of a renewal it may be busy with.
        answer.recv_timeout(TIMEOUT * 2).map_err(|_| silent())?
    }

    /// The game starts for this server now: the server hears of the player from here on.
    pub(super) fn game_starts(&self) {
        self.starts.store(true, Ordering::Release);
    }

    /// Closes the lease, telling the server why.
    pub(super) fn close(self, why: Option<Why>) {
        *self.why.lock().unwrap_or_else(PoisonError::into_inner) = why;
    }

    /// Whether the server stopped answering (or banned the account).
    pub(crate) fn lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }
}

/// The token of an opened lease.
fn token_of(reply: &Value) -> Result<String, String> {
    let token = reply["lease"].as_str().filter(|token| !token.is_empty());
    let token = token.ok_or_else(|| msg_str!("The server did not answer.").to_owned())?;
    Ok(token.to_owned())
}

/// Whether the server that answered an opened lease has something a game takes in only while it starts:
/// it lists what (`needs_start`), often nothing.
fn needs_start(reply: &Value) -> bool {
    reply["needs_start"]
        .as_array()
        .is_some_and(|whys| !whys.is_empty())
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A server that does not speak as this launcher does.
pub(super) fn other_version() -> String {
    msg_str!("This server runs another version of ROME VI and cannot be joined with this launcher.")
        .into()
}

fn lease_call(sealed: &Sealed, stream: &mut Line, request: &Value) -> Result<Value, String> {
    let (nonce, body) = sealed.seal(request.to_string().as_bytes())?;
    let answer = stream.exchange(&format!("LAUNCHER 1 {} {nonce} {body}", hex(&sealed.ours)))?;
    let mut fields = answer.split(' ');
    let (Some("LEASE"), Some(nonce), Some(body), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return Err(other_version());
    };
    let reply: Value = sealed
        .open(nonce, body)
        .and_then(|c| serde_json::from_slice(&c).ok())
        .ok_or_else(|| msg_str!("The server did not answer.").to_string())?;
    if let Some(word) = reply["error"].as_str() {
        return Err(refusal(word));
    }
    Ok(reply)
}

/// A server joined: the sign-in, the lease when it wants one (holding the connection), and the
/// connection, whose server key the game pins and which the launcher's other streams use.
pub(crate) struct Joined {
    pub signed: SignedIn,
    /// The session protocol the server said it speaks (`PUBLIC 1`).
    pub protocol: String,
    pub lease: Option<Lease>,
    pub link: Link,
}

/// Asks the portal for a join ticket: sign-in key `audience`, portal id `server`, and the key
/// the connection proved.
pub(crate) type AskTicket =
    Box<dyn Fn(&str, &str, &str) -> Result<super::account::JoinTicket, String> + Send + Sync>;
/// Asks the portal for the key it lists for the server with this portal id now.
pub(crate) type AskKey = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;
/// Connects to the server: straight, or punching through its router ([`super::punch`]).
pub(crate) type Connect = Box<dyn Fn(SocketAddr, Trust) -> Result<Link, Failure> + Send + Sync>;

/// What [`join`] asks the portal; tests replace it.
pub(crate) struct Portal {
    /// A join ticket for the server with sign-in key `audience` and portal id `server`
    /// ([`super::account::join_ticket`]).
    pub ticket: AskTicket,
    /// The key the portal lists for the server with this portal id now (its page), if any.
    pub key: AskKey,
    pub connect: Connect,
    pub purpose: Purpose,
}

impl Portal {
    pub(super) fn launchers(purpose: Purpose) -> Self {
        Self {
            purpose,
            ticket: Box::new(super::account::join_ticket),
            key: Box::new(|id| super::servers::by_id(id).ok().and_then(|page| page.key)),
            connect: Box::new(|address, trust| Link::connect(address, trust, CONNECT_TIMEOUT)),
        }
    }
}

/// A server elsewhere that the portal names no key for: it speaks only TCP (an older ROME VI
/// server), and this launcher speaks only QUIC.
fn no_key() -> String {
    msg_str!("This server runs an older ROME VI server program that this launcher cannot join. Its owner needs to update it.").to_owned()
}

/// The portal's join answer names no key for a server elsewhere: it stopped a moment ago, or it
/// is too old to speak QUIC.
fn no_key_now() -> String {
    msg_str!("The ROME VI portal cannot vouch for this server right now: it may have just stopped, or it runs an older ROME VI server program. Try again in a minute.").to_owned()
}

/// Whether a server at `ip` is joined when the portal names no key for it; `pinned`: its key was
/// known before the connection, `listed`: it names a portal id. That is a server on this PC, one
/// on this network (virtual ones too) at the key it announced there ([`super::lan`]), and one
/// that names no portal id at the key the player said yes to ([`super::direct`]). One that names
/// a portal id is never joined over the internet unless the portal agrees.
fn goes_unvouched(ip: std::net::IpAddr, pinned: bool, listed: bool) -> bool {
    ip.is_loopback() || (pinned && (!listed || super::lan::on_network(ip)))
}

/// Everything step by step (the module's notes): sign in at `address` with the player's ROME VI
/// account and open its lease when it wants one. `server_id` is its portal id, empty for a server
/// on this PC that names none; `pinned` the key the portal lists for it (none for one on this
/// PC); `protocol` the game client's, when known: another one than the server's is refused
/// before the portal is asked ([`super::build_protocol::check`]). Blocks on the network.
pub(crate) fn join(
    address: SocketAddr,
    server_id: &str,
    pinned: Option<&str>,
    protocol: Option<&str>,
    purpose: Purpose,
) -> Result<Joined, String> {
    let portal = Portal::launchers(purpose);
    join_with(address, server_id, pinned, protocol, &portal, lease_heard())
}

pub(super) fn join_with(
    address: SocketAddr,
    server_id: &str,
    pinned: Option<&str>,
    protocol: Option<&str>,
    portal: &Portal,
    heard: Heard,
) -> Result<Joined, String> {
    let listed = super::servers::server_id(server_id).is_some();
    let mut pin = match pinned {
        Some(text) => Some(Key::parse(text).ok_or_else(identity_mismatch)?),
        None => None,
    };
    let mut heard = Some(heard);
    // Each at most once: the portal's page read again after a key mismatch, and a fresh start
    // with the key the portal's join answer names.
    let (mut refetched, mut restarted) = (false, false);
    loop {
        let trust = match pin {
            Some(key) => Trust::Key(key),
            None if address.ip().is_loopback() => Trust::Loopback,
            None => return Err(no_key()),
        };
        let link = match (portal.connect)(address, trust) {
            Ok(link) => link,
            Err(Failure::Identity) if listed && !refetched && pin.is_some() => {
                refetched = true;
                // The server may have been reinstalled a moment ago: the portal's key now.
                match (portal.key)(server_id).as_deref().and_then(Key::parse) {
                    Some(key) if Some(key) != pin => {
                        pin = Some(key);
                        continue;
                    }
                    _ => return Err(identity_mismatch()),
                }
            }
            Err(Failure::Identity) if !listed => return Err(super::quic::identity_changed()),
            Err(failure) => return Err(failure.message(address)),
        };
        let info = server_info(&link)?;
        super::build_protocol::check(protocol, &info.protocol)?;
        if !info.sign_in {
            return Err(msg_str!("This server does not take ROME VI accounts.").into());
        }
        let public_key = info
            .public_key
            .as_deref()
            .ok_or_else(|| msg_str!("This server does not take ROME VI accounts.").to_string())?;
        let ticket = (portal.ticket)(public_key, server_id, &link.key().to_string())?;
        match ticket.key.as_deref().map(Key::parse) {
            Some(Some(key)) if key == link.key() => {}
            Some(Some(key)) => {
                link.close();
                if restarted {
                    return Err(identity_mismatch());
                }
                restarted = true;
                pin = Some(key);
                continue;
            }
            Some(None) => return Err(identity_mismatch()),
            None if !goes_unvouched(address.ip(), pinned.is_some(), listed) => {
                return Err(no_key_now())
            }
            None => {}
        }
        super::vouched::tell(server_id, ticket.key.is_some());
        let signed = sign_in(&link, public_key, &ticket.ticket)?;
        let ticket = &signed.ticket;
        let lease = match (portal.purpose, heard.take()) {
            (Purpose::Look, _) => Some(Lease::open_to_look(&link, public_key, ticket)?),
            (Purpose::Game, Some(heard)) if info.launcher => {
                Some(Lease::open(&link, public_key, ticket, heard)?)
            }
            // One the server did not ask for is no part of the join: it works without.
            (Purpose::Game, _) => Lease::open_unasked(&link, public_key, ticket).ok(),
        };
        return Ok(Joined {
            signed,
            protocol: info.protocol,
            lease,
            link,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_server_the_player_can_mean_goes_without_the_portals_word() {
        let on = |ip: &str, pinned, listed| goes_unvouched(ip.parse().unwrap(), pinned, listed);
        for listed in [false, true] {
            assert!(on("127.0.0.1", false, listed));
            assert!(on("192.168.1.20", true, listed));
            assert!(!on("192.168.1.20", false, listed));
            assert!(!on("203.0.113.7", false, listed));
        }
        // Over the internet: the player's yes to a server that names no portal id. One that
        // names an id the portal does not vouch for is refused, whatever the player says.
        assert!(on("203.0.113.7", true, false));
        assert!(!on("203.0.113.7", true, true));
    }

    #[test]
    fn a_server_needs_a_starting_game_only_when_it_says_what_for() {
        assert!(needs_start(&json!({ "needs_start": ["type-files"] })));
        assert!(!needs_start(&json!({ "needs_start": [] })));
        assert!(!needs_start(&json!({ "lease": "token" })));
    }
}
