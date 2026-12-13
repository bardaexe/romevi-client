//! Playing on a ROME VI server: what the launcher does so the game can join.
//!
//! The game only ever starts into a server, and needs the launcher open while it plays. The
//! launcher starts it with the server's address and a private pipe back to itself
//! ([`GameLink::env`]); when the game asks to join, the launcher:
//!
//! 1. reads the server's public facts and sign-in key (`PUBLIC 1`);
//! 2. asks the portal for a join ticket naming that key ([`super::account::join_ticket`]), and
//!    the server's portal id when it is a listed one (where the player plays, for profile
//!    sharing);
//! 3. signs in (`AUTH`): the ticket goes encrypted to the server's key, and a ticket of the
//!    server's own comes back, which the game shows when it joins;
//! 4. opens the server's launcher lease (`LAUNCHER`) and keeps it alive while the game plays.
//!    Opening it, the launcher says it shows profile prompts (`"features": ["profile-ask"]`); the
//!    server then names the requests its player is asked about in its answers
//!    (`profile_asks`, [`super::profiles`]).
//!
//! Both server requests use a fresh X25519 key per sign-in or lease: X25519 with the server's
//! key through HKDF-SHA256 (salt: our public key, then the server's; info `romevi-auth-1` or
//! `romevi-launcher-presence-1`) gives one ChaCha20-Poly1305 key for both directions. This is
//! the server's own construction (`romevi-server` `auth.rs` and `launcher.rs`).
//!
//! The game's pipe (`romevi-client` `launcher.rs` in the server repository): every line carries
//! HMAC-SHA256 under a secret only the launcher and the game hold, and counters only go up. Its
//! requests are `join`, `leave` and `telemetry`: a telemetry token from the portal for the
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

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};
use serde::Deserialize;
use serde_json::{json, Value};
use x25519_dalek::{PublicKey, StaticSecret};

/// The longest line either side sends (the session protocol's frame limit).
const FRAME_LIMIT: usize = 8192;
const TIMEOUT: Duration = Duration::from_secs(10);
const AUTH_INFO: &[u8] = b"romevi-auth-1";
const LEASE_INFO: &[u8] = b"romevi-launcher-presence-1";
/// How often a lease is renewed; the server lets one lapse after 8 seconds.
const LEASE_PING: Duration = Duration::from_secs(2);

/// Whether the player allows gameplay telemetry (Settings › Privacy; on by default).
static GAMEPLAY_TELEMETRY: AtomicBool = AtomicBool::new(true);

/// The player's choice, from the saved settings at start and from Settings › Privacy: games
/// started later get it in their environment, and a game playing now on its pipe.
pub(crate) fn set_gameplay_telemetry(on: bool) {
    GAMEPLAY_TELEMETRY.store(on, Ordering::Release);
}

fn gameplay_telemetry() -> bool {
    GAMEPLAY_TELEMETRY.load(Ordering::Acquire)
}

