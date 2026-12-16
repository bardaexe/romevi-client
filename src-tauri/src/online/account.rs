// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's ROME VI account, signed in through the portal's OAuth 2.0 server.
//!
//! The launcher is the portal's OAuth client `romevi-launcher` (a public client, scope
//! `launcher`), following OAuth 2.0 for native apps (RFC 8252) with PKCE (RFC 7636, S256): it
//! makes a random verifier, listens on `http://127.0.0.1:<port>/callback` and opens the portal's
//! `/oauth/authorize` page in the player's browser. The player signs in there and approves; the
//! browser comes back to the loopback address with a one-time code (and the portal's `iss`, RFC
//! 9207), which the launcher exchanges, with the verifier, for a one-hour access token and a
//! refresh token. The player's password never passes through the launcher.
//!
//! [`token`] hands out a live access token, refreshing it first when it is about to run out; the
//! refresh token rotates on every use. Both are kept in `%APPDATA%\romevi\account.json` (readable
//! by this user only on Linux and macOS), like a browser keeps its cookies. They work only on the
//! portal's launcher endpoints: sharing benchmark sessions, reading Dev numbers, joining servers
//! and getting the game its telemetry token. They never reach the window or the game.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// The portal's account API.
pub(crate) const ACCOUNT_HTTP: crate::net::http::Http = crate::net::http::Http::total(20)
    .connect(8)
    .proxy_from_env();

/// How long the launcher waits for the browser to come back.
const WAIT: Duration = Duration::from_secs(5 * 60);
/// The longest request line or header the loopback listener reads.
const MAX_LINE: usize = 8192;
/// The launcher's registration on the portal's OAuth server.
const CLIENT_ID: &str = "romevi-launcher";
const SCOPE: &str = "launcher";
/// An access token this close to running out is refreshed before use.
const REFRESH_MARGIN: u64 = 120;
/// How long the sign-in's callback waits for the browser's request line.
const CALLBACK_READ_TIMEOUT: Duration = Duration::from_secs(10);
/// How often the sign-in looks for the browser's callback.
const CALLBACK_POLL: Duration = Duration::from_millis(100);
/// Random bytes in the sign-in's PKCE verifier.
const VERIFIER_BYTES: usize = 32;
/// Random bytes in the sign-in's state.
const STATE_BYTES: usize = 16;
/// HTTP status: the sign-in is not (or no longer) valid.
const UNAUTHORIZED: u16 = 401;
/// HTTP status: no such thing on the portal.
const NOT_FOUND: u16 = 404;
/// HTTP status: the request clashes with the portal's state.
const CONFLICT: u16 = 409;
/// HTTP status: the portal asks this network to slow down.
const TOO_MANY_REQUESTS: u16 = 429;
/// HTTP status: the portal has the service turned off for now.
const SERVICE_UNAVAILABLE: u16 = 503;
/// HTTP's client errors: the request itself was refused.
const CLIENT_ERRORS: std::ops::Range<u16> = 400..500;

/// The account as the window shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Account {
    pub username: String,
    pub nickname: String,
    pub roles: Vec<String>,
    /// A confirmed email: needed to share sessions.
    pub trusted: bool,
}

impl Account {
    pub fn developer(&self) -> bool {
        self.roles.iter().any(|r| r == "developer" || r == "admin")
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Saved {
    access_token: String,
    refresh_token: String,
    /// When the access token runs out, in seconds since 1970.
    expires_at: u64,
    account: Account,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn file() -> PathBuf {
    crate::settings::store::folder().join("account.json")
}

fn state() -> &'static Mutex<Option<Option<Saved>>> {
    static STATE: Mutex<Option<Option<Saved>>> = Mutex::new(None);
    &STATE
}

fn load() -> Option<Saved> {
    let mut slot = state().lock().unwrap();
    if slot.is_none() {
        let saved = std::fs::read(file())
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Saved>(&bytes).ok());
        crate::online::channels::set_developer_role(
            saved.as_ref().is_some_and(|s| s.account.developer()),
        );
        *slot = Some(saved);
    }
    slot.clone().flatten()
}

fn store(saved: Option<Saved>) {
    crate::online::channels::set_developer_role(
        saved.as_ref().is_some_and(|s| s.account.developer()),
    );
    match &saved {
        Some(stored) => {
            let _ = std::fs::create_dir_all(crate::settings::store::folder());
            if let Ok(bytes) = serde_json::to_vec_pretty(stored) {
                let _ = write_private(&file(), &bytes);
            }
        }
        None => {
            let _ = std::fs::remove_file(file());
        }
    }
    *state().lock().unwrap() = Some(saved);
}

#[cfg(unix)]
fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)
}

