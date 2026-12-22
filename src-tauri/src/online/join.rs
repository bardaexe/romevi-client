// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Playing on a ROME VI server: what the launcher does so the game can join.
//!
//! The game only ever starts into a server, and needs the launcher open while it plays. The
//! launcher starts it with the server's address and a private pipe back to itself
//! ([`GameLink::env`]); when the game asks to join, the launcher ([`join`]):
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
//!    Opening it, the launcher says it shows profile prompts (`"features": ["profile-ask"]`); the
//!    server then names the requests its player is asked about in its answers
//!    (`profile_asks`, [`super::profiles`]).
//!
//! Steps 2, 4 and 5 are streams on the one connection, and the lease's stream stays open with
//! it. The game hears the key with its join answer and connects with it pinned.
//!
//! Both server requests use a fresh X25519 key per sign-in or lease: X25519 with the server's
//! key through HKDF-SHA256 (salt: our public key, then the server's; info `romevi-auth-1` or
//! `romevi-launcher-presence-1`) gives one ChaCha20-Poly1305 key for both directions. This is
//! the server's own construction (`romevi-server` `auth.rs` and `launcher.rs`).
//!
//! The game's pipe (`romevi-client` `launcher.rs` in the server repository): every line carries
//! HMAC-SHA256 under a secret only the launcher and the game hold, and counters only go up. Its
//! requests are `join` (answered `{name, ticket, lease, key}`, `key` the server's 64 hex digits),
//! `leave` and `telemetry`: a telemetry token from the portal for the
//! signed-in player on the server the game was started for ([`super::account::telemetry_token`];
//! romevi-portal `docs/telemetry.md`). The launcher never sees the telemetry itself.
//!
//! The game shows profile prompts too: it asks `profile-prompt` about once a second (answered
//! `{prompt: null}` or the prompt with its words in the player's language) and sends the
//! player's answer with `profile-answer` (`{id, share, never_ask, dismiss}`), which closes the
//! launcher's own prompt ([`super::profiles`]). An older game asks neither; an older launcher
//! refuses both as requests it does not understand, and the game stops asking.
//!
//! Gameplay telemetry needs both the server's owner (`telemetry` in server.cfg, which the server
//! tells the game) and the player (Settings › Privacy, [`set_gameplay_telemetry`]). The player's
//! choice reaches the game twice: as `ROMEVI_TELEMETRY` (`1` or `0`) when it starts, and live
//! through `telemetry-consent` (`{"telemetry": bool}`), which the game asks every few seconds and
//! before each batch, so a change while playing applies at once. While it is off the launcher
//! also refuses every `telemetry` request with `telemetry_disabled`, without asking the portal:
//! a game that ignored the choice gets no token, and nothing it recorded can be sent.
//!
//! Voice ([`set_voice`]): `ROMEVI_PROXIMITY_VOICE` at start, `voice-settings` every second.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde::Deserialize;
use serde_json::{json, Value};

use super::quic::{identity_mismatch, Failure, Key, Line, Link, Trust, FRAME_LIMIT};
use super::sealed::Sealed;

/// How long each answer may take.
pub(super) const TIMEOUT: Duration = Duration::from_secs(10);
/// How long a server elsewhere may take to answer the connection (its idle limit too).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const AUTH_INFO: &[u8] = b"romevi-auth-1";
const LEASE_INFO: &[u8] = b"romevi-launcher-presence-1";
/// How often a lease is renewed; the server lets one lapse after 8 seconds.
const LEASE_PING: Duration = Duration::from_secs(2);
/// Random bytes in the secret the game signs its link with.
const LINK_SECRET_BYTES: usize = 32;
/// Hex digits per byte.
const HEX_DIGITS_PER_BYTE: usize = 2;
/// How often the lease thread wakes to look for a stop.
const LEASE_TICK: Duration = Duration::from_millis(100);
/// How long the game link waits before it listens again after a failed accept.
const ACCEPT_RETRY: Duration = Duration::from_millis(50);
/// The loudest music volume the game reports.
const MUSIC_VOLUME_MAX: u8 = 100;
/// The longest offline reason from the game that is shown, in characters.
const OFFLINE_REASON_MAX_CHARS: usize = 300;

use super::choices::{gameplay_telemetry, voice_enabled, voice_settings};
pub(crate) use super::choices::{set_gameplay_telemetry, set_voice};

pub(crate) use super::server_info::{look_local, resolve, server_info, ServerInfo};

pub(super) fn random<const N: usize>() -> Result<[u8; N], String> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; N];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| msg_str!("Could not join the server.").to_string())?;
    Ok(bytes)
}

