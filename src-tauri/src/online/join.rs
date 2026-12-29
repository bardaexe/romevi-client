// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Playing on a ROME VI server: what the launcher does so the game can join.
//!
//! The game only ever starts into a server, and needs the launcher open while it plays. The
//! launcher starts it with the server's address and a private pipe back to itself
//! ([`GameLink::env`]); when the game asks to join, the launcher joins for it ([`join`],
//! [`super::sign_in`]: the portal's ticket, the server's sign-in and its lease) and hands the
//! game what it needs.
//!
//! The game's pipe (`romevi-client` `launcher.rs` in the server repository): every line carries
//! HMAC-SHA256 under a secret only the launcher and the game hold, and counters only go up. Its
//! requests are `join` (answered `{name, ticket, lease, key}`, `key` the server's 64 hex digits),
//! `leave` and `telemetry`: a telemetry token from the portal for the
//! signed-in player on the server the game was started for ([`super::account::telemetry_token`];
//! romevi-portal `docs/telemetry.md`). The launcher never sees the telemetry itself.
//!
//! Gameplay telemetry is part of playing on servers: the player accepts the notice on it before
//! the first join ([`set_telemetry_notice`]), and the server tells the game when its own is off.
//! What the launcher says reaches the game twice: as `ROMEVI_TELEMETRY` (`1` or `0`) when it
//! starts, and live through `telemetry-consent` (`{"telemetry": bool}`), which the game asks every
//! few seconds and before each batch. It is no without an accepted notice and in Developer mode
//! ([`set_developer_mode`]), which applies at once while playing. The launcher then also refuses
//! every `telemetry` request with `telemetry_disabled`, without asking the portal: the game gets
//! no token, and nothing it recorded can be sent.
//!
//! Voice ([`set_voice`]): `ROMEVI_PROXIMITY_VOICE` at start, `voice-settings` every second.
//!
//! Switching servers ([`super::switch`]): an online game asks `switch` about once a second and
//! tells how far a switch got with `switch-state`. The server the link joins is its [`Target`],
//! which a queued switch replaces ([`LinkControl::queue_switch`]). What each request is answered
//! is in [`requests`].

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde_json::{json, Value};

use super::connection::{self, Connection};
use super::goodbye::{Ended, Why, ENDED_WITHIN};
use super::quic::FRAME_LIMIT;
use super::switch::{GameSays, Pending, SwitchTo, Switching, Target, Way};
use requests::{handle, GameRequest};

/// Random bytes in the secret the game signs its link with.
const LINK_SECRET_BYTES: usize = 32;
/// How long the game link waits before it listens again after a failed accept.
const ACCEPT_RETRY: Duration = Duration::from_millis(50);
/// The loudest music volume the game reports.
const MUSIC_VOLUME_MAX: u8 = 100;

use super::choices::{gameplay_telemetry, voice_enabled};
pub(crate) use super::choices::{set_developer_mode, set_telemetry_notice, set_voice};

pub(crate) use super::server_info::{look_local, resolve, ServerInfo};

pub(crate) use super::sign_in::*;

// ---- The game's pipe -----------------------------------------------------------------------

type Mac = ring::hmac::Key;
/// How a link joins a server, with its portal id, the key pinned, the game's protocol and the
/// STUN servers when it punches through the server's router ([`join`]; tests replace the
/// network).
pub(super) type Joiner = Box<
    dyn Fn(
            SocketAddr,
            &str,
            Option<&str>,
            Option<&str>,
            Option<&[String]>,
        ) -> Result<Joined, String>
        + Send
        + Sync,
>;
/// How a link gets a telemetry token for a server's portal id
/// ([`super::account::telemetry_token`]; tests replace the portal).
pub(super) type Teller =
    Box<dyn Fn(&str) -> Result<Value, super::account::TelemetryRefused> + Send + Sync>;
/// Whether the game may record gameplay telemetry now ([`gameplay_telemetry`]; tests replace it).
pub(super) type Consent = Box<dyn Fn() -> bool + Send + Sync>;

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

pub(super) struct LinkShared {
    key: Mac,
    /// The server the game may join now: the one it was started for, or the one a switch named.
    pub target: Mutex<Target>,
    /// The server the game plays on: a switch moves it only once the game left the old one.
    on: Mutex<Target>,
    /// The visit there, by the server's key and the visit's number ([`super::permissions`]).
    visit: Mutex<Option<(String, u64)>>,
    /// The keys of the servers this run of the game was on.
    been_on: Mutex<BTreeSet<String>>,
    /// A switch queued for the game, and what the game said it can do ([`super::switch`]).
    pub switching: Mutex<Switching>,
    stop: AtomicBool,
    last_request: AtomicU64,
    pub leases: Mutex<BTreeMap<String, Lease>>,
    /// The lease of the start, until the game joins.
    starting: Mutex<Option<Lease>>,
    /// How the game's process ended.
    ended: Ended,
    /// Why the game left the server, when it said so before closing.
    pub offline: Mutex<Option<String>>,
    /// Joins the game asks for; tests replace the network.
    pub join: Joiner,
    /// Telemetry tokens the game asks for; tests replace the portal.
    pub telemetry: Teller,
    /// The player's choice, read at each request; tests replace the setting.
    pub consent: Consent,
    /// How far the game got on its pipe, for the launcher's start record.
    pub reached: Arc<super::link_progress::Reached>,
}