#[cfg(not(unix))]
fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, bytes)
}

/// The signed-in account, if any.
pub(crate) fn current() -> Option<Account> {
    load().map(|s| s.account)
}

/// A live access token for the portal's launcher endpoints, refreshed first when it is about to
/// run out. None when signed out, or when the portal ended the sign-in (then it is forgotten).
/// Offline, the saved token is returned as it is. Blocks on the network when refreshing.
pub(crate) fn token() -> Option<String> {
    // One refresh at a time: the refresh token rotates, and using an old one ends the sign-in.
    static REFRESHING: Mutex<()> = Mutex::new(());
    let _turn = REFRESHING.lock().unwrap_or_else(|e| e.into_inner());
    let saved = load()?;
    if saved.expires_at > now() + REFRESH_MARGIN {
        return Some(saved.access_token);
    }
    match token_request(&[
        ("grant_type", "refresh_token"),
        ("client_id", CLIENT_ID),
        ("refresh_token", &saved.refresh_token),
    ]) {
        Ok(issued) => {
            let access = issued.access_token.clone();
            store(Some(Saved {
                access_token: issued.access_token,
                refresh_token: issued.refresh_token,
                expires_at: now() + issued.expires_in,
                account: saved.account,
            }));
            Some(access)
        }
        Err(TokenError::Refused(_)) => {
            forget();
            None
        }
        Err(TokenError::Unreachable(_)) => Some(saved.access_token),
    }
}

/// Forgets the sign-in here (after the portal said the token is no longer good).
pub(crate) fn forget() {
    store(None);
}

pub(crate) fn agent() -> ureq::Agent {
    ACCOUNT_HTTP.agent()
}

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    /// Base64 turns each group of this many bytes into [`GROUP_CHARS`] characters.
    const GROUP_BYTES: usize = 3;
    /// Characters a full group of bytes becomes.
    const GROUP_CHARS: usize = 4;
    /// Bits one character holds.
    const CHAR_BITS: usize = 6;
    /// The bits of one character.
    const CHAR_MASK: u32 = (1 << CHAR_BITS) - 1;
    let mut out = String::with_capacity(bytes.len().div_ceil(GROUP_BYTES) * GROUP_CHARS);
    for chunk in bytes.chunks(GROUP_BYTES) {
        let mut padded = [0u8; 4];
        padded[1..=chunk.len()].copy_from_slice(chunk);
        let group = u32::from_be_bytes(padded);
        let chars = chunk.len() + 1;
        for i in 0..chars {
            let shift = (GROUP_CHARS - 1 - i) * CHAR_BITS;
            out.push(ALPHABET[(group >> shift & CHAR_MASK) as usize] as char);
        }
    }
    out
}

fn random(len: usize) -> Result<Vec<u8>, String> {
    use ring::rand::SecureRandom;
    let mut bytes = vec![0u8; len];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| msg_str!("Could not start the sign-in.").to_string())?;
    Ok(bytes)
}

/// The PKCE challenge for `verifier`: base64url(SHA-256(verifier)).
fn challenge(verifier: &str) -> String {
    base64url(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes()).as_ref())
}