pub(super) fn hex(bytes: &[u8]) -> String {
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
type Heard = Box<dyn Fn(Option<&Value>) + Send>;

/// The server's launcher lease, kept alive on its own thread until dropped (then closed, and the
/// connection with it).
pub(crate) struct Lease {
    pub token: String,
    stop: Arc<AtomicBool>,
    lost: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

/// Who hears a lease's answers in the launcher: the player count and the server's own presence
/// go to Discord (discord.rs), and the profile requests they name to the prompts (profiles.rs).
pub(super) fn lease_heard() -> Heard {
    Box::new(|reply| {
        crate::integrations::discord::server_said(reply);
        super::profiles::lease_said(reply);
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
        let sealed = Sealed::new(server_key, LEASE_INFO)?;
        let mut stream = link.open(TIMEOUT)?;
        let link = link.clone();
        // Every player is a `guest`: servers before the free-roam-only release still read
        // the role. Servers before profile sharing ignore `features`.
        let reply = lease_call(
            &sealed,
            &mut stream,
            &json!({ "op": "open", "role": "guest", "ticket": ticket,
                "features": [super::profiles::FEATURE] }),
        )?;
        let token = reply["lease"]
            .as_str()
            .filter(|t| !t.is_empty())
            .ok_or_else(|| msg_str!("The server did not answer.").to_string())?
            .to_owned();
        heard(Some(&reply));
        let stop = Arc::new(AtomicBool::new(false));
        let lost = Arc::new(AtomicBool::new(false));
        let thread = {
            let (stop, lost) = (stop.clone(), lost.clone());
            std::thread::Builder::new()
                .name("romevi-lease".into())
                .spawn(move || {
                    let mut sequence = 0u64;
                    let mut waited = Duration::ZERO;
                    while !stop.load(Ordering::Acquire) {
                        std::thread::sleep(LEASE_TICK);
                        waited += LEASE_TICK;
                        if waited < LEASE_PING {
                            continue;
                        }
                        waited = Duration::ZERO;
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
                    let _ = lease_call(&sealed, &mut stream, &json!({ "op": "close" }));
                    drop(stream);
                    link.close();
                })
                .map_err(|e| e.to_string())?
        };
        Ok(Self {
            token,
            stop,
            lost,
            thread: Some(thread),
        })
    }

    /// Whether the server stopped answering (or banned the account).
    pub(crate) fn lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn lease_call(sealed: &Sealed, stream: &mut Line, request: &Value) -> Result<Value, String> {
    let (nonce, body) = sealed.seal(request.to_string().as_bytes())?;
    let answer = stream.exchange(&format!("LAUNCHER 1 {} {nonce} {body}", hex(&sealed.ours)))?;
    let mut fields = answer.split(' ');
    let (Some("LEASE"), Some(nonce), Some(body), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return Err(msg_str!("The server refused the launcher.").into());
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

/// Asks the portal for a join ticket: sign-in key `audience`, portal id `server`.
pub(crate) type AskTicket =
    Box<dyn Fn(&str, &str) -> Result<super::account::JoinTicket, String> + Send + Sync>;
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
}

impl Portal {
    pub(super) fn launchers() -> Self {
        Self {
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
) -> Result<Joined, String> {
    let portal = Portal::launchers();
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
        let ticket = (portal.ticket)(public_key, server_id)?;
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
            // Only a server on this PC, or one on this network (virtual ones too) at the key
            // it announced there ([`super::lan`]), goes without the portal's word.
            None if !(address.ip().is_loopback()
                || (pinned.is_some() && super::lan::on_network(address.ip()))) =>
            {
                return Err(no_key_now())
            }
            None => {}
        }
        let signed = sign_in(&link, public_key, &ticket.ticket)?;
        let lease = match (info.launcher, heard.take()) {
            (true, Some(heard)) => Some(Lease::open(&link, public_key, &signed.ticket, heard)?),
            _ => None,
        };
        return Ok(Joined {
            signed,
            protocol: info.protocol,
            lease,
            link,
        });
    }
}

// ---- The game's pipe -----------------------------------------------------------------------

type Mac = ring::hmac::Key;
/// How a link joins a server, with its portal id, the key pinned and the game's protocol
/// ([`join`]; tests replace the network).
type Joiner = Box<
    dyn Fn(SocketAddr, &str, Option<&str>, Option<&str>) -> Result<Joined, String> + Send + Sync,
>;
/// How a link gets a telemetry token for a server's portal id
/// ([`super::account::telemetry_token`]; tests replace the portal).
type Teller = Box<dyn Fn(&str) -> Result<Value, super::account::TelemetryRefused> + Send + Sync>;
/// Whether the player allows gameplay telemetry now ([`gameplay_telemetry`]; tests replace it).
type Consent = Box<dyn Fn() -> bool + Send + Sync>;

/// How the player's answer from the game is taken ([`super::profiles::answer`]).
type Answerer = Box<dyn Fn(&super::profiles::Answer) -> Result<(), String> + Send + Sync>;

/// The profile prompts the game shows and answers ([`super::profiles`]; tests replace them).
pub(crate) struct Prompts {
    /// What `profile-prompt` is answered.
    pub prompt: Box<dyn Fn() -> Value + Send + Sync>,
    /// The player's answer, given in the game.
    pub answer: Answerer,
}

impl Prompts {
    fn launchers() -> Self {
        Self {
            prompt: Box::new(super::profiles::game_prompt),
            answer: Box::new(super::profiles::answer),
        }
    }
}

/// Why the launcher did not do what the game asked: a sentence, and for an answer the game acts
/// on, a code (`telemetry_disabled`).
#[derive(Debug)]
struct Refusal {
    error: String,
    code: Option<&'static str>,
}

impl From<String> for Refusal {
    fn from(error: String) -> Self {
        Self { error, code: None }
    }
}

impl From<&str> for Refusal {
    fn from(error: &str) -> Self {
        error.to_owned().into()
    }
}

fn mac(key: &Mac, text: &str) -> String {
    hex(ring::hmac::sign(key, text.as_bytes()).as_ref())
}

fn verify(key: &Mac, text: &str, proof: &str) -> bool {
    unhex(proof).is_some_and(|p| ring::hmac::verify(key, text.as_bytes(), &p).is_ok())
}

/// The link to one running game: its pipe, its secret, the server it may join (and that server's
/// portal id), and the leases it holds. Dropping it closes the pipe and the leases.
pub(crate) struct GameLink {
    endpoint: String,
    secret_hex: String,
    server: String,
    shared: Arc<LinkShared>,
    thread: Option<JoinHandle<()>>,
}

struct LinkShared {
    key: Mac,
    server: String,
    /// The server's portal id (a UUID), for telemetry tokens.
    server_id: String,
    /// The server key the portal lists for the server (none for one on this PC), and after a
    /// join the key that join found, for the next.
    server_key: Mutex<Option<String>>,
    stop: AtomicBool,
    last_request: AtomicU64,
    leases: Mutex<BTreeMap<String, Lease>>,
    /// Why the game left the server, when it said so before closing.
    offline: Mutex<Option<String>>,
    /// Joins the game asks for; tests replace the network.
    join: Joiner,
    /// Telemetry tokens the game asks for; tests replace the portal.
    telemetry: Teller,
    /// The STUN servers, when the game punches through the server's router to join (a server
    /// listed behind a router, [`super::punch`]).
    punch: std::sync::OnceLock<Vec<String>>,
    /// The player's choice, read at each request; tests replace the setting.
    consent: Consent,
    /// The profile prompts; tests replace them.
    prompts: Prompts,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
enum GameRequest {
    /// Released games also send `"role": "guest"`, which is ignored; older ones no `protocol`.
    Join {
        address: String,
        protocol: Option<String>,
    },
    Leave {
        lease: String,
    },
    /// A telemetry token for the player on this server.
    Telemetry,
    /// Whether the player allows gameplay telemetry now.
    TelemetryConsent,
    /// The player's voice settings now (Settings › Voice), asked every second.
    VoiceSettings,
    /// The game is not on the server and closes: why, for the launcher to show.
    Offline {
        reason: String,
    },
    /// The profile prompt the player is asked now, with its words.
    ProfilePrompt,
    /// The player's answer to a profile prompt, given in the game.
    ProfileAnswer(super::profiles::Answer),
    /// Where the game's socket is seen outside: the portal has the server knock on it.
    Punch {
        outside: String,
    },
}

impl GameLink {
    /// Opens the pipe for a game that will play on `server` (`host:port`), whose portal id is
    /// `server_id` and whose key the portal lists as `key` (none for a server on this PC);
    /// `punch` names STUN servers when both punch through the server's router.
    pub(crate) fn start(
        server: &str,
        server_id: &str,
        key: Option<&str>,
        punch: Option<Vec<String>>,
    ) -> Result<Self, String> {
        let joiner: Joiner = match punch.clone() {
            Some(stun) => Box::new(move |address, id, key, protocol| {
                super::punch::join_punched(address, id, key, protocol, &stun)
            }),
            None => Box::new(join),
        };
        let link = Self::start_with(
            server,
            server_id,
            key,
            joiner,
            Box::new(super::account::telemetry_token),
            Box::new(gameplay_telemetry),
            Prompts::launchers(),
        )?;
        if let Some(stun) = punch {
            let _ = link.shared.punch.set(stun);
        }
        Ok(link)
    }

    /// Opens the pipe for a single-player game (Developer mode's "Launch single-player"): the
    /// launcher's private link the runtime starts with, which joins no server, hands out no
    /// telemetry token and asks nothing. Only its [`Self::session_env`] goes to the game.
    pub(crate) fn single_player() -> Result<Self, String> {
        const NONE: &str = "A single-player game joins no server.";
        Self::start_with(
            "",
            "",
            None,
            Box::new(|_, _, _, _| Err(NONE.into())),
            Box::new(|_| Err(super::account::TelemetryRefused::Disabled(NONE.into()))),
            Box::new(|| false),
            Prompts {
                prompt: Box::new(|| Value::Null),
                answer: Box::new(|_| Err(NONE.into())),
            },
        )
    }

    fn start_with(
        server: &str,
        server_id: &str,
        key: Option<&str>,
        join: Joiner,
        telemetry: Teller,
        consent: Consent,
        prompts: Prompts,
    ) -> Result<Self, String> {
        let secret = random::<LINK_SECRET_BYTES>()?;
        let listener = crate::platform::LocalListener::bind()
            .map_err(|error| msg!("Could not prepare online play: {e}", e = error))?;
        let endpoint = listener.endpoint().to_owned();
        let shared = Arc::new(LinkShared {
            key: ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &secret),
            server: server.to_owned(),
            server_id: server_id.to_owned(),
            server_key: Mutex::new(key.map(str::to_owned)),
            stop: AtomicBool::new(false),
            last_request: AtomicU64::new(0),
            leases: Mutex::default(),
            offline: Mutex::default(),
            join,
            telemetry,
            punch: Default::default(),
            consent,
            prompts,
        });
        let thread = {
            let shared = shared.clone();
            std::thread::Builder::new()
                .name("romevi-game-link".into())
                .spawn(move || {
                    while !shared.stop.load(Ordering::Acquire) {
                        let Ok(stream) = listener.accept() else {
                            std::thread::sleep(ACCEPT_RETRY);
                            continue;
                        };
                        if shared.stop.load(Ordering::Acquire) {
                            break;
                        }
                        let shared = shared.clone();
                        let _ = std::thread::Builder::new()
                            .name("romevi-game-line".into())
                            .spawn(move || serve(&shared, stream));
                    }
                })
                .map_err(|e| e.to_string())?
        };
        Ok(Self {
            endpoint,
            secret_hex: hex(&secret),
            server: server.to_owned(),
            shared,
            thread: Some(thread),
        })
    }

    /// The environment the game starts with. `ROMEVI_TELEMETRY` is the player's choice now:
    /// `0` and the game records nothing from its first frame.
    pub(crate) fn env(&self) -> Vec<(&'static str, String)> {
        vec![
            ("ROMEVI_SERVER", self.server.clone()),
            ("ROMEVI_LAUNCHER_PIPE", self.endpoint.clone()),
            ("ROMEVI_LAUNCHER_SECRET", self.secret_hex.clone()),
            (
                "ROMEVI_TELEMETRY",
                if (self.shared.consent)() { "1" } else { "0" }.to_owned(),
            ),
            // Voice at the game's start; the voice settings on the pipe decide from then on.
            (
                "ROMEVI_PROXIMITY_VOICE",
                if voice_enabled() { "1" } else { "0" }.to_owned(),
            ),
        ]
    }

    /// The launcher's session alone, for a single-player game: the pipe and its secret, without
    /// a server or the telemetry choice.
    pub(crate) fn session_env(&self) -> Vec<(&'static str, String)> {
        vec![
            ("ROMEVI_LAUNCHER_PIPE", self.endpoint.clone()),
            ("ROMEVI_LAUNCHER_SECRET", self.secret_hex.clone()),
        ]
    }

    /// Why the game left the server, when it said so before closing (its last request).
    pub(crate) fn offline_reason(&self) -> Option<String> {
        self.shared.offline.lock().ok()?.clone()
    }

    /// Whether any lease the game holds was lost (the server stopped answering or banned).
    pub(crate) fn lease_lost(&self) -> bool {
        self.shared
            .leases
            .lock()
            .map(|l| l.values().any(Lease::lost))
            .unwrap_or(true)
    }
}

impl Drop for GameLink {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        crate::platform::LocalListener::wake(&self.endpoint);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        if let Ok(mut leases) = self.shared.leases.lock() {
            leases.clear();
        }
    }
}

fn read_game_line(reader: &mut impl BufRead) -> Option<String> {
    let mut line = String::new();
    reader.take(FRAME_LIMIT as u64).read_line(&mut line).ok()?;
    line.strip_suffix('\n').map(str::to_owned)
}

/// One connection from the game: a presence line kept open, or one request.
fn serve(shared: &LinkShared, stream: Box<dyn crate::platform::IpcStream>) {
    let mut reader = BufReader::new(stream);
    let Some(first) = read_game_line(&mut reader) else {
        return;
    };
    if first.starts_with("PING ") {
        let mut last = 0u64;
        let mut line = first;
        while let Some((counter, reply)) = answer_ping(shared, &line, last) {
            last = counter;
            if reader
                .get_mut()
                .write_all(format!("{reply}\n").as_bytes())
                .is_err()
            {
                break;
            }
            match read_game_line(&mut reader) {
                Some(next) => line = next,
                None => break,
            }
        }
        // The game is gone (or spoke out of turn): its leases go with it.
        if let Ok(mut leases) = shared.leases.lock() {
            leases.clear();
        }
    } else if first.starts_with("REQUEST ") {
        if let Some(reply) = answer_request(shared, &first) {
            let _ = reader.get_mut().write_all(format!("{reply}\n").as_bytes());
        }
    }
}

/// `PING <n> <nonce> <mac("game:n:nonce[:music:v]")> [v]` → `OK <n> <mac("launcher:n:nonce")>`.
fn answer_ping(shared: &LinkShared, line: &str, last: u64) -> Option<(u64, String)> {
    let mut fields = line.split(' ');
    let (Some("PING"), Some(number), Some(nonce), Some(proof)) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return None;
    };
    let music = fields.next();
    if fields.next().is_some() {
        return None;
    }
    let counter: u64 = number.parse().ok().filter(|c| *c > last)?;
    let suffix = match music {
        Some(volume) => format!(
            ":music:{}",
            volume.parse::<u8>().ok()?.min(MUSIC_VOLUME_MAX)
        ),
        None => String::new(),
    };
    if !verify(
        &shared.key,
        &format!("game:{counter}:{nonce}{suffix}"),
        proof,
    ) {
        return None;
    }
    Some((
        counter,
        format!(
            "OK {counter} {}",
            mac(&shared.key, &format!("launcher:{counter}:{nonce}"))
        ),
    ))
}

/// `REQUEST <n> <nonce> <mac("request:n:nonce:payload")> <payload>` →
/// `RESPONSE <n> <encoded> <mac("response:n:nonce:encoded")>`.
fn answer_request(shared: &LinkShared, line: &str) -> Option<String> {
    let mut fields = line.split(' ');
    let (Some("REQUEST"), Some(number), Some(nonce), Some(proof), Some(payload), None) = (
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
    ) else {
        return None;
    };
    let counter: u64 = number.parse().ok()?;
    if !verify(
        &shared.key,
        &format!("request:{counter}:{nonce}:{payload}"),
        proof,
    ) {
        return None;
    }
    // Counters only go up: a request seen before is not answered again.
    if shared.last_request.fetch_max(counter, Ordering::AcqRel) >= counter {
        return None;
    }
    let reply = match URL_SAFE_NO_PAD
        .decode(payload)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<GameRequest>(&bytes).ok())
    {
        Some(request) => match handle(shared, request) {
            Ok(value) => json!({ "ok": true, "value": value }),
            Err(Refusal { error, code: None }) => json!({ "ok": false, "error": error }),
            Err(Refusal {
                error,
                code: Some(code),
            }) => json!({ "ok": false, "error": error, "code": code }),
        },
        None => {
            json!({ "ok": false, "error": msg_str!("The launcher did not understand the game.") })
        }
    };
    let encoded = URL_SAFE_NO_PAD.encode(reply.to_string());
    let proof = mac(
        &shared.key,
        &format!("response:{counter}:{nonce}:{encoded}"),
    );
    Some(format!("RESPONSE {counter} {encoded} {proof}"))
}

/// A join the launcher could not make: the portal's reason carries a code, so the game stops
/// trying again at once.
fn refused(error: String) -> Refusal {
    let down = super::preflight::is_portal_down(&error);
    let code = down.then_some(super::preflight::PORTAL_DOWN_CODE);
    Refusal { error, code }
}

fn handle(shared: &LinkShared, request: GameRequest) -> Result<Value, Refusal> {
    match request {
        GameRequest::Join { address, protocol } => {
            // The game joins only the server it was started for.
            if !address.eq_ignore_ascii_case(&shared.server) {
                return Err(msg_str!(
                    "The game asked for another server than the one it was started for."
                )
                .into());
            }
            let pinned = shared.server_key.lock().map_err(|e| e.to_string())?.clone();
            let (id, pinned, protocol) =
                (&shared.server_id, pinned.as_deref(), protocol.as_deref());
            let joined =
                (shared.join)(resolve(&address)?, id, pinned, protocol).map_err(refused)?;
            // A key the portal named for the next join (the game joins again after a server
            // restart); a server on this PC is looked at with loopback trust each time.
            if pinned.is_some() {
                *shared.server_key.lock().map_err(|e| e.to_string())? =
                    Some(joined.link.key().to_string());
            }
            let token = joined.lease.as_ref().map(|l| l.token.clone());
            if let Some(lease) = joined.lease {
                let mut leases = shared.leases.lock().map_err(|e| e.to_string())?;
                leases.insert(lease.token.clone(), lease);
            }
            let answer = json!({ "name": joined.signed.name, "ticket": joined.signed.ticket,
                "lease": token, "key": joined.link.key().to_string() });
            Ok(super::punch::with_punch(
                answer,
                shared.punch.get().map(Vec::as_slice),
            ))
        }
        GameRequest::Leave { lease } => {
            if let Ok(mut leases) = shared.leases.lock() {
                leases.remove(&lease);
            }
            Ok(Value::Null)
        }
        GameRequest::TelemetryConsent => Ok(json!({ "telemetry": (shared.consent)() })),
        GameRequest::VoiceSettings => voice_settings().map_err(Refusal::from),
        GameRequest::Punch { outside } => {
            if shared.punch.get().is_none() {
                return Err(msg_str!("This server is joined without punching.").into());
            }
            let outside = outside
                .parse()
                .map_err(|_| msg_str!("Could not join the server."))?;
            super::punch::punch(&shared.server_id, outside)?;
            Ok(Value::Null)
        }
        GameRequest::ProfilePrompt => Ok((shared.prompts.prompt)()),
        GameRequest::ProfileAnswer(answer) => {
            (shared.prompts.answer)(&answer)?;
            Ok(Value::Null)
        }
        GameRequest::Offline { reason } => {
            // The game's own words for the player, kept short and on one line.
            let reason: String = reason
                .chars()
                .filter(|c| !c.is_control())
                .take(OFFLINE_REASON_MAX_CHARS)
                .collect();
            if let Ok(mut offline) = shared.offline.lock() {
                *offline = Some(reason.trim().to_owned());
            }
            Ok(Value::Null)
        }
        GameRequest::Telemetry => {
            use super::account::TelemetryRefused;
            // The player turned it off: no token, and the portal is not asked. The game stops
            // for the session and drops what it holds, as when the portal says it is off.
            if !(shared.consent)() {
                return Err(Refusal {
                    error: msg_str!("You turned gameplay telemetry off in the launcher.").into(),
                    code: Some("telemetry_disabled"),
                });
            }
            // Only the server the game was started for; the token names it.
            if shared.server_id.is_empty() {
                return Err(
                    msg_str!("The launcher does not know this server's ROME VI id.").into(),
                );
            }
            match (shared.telemetry)(&shared.server_id) {
                Ok(value) => Ok(value),
                Err(TelemetryRefused::Disabled(error)) => Err(Refusal {
                    error,
                    code: Some("telemetry_disabled"),
                }),
                Err(TelemetryRefused::SignedOut) => {
                    Err(msg_str!("Your sign-in has ended. Sign in again to play online.").into())
                }
                Err(TelemetryRefused::Failed(error)) => Err(error.into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::quic::tests::{Answerer, Fake};
    use super::super::sealed::{Len32, KEY_LEN};
    use super::*;
    use base64::engine::general_purpose::STANDARD_NO_PAD;
    use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305, NONCE_LEN};
    use x25519_dalek::{PublicKey, StaticSecret};

    /// How much longer than one lease ping a test waits for its answer (a slow runner).
    const LEASE_WAIT_SLACK: Duration = Duration::from_secs(10);
    /// How often a test looks for the lease's answers.
    const LEASE_POLL: Duration = Duration::from_millis(50);

    /// A server that speaks `PUBLIC`, `AUTH` and `LAUNCHER` the way romevi-server does, with
    /// its own static sign-in key, over QUIC; every line it is asked is kept.
    struct FakeServer {
        quic: Fake,
        address: SocketAddr,
        key_hex: String,
        asked: Arc<Mutex<Vec<String>>>,
    }

    fn server_cipher(secret: &StaticSecret, theirs: [u8; KEY_LEN], info: &[u8]) -> LessSafeKey {
        // romevi-server: salt = launcher key, then server key.
        let theirs = PublicKey::from(theirs);
        let shared = secret.diffie_hellman(&theirs);
        let mut salt = theirs.as_bytes().to_vec();
        salt.extend_from_slice(PublicKey::from(secret).as_bytes());
        let prk = ring::hkdf::Salt::new(ring::hkdf::HKDF_SHA256, &salt).extract(shared.as_bytes());
        let mut key = [0u8; 32];
        prk.expand(&[info], Len32).unwrap().fill(&mut key).unwrap();
        LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &key).unwrap())
    }

    fn server_open(key: &LessSafeKey, nonce: &str, body: &str) -> Vec<u8> {
        let nonce: [u8; NONCE_LEN] = unhex(nonce).unwrap().try_into().unwrap();
        let mut buffer = unhex(body).unwrap();
        key.open_in_place(
            Nonce::assume_unique_for_key(nonce),
            Aad::empty(),
            &mut buffer,
        )
        .unwrap()
        .to_vec()
    }

    fn server_seal(key: &LessSafeKey, clear: &[u8]) -> (String, String) {
        let nonce = [7u8; 12];
        let mut buffer = clear.to_vec();
        key.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::empty(),
            &mut buffer,
        )
        .unwrap();
        (hex(&nonce), hex(&buffer))
    }

    /// The fake server's answer to one line.
    fn answer(secret: &StaticSecret, public: &str, launcher: bool, line: &str) -> String {
        let fields: Vec<&str> = line.split(' ').collect();
        match fields.as_slice() {
            ["PUBLIC", "1"] => {
                let info = json!({ "name": "Test", "protocol": "17", "mode": "free-roam", "players": 0,
                    "capacity": 8, "password": false, "sign_in": true, "launcher": launcher, "public_key": public });
                format!("SERVER 1 {}", STANDARD_NO_PAD.encode(info.to_string()))
            }
            ["AUTH", "1", theirs, nonce, body] => {
                let theirs: [u8; KEY_LEN] = unhex(theirs).unwrap().try_into().unwrap();
                let key = server_cipher(secret, theirs, AUTH_INFO);
                let ticket = String::from_utf8(server_open(&key, nonce, body)).unwrap();
                if ticket != "portal-ticket" {
                    "ERROR audience".into()
                } else {
                    let (nonce, sealed) = server_seal(&key, b"t1.ab.cd.ef\tAutumn_Leaf\t-");
                    format!("TICKET {nonce} {sealed}")
                }
            }
            ["LAUNCHER", "1", theirs, nonce, body] => {
                let theirs: [u8; KEY_LEN] = unhex(theirs).unwrap().try_into().unwrap();
                let key = server_cipher(secret, theirs, LEASE_INFO);
                let request: Value =
                    serde_json::from_slice(&server_open(&key, nonce, body)).unwrap();
                let reply = match request["op"].as_str() {
                    Some("open") => {
                        assert_eq!(request["ticket"], "t1.ab.cd.ef");
                        assert_eq!(request["features"], json!(["profile-ask"]));
                        json!({ "lease": "l1.lease", "ttl_ms": 8000, "protocol": 17 })
                    }
                    Some("ping") => {
                        json!({ "sequence": request["sequence"], "ttl_ms": 8000,
                            "players": 2, "capacity": 8, "presence": { "state": "Downtown" },
                            "profile_asks": ["0193b7d2-aaaa-7000-8000-000000000001"] })
                    }
                    _ => json!({ "closed": true }),
                };
                let (nonce, sealed) = server_seal(&key, reply.to_string().as_bytes());
                format!("LEASE {nonce} {sealed}")
            }
            _ => "ERROR frame".into(),
        }
    }

    impl FakeServer {
        fn start(launcher: bool) -> Self {
            let secret = StaticSecret::from([5u8; 32]);
            let key_hex = hex(PublicKey::from(&secret).as_bytes());
            let asked = Arc::new(Mutex::new(Vec::new()));
            let answerer: Answerer = {
                let (public, asked) = (key_hex.clone(), asked.clone());
                Arc::new(move |line: &str| {
                    let word = line.split(' ').next().unwrap_or_default().to_owned();
                    asked.lock().unwrap().push(word);
                    Some(answer(&secret, &public, launcher, line))
                })
            };
            let quic = Fake::start(answerer);
            Self {
                address: quic.address,
                quic,
                key_hex,
                asked,
            }
        }

        /// The server key the portal lists for it.
        fn key(&self) -> String {
            self.quic.key.to_string()
        }

        /// The first word of every line it was asked, in order.
        fn asked(&self) -> Vec<String> {
            self.asked.lock().unwrap().clone()
        }
    }

    #[test]
    fn the_key_derivation_matches_the_servers() {
        // Our side (salt: ours, then theirs) and the server's (salt: launcher, then server)
        // arrive at the same key.
        let server = StaticSecret::from([2u8; 32]);
        let server_hex = hex(PublicKey::from(&server).as_bytes());
        let ours =
            Sealed::with_secret(StaticSecret::from([1u8; 32]), &server_hex, AUTH_INFO).unwrap();
        let (nonce, body) = ours.seal(b"hello").unwrap();
        let theirs = server_cipher(&server, ours.ours, AUTH_INFO);
        assert_eq!(server_open(&theirs, &nonce, &body), b"hello");
        // Another purpose, another key.
        let lease =
            Sealed::with_secret(StaticSecret::from([1u8; 32]), &server_hex, LEASE_INFO).unwrap();
        assert!(lease.open(&nonce, &body).is_none());
        assert!(Sealed::new("nothex", AUTH_INFO).is_err());
        assert!(
            Sealed::new(&"00".repeat(32), AUTH_INFO).is_err(),
            "a low-order key gives no secret"
        );
    }

    #[test]
    fn signing_in_and_holding_a_lease_on_one_connection() {
        let server = FakeServer::start(true);
        let link =
            Link::connect(server.address, Trust::Key(server.quic.key), CONNECT_TIMEOUT).unwrap();
        let info = server_info(&link).unwrap();
        assert_eq!(
            (info.name.as_str(), info.sign_in, info.launcher),
            ("Test", true, true)
        );
        assert_eq!(info.public_key.as_deref(), Some(server.key_hex.as_str()));
        let signed = sign_in(&link, &server.key_hex, "portal-ticket").unwrap();
        assert_eq!(
            signed,
            SignedIn {
                ticket: "t1.ab.cd.ef".into(),
                name: "Autumn_Leaf".into(),
            }
        );
        assert!(sign_in(&link, &server.key_hex, "someone-elses")
            .unwrap_err()
            .contains("could not check"));
        let heard = Arc::new(Mutex::new(Vec::new()));
        let lease = {
            let heard = heard.clone();
            Lease::open(
                &link,
                &server.key_hex,
                &signed.ticket,
                Box::new(move |reply| heard.lock().unwrap().push(reply.cloned())),
            )
            .unwrap()
        };
        drop(link);
        assert_eq!(lease.token, "l1.lease");
        // Wait for the first ping's answer; a slow runner may take longer than one interval.
        let until = std::time::Instant::now() + LEASE_PING + LEASE_WAIT_SLACK;
        while heard.lock().unwrap().len() < 2 && std::time::Instant::now() < until {
            std::thread::sleep(LEASE_POLL);
        }
        assert!(!lease.lost(), "the lease was renewed");
        drop(lease);
        // The open answer, a ping's answer with the server's presence, then the end.
        let heard = heard.lock().unwrap();
        assert_eq!(heard.len(), 3, "{heard:?}");
        assert_eq!(heard[0].as_ref().unwrap()["lease"], "l1.lease");
        let ping = heard[1].as_ref().unwrap();
        assert_eq!(
            (ping["players"].as_u64(), ping["capacity"].as_u64()),
            (Some(2), Some(8))
        );
        assert_eq!(ping["presence"]["state"], "Downtown");
        // The profile request the player is asked about, for the prompts (profiles.rs).
        assert_eq!(
            ping["profile_asks"],
            json!(["0193b7d2-aaaa-7000-8000-000000000001"])
        );
        assert!(heard[2].is_none());
        // Everything went over the one connection: PUBLIC, two AUTHs, then the lease's stream.
        assert_eq!(server.quic.connections(), 1);
        assert_eq!(server.quic.streams(), 4);
    }

    #[test]
    fn a_lease_is_lost_when_the_server_goes() {
        let server = FakeServer::start(true);
        let fake = portal(vec![Some(server.key())], None);
        let joined = join_with(
            server.address,
            SERVER_ID,
            Some(&server.key()),
            None,
            &fake.portal,
            quiet(),
        )
        .unwrap();
        let lease = joined.lease.unwrap();
        assert!(!lease.lost());
        // The server stops (it closes every connection).
        drop(server);
        let until = std::time::Instant::now() + LEASE_PING + LEASE_WAIT_SLACK;
        while !lease.lost() && std::time::Instant::now() < until {
            std::thread::sleep(LEASE_POLL);
        }
        assert!(lease.lost());
    }

    /// A portal that answers join tickets naming `keys` in turn (the last one again after), and
    /// lists `page` as the server's key.
    struct FakePortal {
        portal: Portal,
        tickets: Arc<Mutex<Vec<(String, String)>>>,
        pages: Arc<Mutex<usize>>,
    }

    fn portal(keys: Vec<Option<String>>, page: Option<String>) -> FakePortal {
        let tickets = Arc::new(Mutex::new(Vec::new()));
        let pages = Arc::new(Mutex::new(0));
        let keys = Mutex::new(keys);
        let portal = Portal {
            ticket: Box::new({
                let tickets = tickets.clone();
                move |audience, server| {
                    tickets
                        .lock()
                        .unwrap()
                        .push((audience.to_owned(), server.to_owned()));
                    let mut keys = keys.lock().unwrap();
                    let key = if keys.len() > 1 {
                        keys.remove(0)
                    } else {
                        keys[0].clone()
                    };
                    Ok(super::super::account::JoinTicket {
                        ticket: "portal-ticket".into(),
                        key,
                    })
                }
            }),
            key: Box::new({
                let pages = pages.clone();
                move |id| {
                    assert_eq!(id, SERVER_ID);
                    *pages.lock().unwrap() += 1;
                    page.clone()
                }
            }),
            connect: Portal::launchers().connect,
        };
        FakePortal {
            portal,
            tickets,
            pages,
        }
    }

    fn quiet() -> Heard {
        Box::new(|_| {})
    }

    /// Another key than `key`.
    fn other_than(key: &str) -> String {
        let mut other = Key::parse(key).unwrap().to_string();
        let flipped = if other.starts_with('0') { "1" } else { "0" };
        other.replace_range(0..1, flipped);
        other
    }

    #[test]
    fn a_listed_server_is_joined_with_its_key_on_one_connection() {
        let server = FakeServer::start(true);
        let fake = portal(vec![Some(server.key())], None);
        let joined = join_with(
            server.address,
            SERVER_ID,
            Some(&server.key()),
            None,
            &fake.portal,
            quiet(),
        )
        .unwrap();
        assert_eq!(joined.link.key().to_string(), server.key());
        assert_eq!(joined.signed.name, "Autumn_Leaf");
        assert_eq!(joined.lease.as_ref().unwrap().token, "l1.lease");
        assert_eq!(server.asked()[..3], ["PUBLIC", "AUTH", "LAUNCHER"]);
        assert_eq!(server.quic.connections(), 1);
        // The portal heard the sign-in key and which listed server.
        assert_eq!(
            *fake.tickets.lock().unwrap(),
            [(server.key_hex.clone(), SERVER_ID.to_owned())]
        );
        assert_eq!(*fake.pages.lock().unwrap(), 0);
    }

    #[test]
    fn another_protocol_is_refused_before_the_portal_is_asked() {
        // The fake server speaks protocol 17.
        let server = FakeServer::start(true);
        let fake = portal(vec![Some(server.key())], None);
        let key = server.key();
        let error = join_with(
            server.address,
            SERVER_ID,
            Some(&key),
            Some("25"),
            &fake.portal,
            quiet(),
        )
        .err()
        .unwrap();
        assert!(
            error.starts_with("This server runs an older version"),
            "{error}"
        );
        assert!(fake.tickets.lock().unwrap().is_empty(), "no ticket asked");
        assert_eq!(server.asked(), ["PUBLIC"]);
        let joined = join_with(
            server.address,
            SERVER_ID,
            Some(&key),
            Some("17"),
            &fake.portal,
            quiet(),
        )
        .unwrap();
        assert_eq!(joined.protocol, "17");
    }

    #[test]
    fn a_join_the_portal_cannot_ticket_is_refused_with_its_code() {
        let link = GameLink::start_with(
            "127.0.0.1:46060",
            SERVER_ID,
            None,
            Box::new(|_, _, _, protocol| {
                assert_eq!(protocol, Some("25"), "the game's protocol reaches the join");
                Err(super::super::preflight::portal_down("connection refused"))
            }),
            Box::new(|_| panic!("no telemetry asked for")),
            Box::new(|| true),
            no_prompts(),
        )
        .unwrap();
        let join = json!({ "op": "join", "address": "127.0.0.1:46060", "protocol": "25" });
        let got = game_request(&link, 1, join);
        assert_eq!(got["ok"], false, "{got}");
        assert_eq!(got["code"], "portal_unreachable", "{got}");
        assert!(got["error"]
            .as_str()
            .unwrap()
            .contains("no server can be joined"));
    }

    #[test]
    fn a_wrong_key_is_refused_before_public_and_the_page_is_read_once_more() {
        let server = FakeServer::start(false);
        let stale = other_than(&server.key());
        // The page now lists the server's new key: joined with it.
        let fake = portal(vec![Some(server.key())], Some(server.key()));
        let joined = join_with(
            server.address,
            SERVER_ID,
            Some(&stale),
            None,
            &fake.portal,
            quiet(),
        )
        .unwrap();
        assert_eq!(joined.link.key().to_string(), server.key());
        assert!(joined.lease.is_none(), "this server wants no lease");
        assert_eq!(*fake.pages.lock().unwrap(), 1);
        assert_eq!(server.asked(), ["PUBLIC", "AUTH"]);

        // The page still lists the wrong key: nothing is asked of the server, and the player
        // hears why.
        let server = FakeServer::start(false);
        let stale = other_than(&server.key());
        let fake = portal(vec![Some(server.key())], Some(stale.clone()));
        let error = join_with(
            server.address,
            SERVER_ID,
            Some(&stale),
            None,
            &fake.portal,
            quiet(),
        )
        .err()
        .unwrap();
        assert!(error.contains("identity does not match"), "{error}");
        assert_eq!(*fake.pages.lock().unwrap(), 1, "read once only");
        assert_eq!(
            server.quic.streams(),
            0,
            "no PUBLIC on a refused connection"
        );
        assert!(fake.tickets.lock().unwrap().is_empty());
    }

    #[test]
    fn another_key_in_the_join_answer_starts_again_once_with_it() {
        // The join answer names another key than the connection's, every time: one fresh start
        // with it (refused at the handshake, the page read, the server's own key again), then
        // the identity message, and the server never signs the player in.
        let server = FakeServer::start(true);
        let other = other_than(&server.key());
        let fake = portal(vec![Some(other)], Some(server.key()));
        let error = join_with(
            server.address,
            SERVER_ID,
            Some(&server.key()),
            None,
            &fake.portal,
            quiet(),
        )
        .err()
        .unwrap();
        assert!(error.contains("identity does not match"), "{error}");
        assert_eq!(fake.tickets.lock().unwrap().len(), 2);
        assert!(!server.asked().iter().any(|word| word == "AUTH"));

        // Named once (the server was reinstalled between the list and the join), then its own:
        // joined after the fresh start.
        let server = FakeServer::start(true);
        let other = other_than(&server.key());
        let fake = portal(vec![Some(other), Some(server.key())], Some(server.key()));
        let joined = join_with(
            server.address,
            SERVER_ID,
            Some(&server.key()),
            None,
            &fake.portal,
            quiet(),
        )
        .unwrap();
        assert_eq!(joined.link.key().to_string(), server.key());
    }

    #[test]
    fn a_server_on_this_pc_is_joined_with_the_key_it_shows() {
        let server = FakeServer::start(true);
        // No portal id: the portal names no key, and loopback trust is enough.
        let fake = portal(vec![None], None);
        let joined = join_with(server.address, "", None, None, &fake.portal, quiet()).unwrap();
        assert_eq!(joined.link.key().to_string(), server.key());
        assert_eq!(
            *fake.tickets.lock().unwrap(),
            [(server.key_hex.clone(), String::new())]
        );
        // One that names a portal id the portal knows by another key is not that server.
        let fake = portal(vec![Some(other_than(&server.key()))], None);
        let error = join_with(server.address, SERVER_ID, None, None, &fake.portal, quiet())
            .err()
            .unwrap();
        assert!(error.contains("identity does not match"), "{error}");
    }

    #[test]
    fn a_server_elsewhere_without_a_key_is_never_contacted() {
        let fake = portal(vec![None], None);
        let address = SocketAddr::from(([203, 0, 113, 9], 46060));
        let started = std::time::Instant::now();
        let error = join_with(address, SERVER_ID, None, None, &fake.portal, quiet())
            .err()
            .unwrap();
        assert!(error.contains("older ROME VI server program"), "{error}");
        /// An old server is told at once, well within this.
        const QUICK: Duration = Duration::from_secs(1);
        assert!(started.elapsed() < QUICK);
        // A key the portal sent that is not one.
        let error = join_with(address, SERVER_ID, Some("abc"), None, &fake.portal, quiet())
            .err()
            .unwrap();
        assert!(error.contains("identity does not match"), "{error}");
        assert!(fake.tickets.lock().unwrap().is_empty());
    }

    /// The game's side of the pipe, as romevi-client's launcher.rs speaks it.
    fn game_line(endpoint: &str, line: &str) -> String {
        let mut stream = crate::platform::LocalListener::connect(endpoint).unwrap();
        stream.write_all(format!("{line}\n").as_bytes()).unwrap();
        let mut reader = BufReader::new(stream);
        read_game_line(&mut reader).unwrap_or_default()
    }

    const SERVER_ID: &str = "0193b7d2-4c1e-7a00-8f00-00000000beef";

    /// Prompts for a test that asks for none.
    fn no_prompts() -> Prompts {
        Prompts {
            prompt: Box::new(|| panic!("no prompt asked for")),
            answer: Box::new(|_| panic!("no answer given")),
        }
    }

    #[test]
    fn the_game_shows_the_prompt_and_answers_it_on_its_pipe() {
        use super::super::profiles::Answer;
        let open = Arc::new(Mutex::new(true));
        let answers = Arc::new(Mutex::new(Vec::new()));
        let link = {
            let (open, answers) = (open.clone(), answers.clone());
            let open_too = open.clone();
            GameLink::start_with(
                "127.0.0.1:46060",
                SERVER_ID,
                None,
                Box::new(|_, _, _, _| panic!("no join asked for")),
                Box::new(|_| panic!("no token asked for")),
                Box::new(|| true),
                Prompts {
                    prompt: Box::new(move || {
                        if *open.lock().unwrap() {
                            json!({ "prompt": { "id": "0193b7d2-aaaa-7000-8000-000000000001",
                                "server": "Vice Roleplay", "fields": ["nickname"], "expires_in": 90,
                                "text": { "title": "Share your ROME VI profile?" }, "rtl": false } })
                        } else {
                            json!({ "prompt": null })
                        }
                    }),
                    answer: Box::new(move |answer: &Answer| {
                        answers.lock().unwrap().push(answer.clone());
                        *open_too.lock().unwrap() = false;
                        Ok(())
                    }),
                },
            )
            .unwrap()
        };
        let got = game_request(&link, 1, json!({ "op": "profile-prompt" }));
        assert_eq!(got["ok"], true, "{got}");
        assert_eq!(got["value"]["prompt"]["server"], "Vice Roleplay");
        // The player answers in the game: the launcher takes it, and the prompt is gone.
        let got = game_request(
            &link,
            2,
            json!({ "op": "profile-answer", "id": "0193b7d2-aaaa-7000-8000-000000000001",
                "share": ["nickname"], "never_ask": false, "dismiss": false }),
        );
        assert_eq!(got, json!({ "ok": true, "value": null }));
        assert_eq!(
            *answers.lock().unwrap(),
            [Answer {
                id: "0193b7d2-aaaa-7000-8000-000000000001".into(),
                share: vec!["nickname".into()],
                never_ask: false,
                dismiss: false,
            }]
        );
        let got = game_request(&link, 3, json!({ "op": "profile-prompt" }));
        assert_eq!(got, json!({ "ok": true, "value": { "prompt": null } }));
        // An answer the portal did not take is the game's to hear.
        drop(link);
        let link = GameLink::start_with(
            "127.0.0.1:46060",
            SERVER_ID,
            None,
            Box::new(|_, _, _, _| panic!("no join asked for")),
            Box::new(|_| panic!("no token asked for")),
            Box::new(|| true),
            Prompts {
                prompt: Box::new(|| json!({ "prompt": null })),
                answer: Box::new(|_| Err("Could not reach the ROME VI portal.".into())),
            },
        )
        .unwrap();
        let got = game_request(
            &link,
            1,
            json!({ "op": "profile-answer", "id": "ab-1", "dismiss": true }),
        );
        assert_eq!(
            got,
            json!({ "ok": false, "error": "Could not reach the ROME VI portal." })
        );
    }

    /// The game's signed request `n` on `link`'s pipe, and the launcher's checked answer.
    fn game_request(link: &GameLink, counter: u64, value: Value) -> Value {
        let env: BTreeMap<_, _> = link.env().into_iter().collect();
        let key = ring::hmac::Key::new(
            ring::hmac::HMAC_SHA256,
            &unhex(&env["ROMEVI_LAUNCHER_SECRET"]).unwrap(),
        );
        let payload = URL_SAFE_NO_PAD.encode(value.to_string());
        let proof = mac(&key, &format!("request:{counter}:cc:{payload}"));
        let line = game_line(
            &env["ROMEVI_LAUNCHER_PIPE"],
            &format!("REQUEST {counter} cc {proof} {payload}"),
        );
        let fields: Vec<&str> = line.split(' ').collect();
        assert_eq!(fields[0], "RESPONSE", "{line}");
        assert!(verify(
            &key,
            &format!("response:{counter}:cc:{}", fields[2]),
            fields[3]
        ));
        serde_json::from_slice::<Value>(&URL_SAFE_NO_PAD.decode(fields[2]).unwrap()).unwrap()
    }

    #[test]
    fn a_single_player_link_is_the_session_alone_and_joins_nothing() {
        let link = GameLink::single_player().unwrap();
        let env: BTreeMap<_, _> = link.session_env().into_iter().collect();
        // Only the pipe and its secret: no server, no telemetry choice.
        assert_eq!(
            env.keys().copied().collect::<Vec<_>>(),
            ["ROMEVI_LAUNCHER_PIPE", "ROMEVI_LAUNCHER_SECRET"]
        );
        let key = ring::hmac::Key::new(
            ring::hmac::HMAC_SHA256,
            &unhex(&env["ROMEVI_LAUNCHER_SECRET"]).unwrap(),
        );
        // The launcher answers on it while the game runs.
        let proof = mac(&key, "game:1:aa");
        assert_eq!(
            game_line(&env["ROMEVI_LAUNCHER_PIPE"], &format!("PING 1 aa {proof}")),
            format!("OK 1 {}", mac(&key, "launcher:1:aa"))
        );
        // No server, whatever the game names; no telemetry.
        for (counter, address) in [(1, ""), (2, "127.0.0.1:30120")] {
            let got = game_request(&link, counter, json!({ "op": "join", "address": address }));
            assert_eq!(got["ok"], false, "{got}");
        }
        let got = game_request(&link, 3, json!({ "op": "telemetry" }));
        assert_eq!(got["code"], "telemetry_disabled", "{got}");
        let got = game_request(&link, 4, json!({ "op": "telemetry-consent" }));
        assert_eq!(got, json!({ "ok": true, "value": { "telemetry": false } }));
    }

    #[test]
    fn the_game_pipe_hands_out_telemetry_tokens_for_its_server() {
        use super::super::account::TelemetryRefused;
        let asked = Arc::new(Mutex::new(Vec::new()));
        // The portal's answers, in turn.
        let answers = Arc::new(Mutex::new(vec![
            Ok(json!({ "token": "tt.1", "expires_in": 3600,
                "url": "https://api.romevi.net/api/v1/telemetry/batches" })),
            Err(TelemetryRefused::Disabled(
                "telemetry is turned off on this portal".into(),
            )),
            Err(TelemetryRefused::SignedOut),
            Err(TelemetryRefused::Failed("no server has this id".into())),
        ]));
        let link = {
            let (asked, answers) = (asked.clone(), answers.clone());
            GameLink::start_with(
                "127.0.0.1:46060",
                SERVER_ID,
                None,
                Box::new(|_, _, _, _| panic!("no join asked for")),
                Box::new(move |server| {
                    asked.lock().unwrap().push(server.to_owned());
                    answers.lock().unwrap().remove(0)
                }),
                Box::new(|| true),
                no_prompts(),
            )
            .unwrap()
        };

        // The token, as the portal gave it.
        let got = game_request(&link, 1, json!({ "op": "telemetry" }));
        assert_eq!(
            got,
            json!({ "ok": true, "value": { "token": "tt.1", "expires_in": 3600,
                "url": "https://api.romevi.net/api/v1/telemetry/batches" } })
        );
        // Telemetry turned off on the portal: the one answer with a code.
        let got = game_request(&link, 2, json!({ "op": "telemetry" }));
        assert_eq!(
            got,
            json!({ "ok": false, "error": "telemetry is turned off on this portal",
                "code": "telemetry_disabled" })
        );
        // The sign-in ended, or anything else: an error without a code.
        let got = game_request(&link, 3, json!({ "op": "telemetry", "extra": 1 }));
        assert_eq!(got["ok"], false, "{got}");
        assert!(got["error"].as_str().unwrap().contains("sign-in has ended"));
        assert!(got.get("code").is_none(), "{got}");
        let got = game_request(&link, 4, json!({ "op": "telemetry" }));
        assert_eq!(
            got,
            json!({ "ok": false, "error": "no server has this id" })
        );
        // Always for the server the game was started for.
        assert_eq!(*asked.lock().unwrap(), vec![SERVER_ID; 4]);
        drop(link);

        // A game started without the server's id gets no token, and the portal is not asked.
        let link = GameLink::start_with(
            "127.0.0.1:46060",
            "",
            None,
            Box::new(|_, _, _, _| panic!("no join asked for")),
            Box::new(|_| panic!("the portal must not be asked")),
            Box::new(|| true),
            no_prompts(),
        )
        .unwrap();
        let got = game_request(&link, 1, json!({ "op": "telemetry" }));
        assert_eq!(got["ok"], false, "{got}");
        assert!(got.get("code").is_none(), "{got}");
    }

    #[test]
    fn the_game_says_why_it_left_the_server() {
        let link = GameLink::start_with(
            "127.0.0.1:46060",
            SERVER_ID,
            None,
            Box::new(|_, _, _, _| panic!("no join asked for")),
            Box::new(|_| panic!("no token asked for")),
            Box::new(|| true),
            no_prompts(),
        )
        .unwrap();
        assert_eq!(link.offline_reason(), None);
        // The game's last request carries the highest number there is.
        let got = game_request(
            &link,
            u64::MAX,
            json!({ "op": "offline", "reason": "Could not reach the server at 203.0.113.9:46060\n(timed out)." }),
        );
        assert_eq!(got, json!({ "ok": true, "value": null }));
        assert_eq!(
            link.offline_reason().as_deref(),
            Some("Could not reach the server at 203.0.113.9:46060(timed out).")
        );
    }

    #[test]
    fn the_players_choice_reaches_the_game_and_off_no_token_is_given() {
        // The player's switch in Settings › Privacy, turned while the game plays.
        let allowed = Arc::new(AtomicBool::new(true));
        let asked = Arc::new(AtomicU64::new(0));
        let link = {
            let (allowed, asked) = (allowed.clone(), asked.clone());
            GameLink::start_with(
                "127.0.0.1:46060",
                SERVER_ID,
                None,
                Box::new(|_, _, _, _| panic!("no join asked for")),
                Box::new(move |_| {
                    asked.fetch_add(1, Ordering::AcqRel);
                    Ok(json!({ "token": "tt.1", "expires_in": 3600,
                        "url": "https://api.romevi.net/api/v1/telemetry/batches" }))
                }),
                Box::new(move || allowed.load(Ordering::Acquire)),
                no_prompts(),
            )
            .unwrap()
        };
        // On: the game starts with it on, hears it is on, and gets its token.
        let env: BTreeMap<_, _> = link.env().into_iter().collect();
        assert_eq!(env["ROMEVI_TELEMETRY"], "1");
        let got = game_request(&link, 1, json!({ "op": "telemetry-consent" }));
        assert_eq!(got, json!({ "ok": true, "value": { "telemetry": true } }));
        let got = game_request(&link, 2, json!({ "op": "telemetry" }));
        assert_eq!(got["ok"], true, "{got}");
        assert_eq!(asked.load(Ordering::Acquire), 1);

        // Turned off while playing: the game hears it at its next question, and a token request
        // is refused as the portal's own "off" is, without asking the portal.
        allowed.store(false, Ordering::Release);
        let got = game_request(&link, 3, json!({ "op": "telemetry-consent" }));
        assert_eq!(got, json!({ "ok": true, "value": { "telemetry": false } }));
        let got = game_request(&link, 4, json!({ "op": "telemetry" }));
        assert_eq!(got["ok"], false, "{got}");
        assert_eq!(got["code"], "telemetry_disabled", "{got}");
        assert!(got["error"]
            .as_str()
            .unwrap()
            .contains("turned gameplay telemetry off"));
        assert_eq!(
            asked.load(Ordering::Acquire),
            1,
            "the portal must not be asked"
        );
        // A game started now starts with it off.
        let env: BTreeMap<_, _> = link.env().into_iter().collect();
        assert_eq!(env["ROMEVI_TELEMETRY"], "0");

        // And on again.
        allowed.store(true, Ordering::Release);
        let got = game_request(&link, 5, json!({ "op": "telemetry-consent" }));
        assert_eq!(got, json!({ "ok": true, "value": { "telemetry": true } }));
    }

    #[test]
    fn the_game_reads_the_voice_settings_on_its_pipe_and_follows_a_change() {
        let link = GameLink::single_player().unwrap();
        set_voice(
            json!({ "enabled": true, "mode": "push", "keyName": "N" }),
            true,
        );
        let got = game_request(&link, 1, json!({ "op": "voice-settings" }));
        assert_eq!(got["ok"], true, "{got}");
        assert_eq!(got["value"]["mode"], "push");
        assert_eq!(got["value"]["keyName"], "N");
        // Changed while playing: the next question gets the change, and a game started now
        // starts without voice.
        set_voice(json!({ "enabled": false, "volume": 40 }), false);
        let got = game_request(&link, 2, json!({ "op": "voice-settings" }));
        assert_eq!(got["value"]["enabled"], false, "{got}");
        assert_eq!(got["value"]["volume"], 40, "{got}");
        let env: BTreeMap<_, _> = link.env().into_iter().collect();
        assert_eq!(env["ROMEVI_PROXIMITY_VOICE"], "0");
        set_voice(json!({ "enabled": true }), true);
    }

    #[test]
    fn the_game_pipe_answers_pings_and_joins_only_its_server() {
        let server = FakeServer::start(true);
        let address = server.address.to_string();
        let server_key = server.key();
        let pinned = Arc::new(Mutex::new(Vec::new()));
        let link = GameLink::start_with(
            &address,
            SERVER_ID,
            Some(&server_key),
            Box::new({
                let (server_key, pinned) = (server_key.clone(), pinned.clone());
                move |addr, server_id, key, protocol| {
                    assert_eq!(server_id, SERVER_ID, "the portal hears which listed server");
                    pinned.lock().unwrap().push(key.map(str::to_owned));
                    // The real join with a fake portal; the shared Discord state stays out of
                    // this test.
                    let fake = portal(vec![Some(server_key.clone())], None);
                    join_with(addr, server_id, key, protocol, &fake.portal, quiet())
                }
            }),
            Box::new(|_| panic!("no telemetry asked for")),
            Box::new(|| true),
            no_prompts(),
        )
        .unwrap();
        let env: BTreeMap<_, _> = link.env().into_iter().collect();
        assert_eq!(env["ROMEVI_SERVER"], address);
        let endpoint = env["ROMEVI_LAUNCHER_PIPE"].clone();
        assert!(endpoint.starts_with(r"\\.\pipe\romevi-") || endpoint.starts_with("/tmp/romevi-"));
        let mut secret = [0u8; 32];
        secret.copy_from_slice(&unhex(&env["ROMEVI_LAUNCHER_SECRET"]).unwrap());
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &secret);

        // Presence.
        let proof = mac(&key, "game:1:aa");
        assert_eq!(
            game_line(&endpoint, &format!("PING 1 aa {proof}")),
            format!("OK 1 {}", mac(&key, "launcher:1:aa"))
        );
        assert_eq!(
            game_line(&endpoint, "PING 1 aa 00"),
            "",
            "a wrong proof gets no answer"
        );

        // A join request for its server.
        let request = |counter: u64, value: Value| {
            let payload = URL_SAFE_NO_PAD.encode(value.to_string());
            let proof = mac(&key, &format!("request:{counter}:bb:{payload}"));
            let line = game_line(
                &endpoint,
                &format!("REQUEST {counter} bb {proof} {payload}"),
            );
            let fields: Vec<&str> = line.split(' ').collect();
            assert_eq!(fields[0], "RESPONSE", "{line}");
            assert!(verify(
                &key,
                &format!("response:{counter}:bb:{}", fields[2]),
                fields[3]
            ));
            serde_json::from_slice::<Value>(&URL_SAFE_NO_PAD.decode(fields[2]).unwrap()).unwrap()
        };
        let joined = request(
            1,
            json!({ "op": "join", "address": address, "role": "guest" }),
        );
        assert_eq!(joined["ok"], true, "{joined}");
        // The game hears the server's key, and connects with it pinned.
        assert_eq!(
            joined["value"],
            json!({ "name": "Autumn_Leaf", "ticket": "t1.ab.cd.ef", "lease": "l1.lease",
                "key": server_key })
        );
        assert_eq!(*pinned.lock().unwrap(), [Some(server_key.clone())]);
        let other = request(
            2,
            json!({ "op": "join", "address": "203.0.113.9:46060", "role": "guest" }),
        );
        assert_eq!(other["ok"], false);
        let left = request(3, json!({ "op": "leave", "lease": "l1.lease" }));
        assert_eq!(left["ok"], true);
        assert!(link.shared.leases.lock().unwrap().is_empty());
        // A replayed request is not answered.
        let payload = URL_SAFE_NO_PAD.encode(json!({ "op": "leave", "lease": "x" }).to_string());
        let proof = mac(&key, &format!("request:3:bb:{payload}"));
        assert_eq!(
            game_line(&endpoint, &format!("REQUEST 3 bb {proof} {payload}")),
            ""
        );
        drop(link);
    }

    /// Against a real protocol 17 romevi-server (`cargo test -- --ignored`): `ROMEVI_E2E_SERVER`
    /// (host:port), `ROMEVI_E2E_KEY` (its server key; unset for one on this PC, looked at with
    /// loopback trust), `ROMEVI_E2E_TICKET` (a portal join ticket for it) and `ROMEVI_E2E_OTHER`
    /// (one for another server).
    #[test]
    #[ignore]
    fn against_a_real_server() {
        let address = resolve(&std::env::var("ROMEVI_E2E_SERVER").unwrap()).unwrap();
        let trust = match std::env::var("ROMEVI_E2E_KEY") {
            Ok(key) => Trust::Key(Key::parse(&key).unwrap()),
            Err(_) => Trust::Loopback,
        };
        let link = Link::connect(address, trust, CONNECT_TIMEOUT).unwrap();
        let info = server_info(&link).unwrap();
        assert!(info.sign_in && info.launcher, "{info:?}");
        let key = info.public_key.unwrap();
        let other = std::env::var("ROMEVI_E2E_OTHER").unwrap();
        assert!(sign_in(&link, &key, &other)
            .unwrap_err()
            .contains("could not check"));
        let ticket = std::env::var("ROMEVI_E2E_TICKET").unwrap();
        let signed = sign_in(&link, &key, &ticket).unwrap();
        assert_eq!(signed.name, "E2E_Player");
        assert!(
            sign_in(&link, &key, &ticket)
                .unwrap_err()
                .contains("already used"),
            "a ticket is taken once"
        );
        let lease = Lease::open(&link, &key, &signed.ticket, Box::new(|_| {})).unwrap();
        /// Long enough for the lease to ping the server twice.
        const LEASE_KEPT_FOR: Duration = Duration::from_secs(5);
        std::thread::sleep(LEASE_KEPT_FOR);
        assert!(!lease.lost());
        // The game's join on a connection of its own, with the server's ticket and the lease.
        let game = Link::connect(address, Trust::Key(link.key()), CONNECT_TIMEOUT).unwrap();
        let joined = game
            .open(TIMEOUT)
            .unwrap()
            .exchange(&format!(
                "JOIN 17 guest Someone - {} {}",
                signed.ticket, lease.token
            ))
            .unwrap();
        assert!(joined.starts_with("JOINED "), "{joined}");
        drop(game);
        drop(lease);
    }
}