impl LinkShared {
    /// The server the game may join now.
    pub(super) fn target(&self) -> Target {
        self.target.lock().map(|t| t.clone()).unwrap_or_default()
    }

    /// The server the game plays on, which its requests that name none are about.
    fn playing(&self) -> Target {
        self.on.lock().map(|on| on.clone()).unwrap_or_default()
    }

    /// Whether the game may record gameplay telemetry now: only on a server, and with the player's
    /// word ([`Self::consent`]).
    fn records(&self) -> bool {
        !self.playing().server.is_empty() && (self.consent)()
    }

    /// Whether any lease the game holds was lost (the server stopped answering or banned).
    fn lease_lost(&self) -> bool {
        self.leases
            .lock()
            .map(|leases| leases.values().any(|lease| lease.asked && lease.lost()))
            .unwrap_or(true)
    }

    /// How the game is connected to its server now; none while it plays on no server.
    pub(super) fn connection(&self) -> Option<Connection> {
        if self.playing().server.is_empty() {
            return None;
        }
        let (joined, lost) = (
            self.reached.joined.load(Ordering::Acquire),
            self.lease_lost(),
        );
        let switching = self.switching.lock().unwrap_or_else(|e| e.into_inner());
        let said = switching.game.as_ref().zip(switching.heard);
        Some(connection::of(said, joined, lost, Instant::now()))
    }

    /// The game is on `target` from now on.
    fn now_on(&self, target: &Target) {
        if let Ok(mut on) = self.on.lock() {
            *on = target.clone();
        }
        self.visits(visits::visit_of(target));
        self.is_on(target);
    }
}

/// A running game's link, for the launcher to queue a switch on while the Play job holds the
/// link itself.
#[derive(Clone)]
pub(crate) struct LinkControl {
    shared: Arc<LinkShared>,
}

impl LinkControl {
    /// Queues a switch to `to` (the game hears it on its next poll) and goes there from now on:
    /// a `join` for the old server is refused. Its number.
    pub(crate) fn queue_switch(&self, to: SwitchTo, way: Way) -> u64 {
        let sites = super::sites::key(&to.target.server_id, &to.target.server);
        super::sites::named(sites, &to.name);
        if let Ok(mut target) = self.shared.target.lock() {
            *target = to.target.clone();
        }
        let mut switching = self
            .shared
            .switching
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        switching.queue(to, way)
    }

    /// Queues going back to single player: from the game's `left` on it is on no server, and a
    /// `join` is refused until a server is chosen. Its number.
    pub(crate) fn queue_leave(&self, way: Way) -> u64 {
        let mut switching = self
            .shared
            .switching
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        switching.queue_leave(way)
    }

    /// The game is in single player: its link joins nothing now, and what it held of the server
    /// is given back. Used when a join from its story came to nothing, or it left without closing.
    pub(crate) fn on_no_server(&self) {
        if let Ok(mut target) = self.shared.target.lock() {
            *target = Target::default();
        }
        self.shared.now_on(&Target::default());
        self.shared.close_leases(|| Some(Why::SinglePlayer));
    }

    /// The switch queued, and what the game said it can do (none from an older game).
    pub(crate) fn switch_now(&self) -> (Option<Pending>, Option<GameSays>) {
        let switching = self
            .shared
            .switching
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        (switching.pending.clone(), switching.game.clone())
    }

    /// What the game said last of joining as it runs ([`Switching::can_join`]).
    pub(crate) fn can_join(&self) -> Option<(bool, Option<String>)> {
        let switching = self.shared.switching.lock();
        switching.unwrap_or_else(|e| e.into_inner()).can_join()
    }

    /// How the game is connected to its server now; none while it plays on no server.
    pub(crate) fn connection(&self) -> Option<Connection> {
        self.shared.connection()
    }

    /// Whether this is `link`'s control.
    pub(super) fn is_of(&self, link: &LinkShared) -> bool {
        std::ptr::eq(Arc::as_ptr(&self.shared), link)
    }

    /// The switch is over (done, or given up for a restart).
    pub(crate) fn end_switch(&self) {
        let mut switching = self
            .shared
            .switching
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        switching.pending = None;
    }
}