/// What the browser is shown when it comes back.
fn answer(stream: &mut TcpStream, ok: bool) {
    let (title, text) = if ok {
        (
            "Signed in",
            "The ROME VI launcher is signed in. You can close this tab.",
        )
    } else {
        (
            "Not signed in",
            "The sign-in did not finish. Go back to the ROME VI launcher and try again.",
        )
    };
    let body = format!(
        "<!doctype html><meta charset=utf-8><title>{title}</title>\
         <body style=\"font-family:system-ui,sans-serif;background:#0b0b0f;color:#eee;display:grid;place-items:center;height:100vh;margin:0\">\
         <p>{text}</p>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// The code from the browser's request to `/callback`, when its state and issuer are ours; None
/// for any other request (a favicon, a stray connection), which the caller answers and keeps
/// waiting.
fn callback(stream: &mut TcpStream, state: &str, issuer: &str) -> Option<Result<String, String>> {
    let _ = stream.set_read_timeout(Some(CALLBACK_READ_TIMEOUT));
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader
        .by_ref()
        .take(MAX_LINE as u64)
        .read_line(&mut line)
        .ok()?;
    let target = line.strip_prefix("GET ")?.split(' ').next()?;
    let url = url::Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    if url.path() != "/callback" {
        return None;
    }
    let pairs: std::collections::BTreeMap<String, String> =
        url.query_pairs().into_owned().collect();
    if pairs.get("state").map(String::as_str) != Some(state) {
        return Some(Err(msg_str!(
            "The sign-in came back for another request. Try again."
        )
        .to_string()));
    }
    // RFC 9207: the answer names who sent it. Absent or another server: not ours.
    if pairs.get("iss").map(|i| i.trim_end_matches('/')) != Some(issuer.trim_end_matches('/')) {
        return Some(Err(msg_str!(
            "The sign-in came back from another site. Try again."
        )
        .to_string()));
    }
    if let Some(error) = pairs.get("error") {
        return Some(Err(if error == "access_denied" {
            msg_str!("The sign-in was declined in the browser.").to_string()
        } else {
            let detail = pairs.get("error_description").unwrap_or(error);
            msg!("The ROME VI portal refused the sign-in: {detail}")
        }));
    }
    Some(
        pairs
            .get("code")
            .cloned()
            .ok_or_else(|| msg_str!("The portal did not sign the launcher in.").to_string()),
    )
}

/// The token endpoint's answer (RFC 6749 §5.1).
#[derive(Deserialize)]
struct Issued {
    access_token: String,
    refresh_token: String,
    expires_in: u64,
}

enum TokenError {
    /// The portal said no (`invalid_grant`: the sign-in ended).
    Refused(String),
    /// No answer: offline, or the portal is down.
    Unreachable(String),
}

impl TokenError {
    fn text(self) -> String {
        match self {
            Self::Refused(text) | Self::Unreachable(text) => text,
        }
    }
}

/// A form-encoded request to the portal's token endpoint.
fn token_request(form: &[(&str, &str)]) -> Result<Issued, TokenError> {
    let response = agent()
        .post(&format!(
            "{}/api/v1/oauth/token",
            crate::core::brand::portal_url()
        ))
        .send_form(form);
    match response {
        Ok(response) => response
            .into_json::<Issued>()
            .map_err(|e| TokenError::Unreachable(e.to_string())),
        Err(ureq::Error::Status(status, response))
            if CLIENT_ERRORS.contains(&status) && status != TOO_MANY_REQUESTS =>
        {
            Err(TokenError::Refused(portal_error(response)))
        }
        Err(ureq::Error::Status(_, response)) => {
            Err(TokenError::Unreachable(portal_error(response)))
        }
        Err(error) => Err(TokenError::Unreachable(msg!(
            "Could not reach the ROME VI portal: {e}",
            e = error
        ))),
    }
}

/// Why [`who`] has no account.
enum Who {
    /// The portal no longer takes the token.
    SignedOut,
    /// Anything else: a sentence for the player.
    Failed(String),
}

/// Who an access token speaks for.
fn who(access_token: &str) -> Result<Account, Who> {
    let response = agent()
        .get(&format!(
            "{}/api/v1/launcher/me",
            crate::core::brand::portal_url()
        ))
        .set("Authorization", &format!("Bearer {access_token}"))
        .call();
    match response {
        Ok(response) => response
            .into_json::<Account>()
            .map_err(|e| Who::Failed(e.to_string())),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => Err(Who::SignedOut),
        Err(ureq::Error::Status(_, response)) => Err(Who::Failed(portal_error(response))),
        Err(error) => Err(Who::Failed(msg!(
            "Could not reach the ROME VI portal: {e}",
            e = error
        ))),
    }
}

/// Signs in: opens the portal in the browser and waits (up to five minutes) for the player to
/// approve there. Blocks; call it off the window's thread and without the launcher's lock.
pub(crate) fn sign_in() -> Result<Account, String> {
    let verifier = base64url(&random(VERIFIER_BYTES)?);
    let state = base64url(&random(STATE_BYTES)?);
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|error| msg!("Could not start the sign-in: {e}", e = error))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let portal = crate::core::brand::portal_url();
    let mut page =
        url::Url::parse(&format!("{portal}/oauth/authorize")).map_err(|e| e.to_string())?;
    page.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", CLIENT_ID)
        .append_pair("redirect_uri", &redirect)
        .append_pair("code_challenge", &challenge(&verifier))
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", &state)
        .append_pair("scope", SCOPE);
    crate::platform::open_url(page.as_str())?;

    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let started = Instant::now();
    let code = loop {
        if started.elapsed() > WAIT {
            return Err(msg_str!("The sign-in timed out. Try again.").into());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                match callback(&mut stream, &state, &portal) {
                    Some(Ok(code)) => {
                        answer(&mut stream, true);
                        break code;
                    }
                    Some(Err(error)) => {
                        answer(&mut stream, false);
                        return Err(error);
                    }
                    None => {
                        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(CALLBACK_POLL)
            }
            Err(error) => return Err(msg!("The sign-in stopped: {e}", e = error)),
        }
    };
    let device = format!("ROME VI launcher on {}", device_name());
    let issued = token_request(&[
        ("grant_type", "authorization_code"),
        ("client_id", CLIENT_ID),
        ("code", &code),
        ("redirect_uri", &redirect),
        ("code_verifier", &verifier),
        ("device", &device),
    ])
    .map_err(TokenError::text)?;
    let account = match who(&issued.access_token) {
        Ok(account) => account,
        Err(Who::SignedOut) => {
            return Err(msg_str!("The ROME VI portal did not sign the launcher in.").into())
        }
        Err(Who::Failed(text)) => return Err(text),
    };
    store(Some(Saved {
        access_token: issued.access_token,
        refresh_token: issued.refresh_token,
        expires_at: now() + issued.expires_in,
        account: account.clone(),
    }));
    Ok(account)
}

fn device_name() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        _ => "Linux",
    }
}