/// What a server says about itself to anyone (`PUBLIC 1`). Read whole: joining uses the sign-in
/// facts, and the rest stays for the log and the tests.
#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
pub(crate) struct ServerInfo {
    pub name: String,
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

/// The server's frame exchange: one line out, one line back.
fn exchange(stream: &mut BufReader<TcpStream>, line: &str) -> Result<String, String> {
    stream
        .get_mut()
        .write_all(format!("{line}\n").as_bytes())
        .map_err(unreachable_server)?;
    let mut answer = String::new();
    stream
        .by_ref()
        .take(FRAME_LIMIT as u64 + 1)
        .read_line(&mut answer)
        .map_err(unreachable_server)?;
    if !answer.ends_with('\n') {
        return Err(msg_str!("The server did not answer.").into());
    }
    answer.pop();
    if answer.ends_with('\r') {
        answer.pop();
    }
    Ok(answer)
}

fn unreachable_server(error: std::io::Error) -> String {
    msg!("Could not reach the server: {error}")
}

fn connect(address: SocketAddr) -> Result<BufReader<TcpStream>, String> {
    connect_within(address, TIMEOUT)
}

/// A connection whose connect, reads and writes each give up after `timeout`.
fn connect_within(address: SocketAddr, timeout: Duration) -> Result<BufReader<TcpStream>, String> {
    let stream = TcpStream::connect_timeout(&address, timeout).map_err(unreachable_server)?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(unreachable_server)?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(unreachable_server)?;
    let _ = stream.set_nodelay(true);
    Ok(BufReader::new(stream))
}

/// The address of `host:port`.
pub(crate) fn resolve(address: &str) -> Result<SocketAddr, String> {
    address
        .to_socket_addrs()
        .ok()
        .and_then(|mut all| all.next())
        .ok_or_else(|| msg!("The server address {address} could not be found."))
}

/// The server's public facts and sign-in key.
pub(crate) fn server_info(address: SocketAddr) -> Result<ServerInfo, String> {
    server_info_within(address, TIMEOUT)
}

/// [`server_info`], giving up after `timeout` at each step (a quick look for a server on this
/// PC, [`super::local`]).
pub(crate) fn server_info_within(
    address: SocketAddr,
    timeout: Duration,
) -> Result<ServerInfo, String> {
    let answer = exchange(&mut connect_within(address, timeout)?, "PUBLIC 1")?;
    let encoded = answer
        .strip_prefix("SERVER 1 ")
        .ok_or_else(|| msg_str!("The server did not answer.").to_string())?;
    let bytes = STANDARD_NO_PAD
        .decode(encoded.trim_end_matches('='))
        .map_err(|_| msg_str!("The server did not answer.").to_string())?;
    serde_json::from_slice(&bytes).map_err(|_| msg_str!("The server did not answer.").into())
}

fn random<const N: usize>() -> Result<[u8; N], String> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; N];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| msg_str!("Could not join the server.").to_string())?;
    Ok(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || text.len() > 2 * FRAME_LIMIT {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

/// One encrypted conversation with a server: our X25519 key and the AEAD key it gives with the
/// server's.
struct Sealed {
    ours: [u8; 32],
    key: LessSafeKey,
}

struct Len32;

impl ring::hkdf::KeyType for Len32 {
    fn len(&self) -> usize {
        32
    }
}

impl Sealed {
    fn new(server_key: &str, info: &[u8]) -> Result<Self, String> {
        Self::with_secret(StaticSecret::from(random::<32>()?), server_key, info)
    }

    fn with_secret(mine: StaticSecret, server_key: &str, info: &[u8]) -> Result<Self, String> {
        let refused = || msg_str!("This server's sign-in key is not valid.").to_string();
        let theirs: [u8; 32] = unhex(server_key)
            .and_then(|b| b.try_into().ok())
            .ok_or_else(refused)?;
        let theirs = PublicKey::from(theirs);
        let ours = PublicKey::from(&mine).to_bytes();
        let shared = mine.diffie_hellman(&theirs);
        if !shared.was_contributory() {
            return Err(refused());
        }
        let mut salt = ours.to_vec();
        salt.extend_from_slice(theirs.as_bytes());
        let prk = ring::hkdf::Salt::new(ring::hkdf::HKDF_SHA256, &salt).extract(shared.as_bytes());
        let mut key = [0u8; 32];
        prk.expand(&[info], Len32)
            .and_then(|okm| okm.fill(&mut key))
            .map_err(|_| refused())?;
        let key = UnboundKey::new(&CHACHA20_POLY1305, &key).map_err(|_| refused())?;
        Ok(Self {
            ours,
            key: LessSafeKey::new(key),
        })
    }

    /// `(nonce hex, sealed hex)`.
    fn seal(&self, clear: &[u8]) -> Result<(String, String), String> {
        let nonce = random::<12>()?;
        let mut buffer = clear.to_vec();
        self.key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::empty(),
                &mut buffer,
            )
            .map_err(|_| msg_str!("Could not join the server.").to_string())?;
        Ok((hex(&nonce), hex(&buffer)))
    }

    fn open(&self, nonce: &str, sealed: &str) -> Option<Vec<u8>> {
        let nonce: [u8; 12] = unhex(nonce)?.try_into().ok()?;
        let mut buffer = unhex(sealed)?;
        let clear = self
            .key
            .open_in_place(
                Nonce::assume_unique_for_key(nonce),
                Aad::empty(),
                &mut buffer,
            )
            .ok()?;
        Some(clear.to_vec())
    }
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

/// Signs in at the server with a portal join ticket (`AUTH`).
pub(crate) fn sign_in(
    address: SocketAddr,
    server_key: &str,
    join_ticket: &str,
) -> Result<SignedIn, String> {
    sign_in_with(Sealed::new(server_key, AUTH_INFO)?, address, join_ticket)
}

fn sign_in_with(
    sealed: Sealed,
    address: SocketAddr,
    join_ticket: &str,
) -> Result<SignedIn, String> {
    let (nonce, body) = sealed.seal(join_ticket.as_bytes())?;
    let frame = format!("AUTH 1 {} {nonce} {body}", hex(&sealed.ours));
    let answer = exchange(&mut connect(address)?, &frame)?;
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

/// The server's launcher lease, kept alive on its own thread until dropped (then closed).
pub(crate) struct Lease {
    pub token: String,
    stop: Arc<AtomicBool>,
    lost: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Lease {
    /// Opens the lease, signed in with the server's `ticket`. Its answers (the player count, the
    /// server's own presence) go to Discord (discord.rs), and the profile requests they name to
    /// the prompts (profiles.rs).
    pub(crate) fn open(
        address: SocketAddr,
        server_key: &str,
        ticket: &str,
    ) -> Result<Self, String> {
        Self::open_with(
            Sealed::new(server_key, LEASE_INFO)?,
            address,
            ticket,
            Box::new(|reply| {
                crate::discord::server_said(reply);
                super::profiles::lease_said(reply);
            }),
        )
    }

    /// As [`Lease::open`], with `heard` told each answer, and none when the lease ends.
    fn open_with(
        sealed: Sealed,
        address: SocketAddr,
        ticket: &str,
        heard: Heard,
    ) -> Result<Self, String> {
        let mut stream = connect(address)?;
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
                        std::thread::sleep(Duration::from_millis(100));
                        waited += Duration::from_millis(100);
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

fn lease_call(
    sealed: &Sealed,
    stream: &mut BufReader<TcpStream>,
    request: &Value,
) -> Result<Value, String> {
    let (nonce, body) = sealed.seal(request.to_string().as_bytes())?;
    let answer = exchange(
        stream,
        &format!("LAUNCHER 1 {} {nonce} {body}", hex(&sealed.ours)),
    )?;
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

/// Everything step by step: sign in at `address` with the player's ROME VI account and open
/// its lease when it wants one. `server_id` is its portal id, empty for a server on this PC.
/// Blocks on the network (the portal and the server).
pub(crate) fn join(
    address: SocketAddr,
    server_id: &str,
) -> Result<(SignedIn, Option<Lease>), String> {
    let info = server_info(address)?;
    if !info.sign_in {
        return Err(msg_str!("This server does not take ROME VI accounts.").into());
    }
    let key = info
        .public_key
        .as_deref()
        .ok_or_else(|| msg_str!("This server does not take ROME VI accounts.").to_string())?;
    let join_ticket = super::account::join_ticket(key, server_id)?;
    let signed = sign_in(address, key, &join_ticket)?;
    let lease = if info.launcher {
        Some(Lease::open(address, key, &signed.ticket)?)
    } else {
        None
    };
    Ok((signed, lease))
}

// ---- The game's pipe -----------------------------------------------------------------------

type Mac = ring::hmac::Key;
/// How a link joins a server, with its portal id ([`join`]; tests replace the network).
type Joiner =
    Box<dyn Fn(SocketAddr, &str) -> Result<(SignedIn, Option<Lease>), String> + Send + Sync>;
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
    stop: AtomicBool,
    last_request: AtomicU64,
    leases: Mutex<BTreeMap<String, Lease>>,
    /// Why the game left the server, when it said so before closing.
    offline: Mutex<Option<String>>,
    /// Joins the game asks for; tests replace the network.
    join: Joiner,
    /// Telemetry tokens the game asks for; tests replace the portal.
    telemetry: Teller,
    /// The player's choice, read at each request; tests replace the setting.
    consent: Consent,
    /// The profile prompts; tests replace them.
    prompts: Prompts,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
enum GameRequest {
    /// Released games also send `"role": "guest"`, which is ignored.
    Join {
        address: String,
    },
    Leave {
        lease: String,
    },
    /// A telemetry token for the player on this server.
    Telemetry,
    /// Whether the player allows gameplay telemetry now.
    TelemetryConsent,
    /// The game is not on the server and closes: why, for the launcher to show.
    Offline {
        reason: String,
    },
    /// The profile prompt the player is asked now, with its words.
    ProfilePrompt,
    /// The player's answer to a profile prompt, given in the game.
    ProfileAnswer(super::profiles::Answer),
}

impl GameLink {
    /// Opens the pipe for a game that will play on `server` (`host:port`), whose portal id is
    /// `server_id`.
    pub(crate) fn start(server: &str, server_id: &str) -> Result<Self, String> {
        Self::start_with(
            server,
            server_id,
            Box::new(join),
            Box::new(super::account::telemetry_token),
            Box::new(gameplay_telemetry),
            Prompts::launchers(),
        )
    }

    fn start_with(
        server: &str,
        server_id: &str,
        join: Joiner,
        telemetry: Teller,
        consent: Consent,
        prompts: Prompts,
    ) -> Result<Self, String> {
        let secret = random::<32>()?;
        let listener = crate::platform::LocalListener::bind()
            .map_err(|e| msg!("Could not prepare online play: {e}"))?;
        let endpoint = listener.endpoint().to_owned();
        let shared = Arc::new(LinkShared {
            key: ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &secret),
            server: server.to_owned(),
            server_id: server_id.to_owned(),
            stop: AtomicBool::new(false),
            last_request: AtomicU64::new(0),
            leases: Mutex::default(),
            offline: Mutex::default(),
            join,
            telemetry,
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
                            std::thread::sleep(Duration::from_millis(50));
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
    let (Some("PING"), Some(n), Some(nonce), Some(proof)) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return None;
    };
    let music = fields.next();
    if fields.next().is_some() {
        return None;
    }
    let counter: u64 = n.parse().ok().filter(|c| *c > last)?;
    let suffix = match music {
        Some(v) => format!(":music:{}", v.parse::<u8>().ok()?.min(100)),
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
    let (Some("REQUEST"), Some(n), Some(nonce), Some(proof), Some(payload), None) = (
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
    ) else {
        return None;
    };
    let counter: u64 = n.parse().ok()?;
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

fn handle(shared: &LinkShared, request: GameRequest) -> Result<Value, Refusal> {
    match request {
        GameRequest::Join { address } => {
            // The game joins only the server it was started for.
            if !address.eq_ignore_ascii_case(&shared.server) {
                return Err(msg_str!(
                    "The game asked for another server than the one it was started for."
                )
                .into());
            }
            let (signed, lease) = (shared.join)(resolve(&address)?, &shared.server_id)?;
            let token = lease.as_ref().map(|l| l.token.clone());
            if let Some(lease) = lease {
                let mut leases = shared.leases.lock().map_err(|e| e.to_string())?;
                leases.insert(lease.token.clone(), lease);
            }
            Ok(json!({ "name": signed.name, "ticket": signed.ticket, "lease": token }))
        }
        GameRequest::Leave { lease } => {
            if let Ok(mut leases) = shared.leases.lock() {
                leases.remove(&lease);
            }
            Ok(Value::Null)
        }
        GameRequest::TelemetryConsent => Ok(json!({ "telemetry": (shared.consent)() })),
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
                .take(300)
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
    use super::*;
    use std::net::TcpListener;

    /// A server that speaks `PUBLIC`, `AUTH` and `LAUNCHER` the way romevi-server does, with
    /// its own static key, for one connection per frame kind.
    struct FakeServer {
        address: SocketAddr,
        key_hex: String,
    }

    fn server_cipher(secret: &StaticSecret, theirs: [u8; 32], info: &[u8]) -> LessSafeKey {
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
        let nonce: [u8; 12] = unhex(nonce).unwrap().try_into().unwrap();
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

    impl FakeServer {
        fn start(launcher: bool) -> Self {
            let secret = StaticSecret::from([5u8; 32]);
            let key_hex = hex(PublicKey::from(&secret).as_bytes());
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let public = key_hex.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let Ok(stream) = stream else { return };
                    let secret = secret.clone();
                    let public = public.clone();
                    std::thread::spawn(move || {
                        let mut reader = BufReader::new(stream);
                        loop {
                            let Some(line) = read_game_line(&mut reader) else {
                                return;
                            };
                            let fields: Vec<&str> = line.split(' ').collect();
                            let reply = match fields.as_slice() {
                                ["PUBLIC", "1"] => {
                                    let info = json!({ "name": "Test", "protocol": "10", "mode": "free-roam", "players": 0,
                                        "capacity": 8, "password": false, "sign_in": true, "launcher": launcher, "public_key": public });
                                    format!("SERVER 1 {}", STANDARD_NO_PAD.encode(info.to_string()))
                                }
                                ["AUTH", "1", theirs, nonce, body] => {
                                    let theirs: [u8; 32] =
                                        unhex(theirs).unwrap().try_into().unwrap();
                                    let key = server_cipher(&secret, theirs, AUTH_INFO);
                                    let ticket =
                                        String::from_utf8(server_open(&key, nonce, body)).unwrap();
                                    if ticket != "portal-ticket" {
                                        "ERROR audience".into()
                                    } else {
                                        let (n, b) =
                                            server_seal(&key, b"t1.ab.cd.ef\tAutumn_Leaf\t-");
                                        format!("TICKET {n} {b}")
                                    }
                                }
                                ["LAUNCHER", "1", theirs, nonce, body] => {
                                    let theirs: [u8; 32] =
                                        unhex(theirs).unwrap().try_into().unwrap();
                                    let key = server_cipher(&secret, theirs, LEASE_INFO);
                                    let request: Value =
                                        serde_json::from_slice(&server_open(&key, nonce, body))
                                            .unwrap();
                                    let reply = match request["op"].as_str() {
                                        Some("open") => {
                                            assert_eq!(request["ticket"], "t1.ab.cd.ef");
                                            assert_eq!(request["features"], json!(["profile-ask"]));
                                            json!({ "lease": "l1.lease", "ttl_ms": 8000, "protocol": 10 })
                                        }
                                        Some("ping") => {
                                            json!({ "sequence": request["sequence"], "ttl_ms": 8000,
                                                "players": 2, "capacity": 8, "presence": { "state": "Downtown" },
                                                "profile_asks": ["0193b7d2-aaaa-7000-8000-000000000001"] })
                                        }
                                        _ => json!({ "closed": true }),
                                    };
                                    let (n, b) = server_seal(&key, reply.to_string().as_bytes());
                                    format!("LEASE {n} {b}")
                                }
                                _ => "ERROR frame".into(),
                            };
                            if reader
                                .get_mut()
                                .write_all(format!("{reply}\n").as_bytes())
                                .is_err()
                            {
                                return;
                            }
                        }
                    });
                }
            });
            Self { address, key_hex }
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
    fn signing_in_and_holding_a_lease() {
        let server = FakeServer::start(true);
        let info = server_info(server.address).unwrap();
        assert_eq!(
            (info.name.as_str(), info.sign_in, info.launcher),
            ("Test", true, true)
        );
        assert_eq!(info.public_key.as_deref(), Some(server.key_hex.as_str()));
        let signed = sign_in(server.address, &server.key_hex, "portal-ticket").unwrap();
        assert_eq!(
            signed,
            SignedIn {
                ticket: "t1.ab.cd.ef".into(),
                name: "Autumn_Leaf".into(),
            }
        );
        assert!(sign_in(server.address, &server.key_hex, "someone-elses")
            .unwrap_err()
            .contains("could not check"));
        let heard = Arc::new(Mutex::new(Vec::new()));
        let lease = {
            let heard = heard.clone();
            Lease::open_with(
                Sealed::new(&server.key_hex, LEASE_INFO).unwrap(),
                server.address,
                &signed.ticket,
                Box::new(move |reply| heard.lock().unwrap().push(reply.cloned())),
            )
            .unwrap()
        };
        assert_eq!(lease.token, "l1.lease");
        // Wait for the first ping's answer; a slow runner may take longer than one interval.
        let until = std::time::Instant::now() + LEASE_PING + Duration::from_secs(10);
        while heard.lock().unwrap().len() < 2 && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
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
                Box::new(|_, _| panic!("no join asked for")),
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
            Box::new(|_, _| panic!("no join asked for")),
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
    fn game_request(link: &GameLink, n: u64, value: Value) -> Value {
        let env: BTreeMap<_, _> = link.env().into_iter().collect();
        let key = ring::hmac::Key::new(
            ring::hmac::HMAC_SHA256,
            &unhex(&env["ROMEVI_LAUNCHER_SECRET"]).unwrap(),
        );
        let payload = URL_SAFE_NO_PAD.encode(value.to_string());
        let proof = mac(&key, &format!("request:{n}:cc:{payload}"));
        let line = game_line(
            &env["ROMEVI_LAUNCHER_PIPE"],
            &format!("REQUEST {n} cc {proof} {payload}"),
        );
        let fields: Vec<&str> = line.split(' ').collect();
        assert_eq!(fields[0], "RESPONSE", "{line}");
        assert!(verify(
            &key,
            &format!("response:{n}:cc:{}", fields[2]),
            fields[3]
        ));
        serde_json::from_slice::<Value>(&URL_SAFE_NO_PAD.decode(fields[2]).unwrap()).unwrap()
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
                Box::new(|_, _| panic!("no join asked for")),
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
            Box::new(|_, _| panic!("no join asked for")),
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
            Box::new(|_, _| panic!("no join asked for")),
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
                Box::new(|_, _| panic!("no join asked for")),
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
    fn the_game_pipe_answers_pings_and_joins_only_its_server() {
        let server = FakeServer::start(true);
        let address = server.address.to_string();
        let key_hex = server.key_hex.clone();
        let link = GameLink::start_with(
            &address,
            SERVER_ID,
            Box::new(move |addr, server_id| {
                assert_eq!(server_id, SERVER_ID, "the portal hears which listed server");
                let signed = sign_in(addr, &key_hex, "portal-ticket")?;
                // Not Lease::open: the shared Discord state stays out of this test.
                let lease = Lease::open_with(
                    Sealed::new(&key_hex, LEASE_INFO)?,
                    addr,
                    &signed.ticket,
                    Box::new(|_| {}),
                )?;
                Ok((signed, Some(lease)))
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
        let request = |n: u64, value: Value| {
            let payload = URL_SAFE_NO_PAD.encode(value.to_string());
            let proof = mac(&key, &format!("request:{n}:bb:{payload}"));
            let line = game_line(&endpoint, &format!("REQUEST {n} bb {proof} {payload}"));
            let fields: Vec<&str> = line.split(' ').collect();
            assert_eq!(fields[0], "RESPONSE", "{line}");
            assert!(verify(
                &key,
                &format!("response:{n}:bb:{}", fields[2]),
                fields[3]
            ));
            serde_json::from_slice::<Value>(&URL_SAFE_NO_PAD.decode(fields[2]).unwrap()).unwrap()
        };
        let joined = request(
            1,
            json!({ "op": "join", "address": address, "role": "guest" }),
        );
        assert_eq!(joined["ok"], true, "{joined}");
        assert_eq!(
            joined["value"],
            json!({ "name": "Autumn_Leaf", "ticket": "t1.ab.cd.ef", "lease": "l1.lease" })
        );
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

    /// Against a real romevi-server (`cargo test -- --ignored`): `ROMEVI_E2E_SERVER` (host:port),
    /// `ROMEVI_E2E_TICKET` (a portal join ticket for it) and `ROMEVI_E2E_OTHER` (one for
    /// another server).
    #[test]
    #[ignore]
    fn against_a_real_server() {
        let address = resolve(&std::env::var("ROMEVI_E2E_SERVER").unwrap()).unwrap();
        let info = server_info(address).unwrap();
        assert!(info.sign_in && info.launcher, "{info:?}");
        let key = info.public_key.unwrap();
        let other = std::env::var("ROMEVI_E2E_OTHER").unwrap();
        assert!(sign_in(address, &key, &other)
            .unwrap_err()
            .contains("could not check"));
        let ticket = std::env::var("ROMEVI_E2E_TICKET").unwrap();
        let signed = sign_in(address, &key, &ticket).unwrap();
        assert_eq!(signed.name, "E2E_Player");
        assert!(
            sign_in(address, &key, &ticket)
                .unwrap_err()
                .contains("already used"),
            "a ticket is taken once"
        );
        let lease = Lease::open(address, &key, &signed.ticket).unwrap();
        std::thread::sleep(Duration::from_secs(5));
        assert!(!lease.lost());
        // The game's join, with the server's ticket and the lease.
        let mut game = connect(address).unwrap();
        let joined = exchange(
            &mut game,
            &format!("JOIN 10 guest Someone - {} {}", signed.ticket, lease.token),
        )
        .unwrap();
        assert!(joined.starts_with("JOINED "), "{joined}");
        drop(game);
        drop(lease);
    }
}