mod leases;
mod requests;
mod visits;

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
        Self::to(Target {
            server: server.to_owned(),
            server_id: server_id.to_owned(),
            key: key.map(str::to_owned),
            punch,
        })
    }

    /// Opens the pipe for a game in single player with ROME VI in it: it is on no server, so it joins
    /// nothing, records nothing and gets no telemetry token until a switch names one
    /// ([`LinkControl::queue_switch`]). The player's overlay is answered as online. Only its
    /// [`Self::session_env`] goes to the game.
    pub(crate) fn idle() -> Result<Self, String> {
        Self::to(Target::default())
    }

    /// Opens the pipe for a single-player game (Developer mode's "Launch single-player"): the
    /// launcher's private link the runtime starts with, which joins no server, hands out no
    /// telemetry token and asks nothing. Only its [`Self::session_env`] goes to the game. For a
    /// build whose single player is the plain game; else [`Self::idle`].
    pub(crate) fn single_player() -> Result<Self, String> {
        const NONE: &str = "A single-player game joins no server.";
        Self::start_with(
            Target::default(),
            Box::new(|_, _, _, _, _| Err(NONE.into())),
            Box::new(|_| Err(super::account::TelemetryRefused::Disabled(NONE.into()))),
            Box::new(|| false),
        )
    }

    fn to(target: Target) -> Result<Self, String> {
        let joiner: Joiner = Box::new(|address, id, key, protocol, stun| match stun {
            Some(stun) => {
                super::punch::join_punched(address, id, key, protocol, stun, Purpose::Game)
            }
            None => join(address, id, key, protocol, Purpose::Game),
        });
        Self::start_with(
            target,
            joiner,
            Box::new(super::account::telemetry_token),
            Box::new(gameplay_telemetry),
        )
    }

    fn start_with(
        target: Target,
        join: Joiner,
        telemetry: Teller,
        consent: Consent,
    ) -> Result<Self, String> {
        let secret = random::<LINK_SECRET_BYTES>()?;
        let listener = crate::platform::LocalListener::bind()
            .map_err(|error| msg!("Could not prepare online play: {e}", e = error))?;
        let endpoint = listener.endpoint().to_owned();
        let shared = Arc::new(LinkShared {
            key: ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &secret),
            target: Mutex::new(target.clone()),
            on: Mutex::new(target.clone()),
            visit: Mutex::new(visits::visit_of(&target)),
            been_on: Mutex::new(visits::key_of(&target).into_iter().collect()),
            switching: Mutex::default(),
            stop: AtomicBool::new(false),
            last_request: AtomicU64::new(0),
            leases: Mutex::default(),
            starting: Mutex::default(),
            ended: Ended::default(),
            offline: Mutex::default(),
            join,
            telemetry,
            consent,
            reached: Arc::default(),
        });
        let thread = {
            let shared = shared.clone();
            std::thread::Builder::new()
                .name("romevi-game-link".into())
                .spawn(move || {
                    crate::platform::hurry_thread();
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
                            .spawn(move || {
                                crate::platform::hurry_thread();
                                serve(&shared, stream);
                            });
                    }
                })
                .map_err(|e| e.to_string())?
        };
        Ok(Self {
            endpoint,
            secret_hex: hex(&secret),
            server: target.server,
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

    /// The pipe's name and the secret, for the game to be given.
    pub(super) fn ends(&self) -> (String, String) {
        (self.endpoint.clone(), self.secret_hex.clone())
    }

    pub(super) fn secret(&self) -> &str {
        &self.secret_hex
    }

    /// Why the game left the server, when it said so before closing (its last request).
    pub(crate) fn offline_reason(&self) -> Option<String> {
        self.shared.offline.lock().ok()?.clone()
    }

    /// How far the game got on its pipe: its first ping, a join answered, a server's world.
    pub(crate) fn reached(&self) -> Arc<super::link_progress::Reached> {
        self.shared.reached.clone()
    }

    /// The link's control, for queuing a switch while the game runs.
    pub(crate) fn control(&self) -> LinkControl {
        LinkControl {
            shared: self.shared.clone(),
        }
    }

    /// Whether any lease the game holds was lost (the server stopped answering or banned).
    pub(crate) fn lease_lost(&self) -> bool {
        self.shared.lease_lost()
    }
}

impl Drop for GameLink {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        crate::platform::LocalListener::wake(&self.endpoint);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.shared
            .close_leases(|| self.shared.ended.at_the_end(ENDED_WITHIN));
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
        // The game is gone (or spoke out of turn): its leases go with it, and its visit.
        shared.visits(None);
        shared.close_leases(|| shared.ended.wait(ENDED_WITHIN));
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
    shared.reached.pinged.store(true, Ordering::Release);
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
            Err(refusal) => refusal.answer(),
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

#[cfg(test)]
mod tests {
    use super::super::quic::tests::{Answerer, Fake};
    use super::super::quic::{Key, Link, Trust};
    use super::super::sealed::{Len32, Sealed, KEY_LEN};
    use super::super::server_info::server_info;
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
        /// The `start` and `close` requests of the leases, in order.
        closes: Arc<Mutex<Vec<Value>>>,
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
    fn answer(
        (secret, public): (&StaticSecret, &str),
        (launcher, old): (bool, bool),
        line: &str,
        closes: &Mutex<Vec<Value>>,
    ) -> String {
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
                        let mut reply =
                            json!({ "lease": "l1.lease", "ttl_ms": 8000, "protocol": 42 });
                        if !old {
                            reply["wishes"] = json!({ "count": 2, "mark": "m" });
                        }
                        reply
                    }
                    // One wish a page.
                    Some("wishes") => {
                        let (first, second) = (json!("microphone"), json!("screen"));
                        let (kind, next) = match request["at"].as_u64() {
                            Some(0) => (first, json!(1)),
                            _ => (second, Value::Null),
                        };
                        json!({ "mark": "m", "wishes": [{ "kind": kind }], "next": next })
                    }
                    Some("ping") => {
                        json!({ "sequence": request["sequence"], "ttl_ms": 8000,
                            "players": 2, "capacity": 8, "presence": { "state": "Downtown" } })
                    }
                    Some("start") => {
                        closes.lock().unwrap().push(request);
                        json!({ "starting": true })
                    }
                    _ => {
                        closes.lock().unwrap().push(request);
                        json!({ "closed": true })
                    }
                };
                let (nonce, sealed) = server_seal(&key, reply.to_string().as_bytes());
                format!("LEASE {nonce} {sealed}")
            }
            _ => "ERROR frame".into(),
        }
    }

    impl FakeServer {
        fn start(launcher: bool) -> Self {
            Self::with((launcher, false), Fake::start)
        }

        /// One of another version of ROME VI.
        fn old() -> Self {
            Self::with((true, true), Fake::start)
        }

        fn with((launcher, old): (bool, bool), quic: impl FnOnce(Answerer) -> Fake) -> Self {
            let secret = StaticSecret::from([5u8; 32]);
            let key_hex = hex(PublicKey::from(&secret).as_bytes());
            let asked = Arc::new(Mutex::new(Vec::new()));
            let closes: Arc<Mutex<Vec<Value>>> = Arc::default();
            let answerer: Answerer = {
                let (public, asked) = (key_hex.clone(), asked.clone());
                let closes = closes.clone();
                Arc::new(move |line: &str| {
                    let word = line.split(' ').next().unwrap_or_default().to_owned();
                    asked.lock().unwrap().push(word);
                    Some(answer((&secret, &public), (launcher, old), line, &closes))
                })
            };
            let quic = quic(answerer);
            Self {
                address: quic.address,
                quic,
                key_hex,
                asked,
                closes,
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

    /// Not a test: the server of tests/companion.rs, which starts this program with this name and
    /// ends it.
    #[test]
    #[ignore]
    fn a_server_for_the_companions_test() {
        let port = crate::online::local::DEFAULT_PORT;
        let _server = FakeServer::with((true, false), |answerer| Fake::on(port, answerer));
        loop {
            std::thread::park();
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
        assert!(heard[2].is_none());
        // Everything went over the one connection: PUBLIC, two AUTHs, then the lease's stream.
        assert_eq!(server.quic.connections(), 1);
        assert_eq!(server.quic.streams(), 4);
    }

    /// A look at `server`, as the launcher joins before the game.
    fn look(server: &FakeServer) -> Result<Joined, String> {
        let mut fake = portal(vec![Some(server.key())], None);
        fake.portal.purpose = Purpose::Look;
        let key = server.key();
        join_with(
            server.address,
            SERVER_ID,
            Some(&key),
            None,
            &fake.portal,
            quiet(),
        )
    }

    #[test]
    fn a_look_reads_every_wish_whether_the_server_needs_the_launcher_or_not() {
        for launcher in [true, false] {
            let server = FakeServer::start(launcher);
            let lease = look(&server).unwrap().lease.expect("a lease to read on");
            let kinds: Vec<&str> = (lease.wishes.iter())
                .map(|wish| wish.permission.kind.as_str())
                .collect();
            assert_eq!(kinds, ["microphone", "screen"]);
        }
    }

    #[test]
    fn a_server_of_another_version_is_refused_in_one_sentence() {
        let refused = look(&FakeServer::old()).err();
        assert_eq!(refused, Some(super::super::sign_in::other_version()));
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
            purpose: Purpose::Game,
            ticket: Box::new({
                let tickets = tickets.clone();
                move |audience, server, _connection| {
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
                        ..Default::default()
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
            connect: Portal::launchers(Purpose::Game).connect,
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
            target("127.0.0.1:46060", SERVER_ID, None),
            Box::new(|_, _, _, protocol, _| {
                assert_eq!(protocol, Some("25"), "the game's protocol reaches the join");
                Err(super::super::preflight::portal_down("connection refused"))
            }),
            Box::new(|_| panic!("no telemetry asked for")),
            Box::new(|| true),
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
        assert!(!joined.lease.unwrap().asked, "this server wants no lease");
        assert_eq!(*fake.pages.lock().unwrap(), 1);
        assert_eq!(server.asked()[..3], ["PUBLIC", "AUTH", "LAUNCHER"]);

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
    fn a_server_nobody_vouches_for_is_joined_at_the_key_chosen_only() {
        let server = FakeServer::start(true);
        let fake = portal(vec![None], None);
        let key = server.key();
        let joined =
            join_with(server.address, "", Some(&key), None, &fake.portal, quiet()).unwrap();
        assert_eq!(joined.link.key().to_string(), key);
        // Another key: the portal is not asked, and nothing is said of its list.
        let fake = portal(vec![None], None);
        let other = other_than(&key);
        let error = join_with(
            server.address,
            "",
            Some(&other),
            None,
            &fake.portal,
            quiet(),
        )
        .err()
        .unwrap();
        assert!(error.contains("not the one you chose"), "{error}");
        assert!(fake.tickets.lock().unwrap().is_empty());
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

    /// Where a test's link joins.
    fn target(server: &str, server_id: &str, key: Option<&str>) -> Target {
        Target {
            server: server.into(),
            server_id: server_id.into(),
            key: key.map(str::to_owned),
            punch: None,
        }
    }

    /// The game's side of the pipe, as romevi-client's launcher.rs speaks it.
    fn game_line(endpoint: &str, line: &str) -> String {
        let mut stream = crate::platform::LocalListener::connect(endpoint).unwrap();
        stream.write_all(format!("{line}\n").as_bytes()).unwrap();
        let mut reader = BufReader::new(stream);
        read_game_line(&mut reader).unwrap_or_default()
    }

    const SERVER_ID: &str = "0193b7d2-4c1e-7a00-8f00-00000000beef";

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
    fn the_game_hears_what_its_server_may_do_until_it_leaves_it() {
        use super::super::permissions::{self, Permission};
        let address = "203.0.113.77:46060";
        let microphone = Permission::of("microphone", None).unwrap();
        permissions::begins(address, &[microphone.clone()].into());
        let link = GameLink::start_with(
            target(address, "", None),
            Box::new(|_, _, _, _, _| panic!("no join asked for")),
            Box::new(|_| panic!("no token asked for")),
            Box::new(|| true),
        )
        .unwrap();
        let allowed = |counter| {
            let got = game_request(&link, counter, json!({ "op": "permissions" }));
            assert_eq!(got["ok"], true, "{got}");
            let on_a_server = got["value"]["key"] != "";
            assert!(!on_a_server || got["value"]["key"] == address, "{got}");
            got["value"]["allowed"].clone()
        };
        assert_eq!(allowed(1), json!([{ "kind": "microphone" }]));
        // The connection breaks and the game joins the same server again.
        link.shared.now_on(&target(address, "", None));
        assert_eq!(allowed(2), json!([{ "kind": "microphone" }]));
        // The player takes it back in Settings.
        permissions::take_back(address, &microphone);
        assert_eq!(allowed(3), json!([]));
        permissions::begins(address, &[microphone].into());
        link.shared.now_on(&target(address, "", None));
        assert_eq!(allowed(4), json!([{ "kind": "microphone" }]));
        // The game is off the server: on none, nothing is allowed, and the visit is over.
        link.shared.now_on(&Target::default());
        assert_eq!(allowed(5), json!([]));
        assert_eq!(permissions::visit_number(address), None);
        // What the game says late of the server it left is still that server's; it was on no other, and
        // is answered all the same, or it would ask again.
        assert!(link.shared.was_on(address) && !link.shared.was_on("another"));
        let late = json!({ "op": "capture-taken", "server": "another", "ago": 9 });
        assert_eq!(game_request(&link, 6, late)["ok"], true);
    }

    #[test]
    fn a_portal_out_of_reach_says_when_it_is_the_players_own_internet() {
        let down = || super::super::preflight::portal_down("connection refused");
        let own = requests::refused_as(down(), || true).answer();
        assert_eq!(own["code"], "portal_unreachable");
        assert_eq!(own["offline"], true);
        // The portal, or nobody knows: the field is left out.
        let portal = requests::refused_as(down(), || false).answer();
        assert_eq!(portal["code"], "portal_unreachable");
        assert!(portal.get("offline").is_none(), "{portal}");
        // Any other refusal does not ask.
        let full = requests::refused_as("full".into(), || panic!("not asked")).answer();
        assert_eq!(full, json!({ "ok": false, "error": "full" }));
    }

    #[test]
    fn a_join_a_silent_server_failed_says_so_beside_its_sentence() {
        for error in [
            "The server did not answer.",
            "The server did not answer in time.",
        ] {
            let link = GameLink::start_with(
                target("127.0.0.1:46060", "", None),
                Box::new(move |_, _, _, _, _| Err(error.to_owned())),
                Box::new(|_| panic!("no token asked for")),
                Box::new(|| true),
            )
            .unwrap();
            let join = json!({ "op": "join", "address": "127.0.0.1:46060" });
            assert_eq!(
                game_request(&link, 1, join),
                json!({ "ok": false, "error": error, "code": "server_silent" })
            );
        }
        // A server that spoke is not silent.
        let banned = "You are banned from this server.".to_owned();
        let refusal = requests::refused_as(banned, || panic!("not asked"));
        assert_eq!(refusal.code, None);
    }

    #[test]
    fn a_seat_is_not_taken_back_while_the_portal_is_down() {
        let listed = target("203.0.113.4:46060", SERVER_ID, None);
        let down = || Err(super::super::preflight::portal_down("connection refused"));
        let refusal = requests::portal(&listed, down).unwrap_err();
        assert_eq!(refusal.code, Some("portal_unreachable"));
        assert!(refusal
            .error
            .starts_with("The ROME VI portal cannot be reached"));
        assert!(requests::portal(&listed, || Ok(())).is_ok());
        // A server on this PC without a portal id: the portal is not asked, on the pipe too.
        let local = target("127.0.0.1:46060", "", None);
        assert!(requests::portal(&local, || panic!("the portal must not be asked")).is_ok());
        let link = GameLink::start("127.0.0.1:46060", "", None, None).unwrap();
        assert_eq!(
            game_request(&link, 1, json!({ "op": "portal" })),
            json!({ "ok": true, "value": null })
        );
    }

    #[test]
    fn requests_that_name_no_server_are_the_old_ones_until_the_game_left_it() {
        const NEXT_ID: &str = "0193b3f2-7c1a-7d2e-9f00-0000000000bb";
        let asked = Arc::new(Mutex::new(Vec::new()));
        let link = GameLink::start_with(
            target("127.0.0.1:46060", SERVER_ID, None),
            Box::new(|_, _, _, _, _| Err("not joined in this test".into())),
            Box::new({
                let asked = asked.clone();
                move |server| {
                    asked.lock().unwrap().push(server.to_owned());
                    Ok(json!({ "token": "tt.1" }))
                }
            }),
            Box::new(|| true),
        )
        .unwrap();
        let to = SwitchTo {
            target: target("127.0.0.1:46061", NEXT_ID, None),
            world: "cd".repeat(16),
            name: "B".into(),
        };
        let id = link.control().queue_switch(to, Way::InPlace);
        // Queued: joins go to the new server, the old session's requests stay the old one's.
        assert_eq!(link.shared.target().server_id, NEXT_ID);
        // (the stage told, the server a request after it is about)
        let stages = [
            ("covered", SERVER_ID),
            ("left", NEXT_ID),
            ("cleared", NEXT_ID),
            ("joining", NEXT_ID),
            ("done", NEXT_ID),
        ];
        let mut number = 0;
        let mut ask = |request| {
            number += 1;
            game_request(&link, number, request)
        };
        ask(json!({ "op": "telemetry" }));
        let mut expected = vec![SERVER_ID];
        for (stage, server) in stages {
            let state = json!({ "op": "switch-state", "id": id, "stage": stage });
            assert_eq!(ask(state)["ok"], true, "{stage}");
            ask(json!({ "op": "telemetry" }));
            expected.push(server);
            // The answers about sites are kept under the same server.
            assert_eq!(link.shared.playing().server_id, server, "{stage}");
        }
        assert_eq!(*asked.lock().unwrap(), expected);
    }

    #[test]
    fn a_switch_is_heard_on_the_pipe_and_moves_the_link_to_the_new_server() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let link = GameLink::start_with(
            target("127.0.0.1:46060", SERVER_ID, None),
            Box::new({
                let asked = asked.clone();
                move |address, id, _, _, _| {
                    asked
                        .lock()
                        .unwrap()
                        .push((address.to_string(), id.to_owned()));
                    Err("not joined in this test".into())
                }
            }),
            Box::new(|_| panic!("no token asked for")),
            Box::new(|| true),
        )
        .unwrap();
        let poll = json!({ "op": "switch", "protocol": "25", "in_place": false,
            "why": "streamed", "in_world": true });
        let got = game_request(&link, 1, poll.clone());
        assert_eq!(got, json!({ "ok": true, "value": { "switch": null } }));
        let control = link.control();
        let (pending, says) = control.switch_now();
        assert!(pending.is_none());
        let says = says.unwrap();
        assert!(says.in_world && !says.in_place);
        assert!(
            link.reached().now().2,
            "the start record hears of the world"
        );
        assert_eq!(says.why.as_deref(), Some("streamed"));
        let to = SwitchTo {
            target: target(
                "127.0.0.1:46061",
                "0193b3f2-7c1a-7d2e-9f00-0000000000bb",
                None,
            ),
            world: "cd".repeat(16),
            name: "B".into(),
        };
        let id = control.queue_switch(to, Way::Restart);
        let got = game_request(&link, 2, poll);
        assert_eq!(got["value"]["switch"]["id"], id);
        assert_eq!(got["value"]["switch"]["address"], "127.0.0.1:46061");
        assert_eq!(got["value"]["switch"]["way"], "restart");
        let state = json!({ "op": "switch-state", "id": id, "stage": "covered", "reason": null });
        assert_eq!(
            game_request(&link, 3, state),
            json!({ "ok": true, "value": {} })
        );
        let (pending, _) = control.switch_now();
        assert_eq!(
            pending.unwrap().stage,
            Some(super::super::switch::Stage::Covered)
        );
        // The mods the game asks about before it joins are the new server's.
        let mods = game_request(&link, 4, json!({ "op": "mods", "at": 0 }));
        assert_eq!(mods["value"]["server"], "127.0.0.1:46061", "{mods}");
        // A late join for the old server is refused; the new one is joined (its portal id).
        let old = game_request(
            &link,
            5,
            json!({ "op": "join", "address": "127.0.0.1:46060" }),
        );
        assert_eq!(old["ok"], false, "{old}");
        let new = game_request(
            &link,
            6,
            json!({ "op": "join", "address": "127.0.0.1:46061" }),
        );
        assert_eq!(new["error"], "not joined in this test", "{new}");
        let on = link.shared.playing().server;
        assert_eq!(on, "127.0.0.1:46060", "not joined: still the old server");
        assert_eq!(
            *asked.lock().unwrap(),
            [(
                "127.0.0.1:46061".to_owned(),
                "0193b3f2-7c1a-7d2e-9f00-0000000000bb".to_owned()
            )]
        );
        control.end_switch();
        assert!(control.switch_now().0.is_none());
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
                target("127.0.0.1:46060", SERVER_ID, None),
                Box::new(|_, _, _, _, _| panic!("no join asked for")),
                Box::new(move |server| {
                    asked.lock().unwrap().push(server.to_owned());
                    answers.lock().unwrap().remove(0)
                }),
                Box::new(|| true),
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
            target("127.0.0.1:46060", "", None),
            Box::new(|_, _, _, _, _| panic!("no join asked for")),
            Box::new(|_| panic!("the portal must not be asked")),
            Box::new(|| true),
        )
        .unwrap();
        let got = game_request(&link, 1, json!({ "op": "telemetry" }));
        assert_eq!(got["ok"], false, "{got}");
        assert!(got.get("code").is_none(), "{got}");
    }

    #[test]
    fn the_game_says_why_it_left_the_server() {
        let link = GameLink::start_with(
            target("127.0.0.1:46060", SERVER_ID, None),
            Box::new(|_, _, _, _, _| panic!("no join asked for")),
            Box::new(|_| panic!("no token asked for")),
            Box::new(|| true),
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
    fn the_games_connection_is_what_it_says_and_only_anothers_game_is_taken_home() {
        use super::super::connection::State;
        let link = GameLink::start_with(
            target("127.0.0.1:46060", SERVER_ID, None),
            Box::new(|_, _, _, _, _| panic!("no join asked for")),
            Box::new(|_| panic!("no token asked for")),
            Box::new(|| true),
        )
        .unwrap();
        let state = || link.control().connection().unwrap().state;
        assert_eq!(state(), State::Connecting, "it said nothing yet");
        let mut counter = 0;
        let mut poll = |connection: &str, left: Option<u64>| {
            counter += 1;
            let got = game_request(
                &link,
                counter,
                json!({ "op": "switch", "in_world": true, "connection": connection, "seconds_left": left }),
            );
            assert_eq!(got["ok"], true, "{got}");
        };
        poll("connected", None);
        assert_eq!(state(), State::Connected);
        poll("lost", Some(42));
        let lost = link.control().connection().unwrap();
        assert_eq!(lost.state, State::Lost);
        assert!(lost.seconds_left.is_some_and(|left| left <= 42));
        // This launcher's own game closes when its server is lost for good.
        let got = game_request(
            &link,
            9,
            json!({ "op": "server-lost", "reason": "The connection to the server was lost." }),
        );
        assert_eq!(got["ok"], false, "{got}");
        // In single player there is no connection to show.
        link.control().on_no_server();
        assert_eq!(link.control().connection(), None);
    }

    #[test]
    fn the_players_choice_reaches_the_game_and_off_no_token_is_given() {
        // The player's switch in Settings › Privacy, turned while the game plays.
        let allowed = Arc::new(AtomicBool::new(true));
        let asked = Arc::new(AtomicU64::new(0));
        let link = {
            let (allowed, asked) = (allowed.clone(), asked.clone());
            GameLink::start_with(
                target("127.0.0.1:46060", SERVER_ID, None),
                Box::new(|_, _, _, _, _| panic!("no join asked for")),
                Box::new(move |_| {
                    asked.fetch_add(1, Ordering::AcqRel);
                    Ok(json!({ "token": "tt.1", "expires_in": 3600,
                        "url": "https://api.romevi.net/api/v1/telemetry/batches" }))
                }),
                Box::new(move || allowed.load(Ordering::Acquire)),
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
            .contains("telemetry is off in the launcher"));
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
    fn a_game_in_single_player_with_rome_vi_in_it_is_on_no_server_until_a_switch() {
        let link = GameLink::idle().unwrap();
        set_telemetry_notice(true);
        let poll = json!({ "op": "switch", "protocol": "25", "in_place": false,
            "why": "single-player", "in_world": false });
        // Nothing to join, nothing recorded, though the player accepted the notice.
        for (counter, request) in [
            (1, json!({ "op": "join", "address": "" })),
            (2, json!({ "op": "join", "address": "127.0.0.1:30120" })),
            (3, json!({ "op": "telemetry" })),
        ] {
            let got = game_request(&link, counter, request);
            assert_eq!(got["ok"], false, "{got}");
        }
        let got = game_request(&link, 4, json!({ "op": "telemetry-consent" }));
        assert_eq!(got["value"]["telemetry"], false, "{got}");
        let got = game_request(&link, 5, poll.clone());
        assert_eq!(got["value"], json!({ "switch": null }), "{got}");
        assert!(link
            .control()
            .switch_now()
            .1
            .is_some_and(|says| !says.in_place));
        // The player chose a server: the game hears of it on the same poll.
        let to = SwitchTo {
            target: target("127.0.0.1:30120", "", None),
            world: "ab".repeat(16),
            name: "B".into(),
        };
        link.control().queue_switch(to, Way::Restart);
        let got = game_request(&link, 6, poll);
        assert_eq!(got["value"]["switch"]["way"], "restart", "{got}");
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
            target(&address, SERVER_ID, Some(&server_key)),
            Box::new({
                let (server_key, pinned) = (server_key.clone(), pinned.clone());
                move |addr, server_id, key, protocol, _| {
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
        // The game was on another server and told no stage of its switch: the join says it.
        link.shared.now_on(&target("203.0.113.9:46060", "", None));
        let joined = request(
            1,
            json!({ "op": "join", "address": address, "role": "guest" }),
        );
        assert_eq!(joined["ok"], true, "{joined}");
        assert_eq!(link.shared.playing().server, address);
        // Joining the server it is on again keeps its lease; joining another one ends it.
        requests::end_old_leases(&link.shared, &target(&address, SERVER_ID, None));
        assert_eq!(link.shared.leases.lock().unwrap().len(), 1);
        // A join asked again (its answer came too late for the game) leaves no lease behind.
        let mut leases = link.shared.leases.lock().unwrap();
        let unheard = leases.remove("l1.lease").unwrap();
        leases.insert("l0.unheard".into(), unheard);
        drop(leases);
        let again = request(2, json!({ "op": "join", "address": address }));
        assert_eq!(again["ok"], true, "{again}");
        let held: Vec<String> = link.shared.leases.lock().unwrap().keys().cloned().collect();
        assert_eq!(held, ["l1.lease"]);
        requests::end_old_leases(&link.shared, &target("203.0.113.9:46060", "", None));
        assert!(link.shared.leases.lock().unwrap().is_empty());
        // The game hears the server's key, and connects with it pinned.
        assert_eq!(
            joined["value"],
            json!({ "name": "Autumn_Leaf", "ticket": "t1.ab.cd.ef", "lease": "l1.lease",
                "key": server_key })
        );
        // Both joins had the key pinned.
        let key_pinned = Some(server_key.clone());
        assert_eq!(*pinned.lock().unwrap(), [key_pinned.clone(), key_pinned]);
        let other = request(
            3,
            json!({ "op": "join", "address": "203.0.113.9:46060", "role": "guest" }),
        );
        assert_eq!(other["ok"], false);
        let left = request(4, json!({ "op": "leave", "lease": "l1.lease" }));
        assert_eq!(left["ok"], true);
        assert!(link.shared.leases.lock().unwrap().is_empty());
        // A replayed request is not answered.
        let payload = URL_SAFE_NO_PAD.encode(json!({ "op": "leave", "lease": "x" }).to_string());
        let proof = mac(&key, &format!("request:4:bb:{payload}"));
        assert_eq!(
            game_line(&endpoint, &format!("REQUEST 4 bb {proof} {payload}")),
            ""
        );
        drop(link);
    }

    /// A game's link to `server`, whose join is the real one with a fake portal, and what the
    /// link needs from its environment to be spoken to.
    fn played(server: &FakeServer) -> GameLink {
        let address = server.address.to_string();
        let key = server.key();
        GameLink::start_with(
            target(&address, SERVER_ID, Some(&key)),
            Box::new(move |addr, id, pinned, protocol, _| {
                let fake = portal(vec![Some(key.clone())], None);
                join_with(addr, id, pinned, protocol, &fake.portal, quiet())
            }),
            Box::new(|_| panic!("no telemetry asked for")),
            Box::new(|| true),
        )
        .unwrap()
    }

    /// The lease of a start for `server`, as the preflight opens it.
    fn start_lease(server: &FakeServer) -> Option<Lease> {
        let mut fake = portal(vec![Some(server.key())], None);
        fake.portal.purpose = Purpose::Look;
        let key = server.key();
        let joined = join_with(
            server.address,
            SERVER_ID,
            Some(&key),
            None,
            &fake.portal,
            quiet(),
        );
        let lease = joined.unwrap().lease;
        lease.as_ref().unwrap().game_starts();
        lease
    }

    fn joins(link: &GameLink, server: &FakeServer) -> Value {
        let address = server.address.to_string();
        let request = GameRequest::Join {
            address,
            protocol: None,
        };
        handle(&link.shared, request).expect("joined")
    }

    /// The first `count` requests that started or closed a lease, once there are as many.
    fn closed(server: &FakeServer, count: usize) -> Vec<Value> {
        let until = Instant::now() + LEASE_WAIT_SLACK;
        loop {
            let closes = server.closes.lock().unwrap().clone();
            if closes.len() >= count {
                return closes;
            }
            assert!(Instant::now() < until, "{closes:?}");
            std::thread::sleep(LEASE_POLL);
        }
    }

    #[test]
    fn the_server_hears_how_the_game_ended_whether_it_asked_for_a_lease_or_not() {
        let ways = [
            (Some(0), false, json!({ "op": "close", "why": "quit" })),
            (Some(1), true, json!({ "op": "close", "why": "quit" })),
            (
                Some(-1_073_741_819),
                false,
                json!({ "op": "close", "why": "crash", "code": -1_073_741_819 }),
            ),
            (None, false, json!({ "op": "close" })),
        ];
        for asks in [true, false] {
            for (code, stopped, close) in &ways {
                let server = FakeServer::start(asks);
                let link = played(&server);
                let joined = joins(&link, &server);
                // A lease nobody asked for is not the game's business, and none it can lose.
                assert_eq!(joined["lease"].is_string(), asks, "{joined}");
                assert_eq!(link.shared.leases.lock().unwrap().len(), 1);
                link.control().game_ended(*code, *stopped);
                drop(link);
                assert_eq!(
                    &closed(&server, 1)[..],
                    std::slice::from_ref(close),
                    "{asks} {code:?}"
                );
            }
        }
    }

    #[test]
    fn a_link_let_go_of_before_its_games_end_is_known_still_tells_it() {
        let server = FakeServer::start(false);
        let link = played(&server);
        joins(&link, &server);
        let control = link.control();
        control.end_is_told();
        control.queue_leave(Way::Restart);
        let teller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            control.game_ended(Some(0), false);
        });
        drop(link);
        teller.join().unwrap();
        assert_eq!(closed(&server, 1)[0]["why"], "single-player");
    }

    #[test]
    fn a_game_closed_for_the_next_start_goes_where_that_one_goes() {
        let server = FakeServer::start(true);
        let link = played(&server);
        joins(&link, &server);
        link.control().queue_leave(Way::Restart);
        link.control().game_ended(Some(1), false);
        drop(link);
        assert_eq!(closed(&server, 1)[0]["why"], "single-player");

        let link = played(&server);
        joins(&link, &server);
        let to = SwitchTo {
            target: target("203.0.113.9:46060", "", None),
            world: Default::default(),
            name: "Other".into(),
        };
        link.control().queue_switch(to, Way::Restart);
        link.control().game_ended(Some(1), false);
        drop(link);
        assert_eq!(closed(&server, 2)[1]["why"], "switch");
    }

    #[test]
    fn the_lease_of_a_start_ends_as_the_game_joins_or_with_what_became_of_it() {
        let server = FakeServer::start(true);
        let link = played(&server);
        link.keep_start(start_lease(&server));
        joins(&link, &server);
        let said = closed(&server, 2);
        assert_eq!(said[0], json!({ "op": "start" }));
        assert_eq!(said[1]["why"], "joins");
        link.control().game_ended(Some(0), false);
        drop(link);
        assert_eq!(closed(&server, 3)[2]["why"], "quit");

        // The game ended before it ever joined.
        let link = played(&server);
        link.keep_start(start_lease(&server));
        link.control().game_ended(Some(3), false);
        drop(link);
        assert_eq!(
            closed(&server, 5)[4],
            json!({ "op": "close", "why": "crash", "code": 3 })
        );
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