/// The portal's error message (the API's `error.message`, or OAuth's `error_description`), or
/// a sentence about the status.
pub(crate) fn portal_error(response: ureq::Response) -> String {
    let status = response.status();
    let message = response
        .into_json::<serde_json::Value>()
        .ok()
        .and_then(|value| {
            value["error"]["message"]
                .as_str()
                .or_else(|| value["error_description"].as_str())
                .map(str::to_owned)
        });
    message.unwrap_or_else(|| msg!("The ROME VI portal answered {status}."))
}

/// Asks the portal who the token belongs to, so roles and trust are current. A token the portal
/// no longer takes is forgotten; without a network the saved account stands.
pub(crate) fn refresh() -> Option<Account> {
    let token = token()?;
    match who(&token) {
        Ok(account) => {
            if let Some(saved) = load() {
                store(Some(Saved {
                    account: account.clone(),
                    ..saved
                }));
            }
            Some(account)
        }
        Err(Who::SignedOut) => {
            forget();
            None
        }
        Err(Who::Failed(_)) => current(),
    }
}

/// A one-minute join ticket from the portal for the game server whose sign-in key is
/// `audience` (64 hex, from its `PUBLIC 1` answer). Only that server takes it, once; the server
/// never sees the launcher's own tokens. `server` is the server's portal id when the player chose
/// a listed server (empty for one on this PC): the portal starts the player's play session there,
/// which lets that server ask for their profile (profiles.rs). Blocks on the network.
///
/// With `server`, the answer also names that server's key (64 hex, `key`), read from its live
/// lease at that moment: the launcher and the game connect with it pinned, and the ticket carries
/// it too, so only the server with that key takes it. It is null without `server`, while the
/// server is not running, and for a server too old to speak QUIC.
pub(crate) fn join_ticket(audience: &str, server: &str) -> Result<JoinTicket, String> {
    let token = token()
        .ok_or_else(|| msg_str!("Sign in to your ROME VI account to play online.").to_string())?;
    let response = agent()
        .post(&format!(
            "{}/api/v1/launcher/join",
            crate::core::brand::portal_url()
        ))
        .set("Authorization", &format!("Bearer {token}"))
        .send_json(join_body(audience, server));
    match response {
        Ok(response) => response
            .into_json::<JoinTicket>()
            .map_err(|e| e.to_string()),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            forget();
            Err(msg_str!("Your sign-in has ended. Sign in again to play online.").into())
        }
        Err(ureq::Error::Status(_, response)) => Err(portal_error(response)),
        Err(error) => Err(msg!("Could not reach the ROME VI portal: {e}", e = error)),
    }
}

/// The portal's answer to `POST /launcher/join`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct JoinTicket {
    pub ticket: String,
    /// The server's key (64 hex) when the portal vouches for one ([`join_ticket`]).
    #[serde(default)]
    pub key: Option<String>,
}

/// `POST /launcher/join`'s body: the server's id only when it is one the portal lists (portals
/// before profile sharing ignore it).
fn join_body(audience: &str, server: &str) -> serde_json::Value {
    let mut body = serde_json::json!({ "audience": audience });
    if let Some(id) = super::servers::server_id(server) {
        body["server"] = id.into();
    }
    body
}

/// A profile request the player is being asked about (`GET /api/v1/launcher/profile-requests/{id}`,
/// profiles.rs): `{id, server: {id, name}, fields, email_verified, expires_in}`; none when it was
/// answered or expired, or is not this player's. Blocks on the network.
pub(crate) fn profile_request(id: &str) -> Result<Option<serde_json::Value>, String> {
    let token = token()
        .ok_or_else(|| msg_str!("Sign in to your ROME VI account to play online.").to_string())?;
    let response = agent()
        .get(&format!(
            "{}/api/v1/launcher/profile-requests/{id}",
            crate::core::brand::portal_url()
        ))
        .set("Authorization", &format!("Bearer {token}"))
        .call();
    match response {
        Ok(response) => response.into_json().map(Some).map_err(|e| e.to_string()),
        Err(ureq::Error::Status(NOT_FOUND | CONFLICT, _)) => Ok(None),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            forget();
            Err(msg_str!("Your sign-in has ended. Sign in again to play online.").into())
        }
        Err(ureq::Error::Status(_, response)) => Err(portal_error(response)),
        Err(error) => Err(msg!("Could not reach the ROME VI portal: {e}", e = error)),
    }
}

/// The player's answer to profile request `id` (`{share, never_ask, dismiss}`). One already
/// answered or expired takes no answer, and that is no error. Blocks on the network.
pub(crate) fn answer_profile_request(id: &str, body: &serde_json::Value) -> Result<(), String> {
    let token = token()
        .ok_or_else(|| msg_str!("Sign in to your ROME VI account to play online.").to_string())?;
    let response = agent()
        .post(&format!(
            "{}/api/v1/launcher/profile-requests/{id}",
            crate::core::brand::portal_url()
        ))
        .set("Authorization", &format!("Bearer {token}"))
        .send_json(body.clone());
    match response {
        Ok(_) | Err(ureq::Error::Status(NOT_FOUND | CONFLICT, _)) => Ok(()),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            forget();
            Err(msg_str!("Your sign-in has ended. Sign in again to play online.").into())
        }
        Err(ureq::Error::Status(_, response)) => Err(portal_error(response)),
        Err(error) => Err(msg!("Could not reach the ROME VI portal: {e}", e = error)),
    }
}

/// A problem report the player read and chose to send: a bug ticket to ROME VI support on the
/// portal, in their name. Answers the ticket's number and its page. Blocks on the network.
pub(crate) fn send_report(subject: &str, body: &str) -> Result<(i64, String), String> {
    #[derive(Deserialize)]
    struct Sent {
        number: i64,
        url: String,
    }
    let token = token()
        .ok_or_else(|| msg_str!("Sign in to your ROME VI account to send a report.").to_string())?;
    let response = agent()
        .post(&format!(
            "{}/api/v1/launcher/reports",
            crate::core::brand::portal_url()
        ))
        .set("Authorization", &format!("Bearer {token}"))
        .send_json(serde_json::json!({ "subject": subject, "body": body }));
    match response {
        Ok(response) => response
            .into_json::<Sent>()
            .map(|s| (s.number, s.url))
            .map_err(|e| e.to_string()),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            forget();
            Err(msg_str!("Your sign-in has ended. Sign in again to send a report.").into())
        }
        Err(ureq::Error::Status(_, response)) => Err(portal_error(response)),
        Err(error) => Err(msg!("Could not reach the ROME VI portal: {e}", e = error)),
    }
}

/// Why the portal gave no telemetry token ([`telemetry_token`]).
#[derive(Debug, PartialEq)]
pub(crate) enum TelemetryRefused {
    /// `503 telemetry_disabled`: this portal records no telemetry (the portal's message).
    Disabled(String),
    /// The portal no longer takes the sign-in (`401`); it is forgotten here.
    SignedOut,
    /// Not signed in, the portal said no, or it could not be reached: a sentence.
    Failed(String),
}

/// A telemetry token for the signed-in player on the game server whose portal id is `server`
/// (romevi-portal `docs/telemetry.md`): the portal's `{token, expires_in, url}`, unchanged, for
/// the game to send its telemetry with. It is good for nothing else; the launcher passes it to
/// the game and neither keeps nor logs it. Blocks on the network.
pub(crate) fn telemetry_token(server: &str) -> Result<serde_json::Value, TelemetryRefused> {
    let token = token().ok_or_else(|| {
        TelemetryRefused::Failed(msg_str!("Sign in to your ROME VI account to play online.").into())
    })?;
    let answer = ask_telemetry(&agent(), &crate::core::brand::portal_url(), &token, server);
    if answer == Err(TelemetryRefused::SignedOut) {
        forget();
    }
    answer
}

/// `POST {portal}/api/v1/launcher/telemetry {server}` with the access token `access`.
fn ask_telemetry(
    agent: &ureq::Agent,
    portal: &str,
    access: &str,
    server: &str,
) -> Result<serde_json::Value, TelemetryRefused> {
    let response = agent
        .post(&format!("{portal}/api/v1/launcher/telemetry"))
        .set("Authorization", &format!("Bearer {access}"))
        .send_json(serde_json::json!({ "server": server }));
    match response {
        Ok(response) => {
            let value: serde_json::Value = response
                .into_json()
                .map_err(|e| TelemetryRefused::Failed(e.to_string()))?;
            let complete = value["token"].as_str().is_some_and(|t| !t.is_empty())
                && value["expires_in"].as_u64().is_some()
                && value["url"].as_str().is_some_and(|u| !u.is_empty());
            if complete {
                Ok(value)
            } else {
                Err(TelemetryRefused::Failed(
                    msg_str!("The ROME VI portal gave no telemetry token.").into(),
                ))
            }
        }
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => Err(TelemetryRefused::SignedOut),
        Err(ureq::Error::Status(status, response)) => {
            let body = response
                .into_json::<serde_json::Value>()
                .unwrap_or_default();
            let message = body["error"]["message"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| msg!("The ROME VI portal answered {status}."));
            if status == SERVICE_UNAVAILABLE && body["error"]["code"] == "telemetry_disabled" {
                Err(TelemetryRefused::Disabled(message))
            } else {
                Err(TelemetryRefused::Failed(message))
            }
        }
        Err(error) => Err(TelemetryRefused::Failed(msg!(
            "Could not reach the ROME VI portal: {e}",
            e = error
        ))),
    }
}

/// Signs out here and on the portal, revoking the refresh token (RFC 7009), which ends the
/// access token with it. Best effort: offline, the sign-in lapses on its own.
pub(crate) fn sign_out() {
    if let Some(saved) = load() {
        let _ = agent()
            .post(&format!(
                "{}/api/v1/oauth/revoke",
                crate::core::brand::portal_url()
            ))
            .send_form(&[
                ("token", saved.refresh_token.as_str()),
                ("client_id", CLIENT_ID),
            ]);
    }
    forget();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_join_names_the_listed_server_only() {
        let key = "ab".repeat(32);
        assert_eq!(
            join_body(&key, "0193B7D2-4C1E-7A00-8F00-00000000BEEF"),
            serde_json::json!({ "audience": key, "server": "0193b7d2-4c1e-7a00-8f00-00000000beef" })
        );
        // A server on this PC has no portal id: the portal is not told one.
        assert_eq!(join_body(&key, ""), serde_json::json!({ "audience": key }));
        assert_eq!(
            join_body(&key, "local-abcdef"),
            serde_json::json!({ "audience": key })
        );
    }

    #[test]
    fn the_join_answer_names_the_server_key_or_null() {
        let key = "3f".repeat(32);
        let answer: JoinTicket = serde_json::from_value(
            serde_json::json!({ "ticket": "j.1", "expires_in": 60, "key": key }),
        )
        .unwrap();
        assert_eq!(answer.ticket, "j.1");
        assert_eq!(answer.key.as_deref(), Some(key.as_str()));
        // No server named, not running, or too old for QUIC: null.
        let answer: JoinTicket = serde_json::from_value(
            serde_json::json!({ "ticket": "j.2", "expires_in": 60, "key": null }),
        )
        .unwrap();
        assert_eq!(answer.key, None);
        // A portal from before server keys.
        let answer: JoinTicket =
            serde_json::from_value(serde_json::json!({ "ticket": "j.3", "expires_in": 60 }))
                .unwrap();
        assert_eq!(answer.key, None);
    }

    #[test]
    fn base64url_matches_the_rfc() {
        assert_eq!(base64url(b""), "");
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foo"), "Zm9v");
        assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
    }

    #[test]
    fn the_challenge_is_the_rfc_7636_example() {
        // RFC 7636, appendix B.
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn a_verifier_is_43_characters() {
        assert_eq!(base64url(&random(32).unwrap()).len(), 43);
    }

    #[test]
    fn the_callback_takes_only_our_state() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let send = |path: &'static str| {
            std::thread::spawn(move || {
                let mut stream = TcpStream::connect(address).unwrap();
                write!(stream, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
                let mut out = String::new();
                let _ = stream.read_to_string(&mut out);
            })
        };
        const PORTAL: &str = "https://portal.romevi.net";
        let check = |path: &'static str| {
            let sender = send(path);
            let (mut stream, _) = listener.accept().unwrap();
            let got = callback(&mut stream, "ours", PORTAL);
            answer(&mut stream, matches!(got, Some(Ok(_))));
            drop(stream);
            sender.join().unwrap();
            got
        };
        assert_eq!(
            check("/callback?code=abc&state=ours&iss=https%3A%2F%2Fportal.romevi.net"),
            Some(Ok("abc".into()))
        );
        // Another request's state, another issuer, or none.
        assert!(matches!(
            check("/callback?code=abc&state=theirs&iss=https%3A%2F%2Fportal.romevi.net"),
            Some(Err(_))
        ));
        assert!(matches!(
            check("/callback?code=abc&state=ours&iss=https%3A%2F%2Fevil.example"),
            Some(Err(_))
        ));
        assert!(matches!(
            check("/callback?code=abc&state=ours"),
            Some(Err(_))
        ));
        // Declined in the browser.
        assert!(matches!(
            check("/callback?error=access_denied&state=ours&iss=https%3A%2F%2Fportal.romevi.net"),
            Some(Err(e)) if e.contains("declined")
        ));
        assert_eq!(check("/favicon.ico"), None);
    }

    /// A portal that answers one request with `status` and `body`; the thread returns the
    /// request it read (head and body).
    fn one_answer(
        status: &'static str,
        body: &'static str,
    ) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let portal = format!("http://{}", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let mut request = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some((name, value)) = line.split_once(':') {
                    if name.eq_ignore_ascii_case("content-length") {
                        length = value.trim().parse().unwrap();
                    }
                }
                request.push_str(&line);
                if line == "\r\n" || line.is_empty() {
                    break;
                }
            }
            let mut content = vec![0; length];
            reader.read_exact(&mut content).unwrap();
            request.push_str(&String::from_utf8(content).unwrap());
            write!(
                reader.get_mut(),
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            request
        });
        (portal, thread)
    }

    #[test]
    fn a_telemetry_token_is_asked_for_with_the_access_token_and_passed_on() {
        const SERVER: &str = "0193b7d2-4c1e-7a00-8f00-00000000beef";
        let agent = ureq::AgentBuilder::new().build();
        let (portal, heard) = one_answer(
            "200 OK",
            r#"{"token":"tt.1","expires_in":3600,"url":"https://api.romevi.net/api/v1/telemetry/batches"}"#,
        );
        let got = ask_telemetry(&agent, &portal, "romevi_at_abc", SERVER).unwrap();
        assert_eq!(
            got,
            serde_json::json!({ "token": "tt.1", "expires_in": 3600,
                "url": "https://api.romevi.net/api/v1/telemetry/batches" })
        );
        let request = heard.join().unwrap();
        assert!(
            request.starts_with("POST /api/v1/launcher/telemetry HTTP/1.1\r\n"),
            "{request}"
        );
        assert!(
            request
                .lines()
                .any(|l| l.eq_ignore_ascii_case("authorization: Bearer romevi_at_abc")),
            "{request}"
        );
        let body = request.rsplit("\r\n\r\n").next().unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(body).unwrap(),
            serde_json::json!({ "server": SERVER })
        );

        // An answer without a token is no token.
        let (portal, heard) = one_answer("200 OK", r#"{"expires_in":3600}"#);
        assert!(matches!(
            ask_telemetry(&agent, &portal, "romevi_at_abc", SERVER),
            Err(TelemetryRefused::Failed(_))
        ));
        heard.join().unwrap();
    }

    #[test]
    fn the_portals_telemetry_refusals() {
        let agent = ureq::AgentBuilder::new().build();
        let ask = |status: &'static str, body: &'static str| {
            let (portal, heard) = one_answer(status, body);
            let got = ask_telemetry(&agent, &portal, "romevi_at_abc", "s");
            heard.join().unwrap();
            got
        };
        assert_eq!(
            ask(
                "503 Service Unavailable",
                r#"{"error":{"code":"telemetry_disabled","message":"telemetry is turned off on this portal"}}"#
            ),
            Err(TelemetryRefused::Disabled(
                "telemetry is turned off on this portal".into()
            ))
        );
        assert_eq!(
            ask(
                "401 Unauthorized",
                r#"{"error":{"code":"unauthorized","message":"sign in"}}"#
            ),
            Err(TelemetryRefused::SignedOut)
        );
        assert_eq!(
            ask(
                "400 Bad Request",
                r#"{"error":{"code":"unknown_server","message":"no server has this id"}}"#
            ),
            Err(TelemetryRefused::Failed("no server has this id".into()))
        );
        // Another 503 is not "turned off".
        assert_eq!(
            ask("503 Service Unavailable", "{}"),
            Err(TelemetryRefused::Failed(
                "The ROME VI portal answered 503.".into()
            ))
        );
        // Nobody listening.
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let portal = format!("http://{}", closed.local_addr().unwrap());
        drop(closed);
        assert!(matches!(
            ask_telemetry(&agent, &portal, "romevi_at_abc", "s"),
            Err(TelemetryRefused::Failed(e)) if e.starts_with("Could not reach")
        ));
    }
}
