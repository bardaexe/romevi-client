//! The player's ROME VI account, signed in through the portal.
//!
//! Signing in follows OAuth 2.0 for native apps (RFC 8252) with PKCE (RFC 7636, S256): the
//! launcher makes a random verifier, listens on `http://127.0.0.1:<port>/callback` and opens the
//! portal's `/launcher/authorize` page in the player's browser. The player signs in there however
//! they like and approves; the browser comes back to the loopback address with a one-time code,
//! which the launcher exchanges, with the verifier, for its own token. The player's password
//! never passes through the launcher.
//!
//! The token is kept in `%APPDATA%\romevi\account.json` (readable by this user only on Linux and
//! macOS), like a browser keeps its cookies. It works only on the portal's launcher endpoints:
//! sharing benchmark sessions, reading Dev numbers, and later joining servers. It never reaches
//! the window.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// How long the launcher waits for the browser to come back.
const WAIT: Duration = Duration::from_secs(5 * 60);
/// The longest request line or header the loopback listener reads.
const MAX_LINE: usize = 8192;

/// The account as the window shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Account {
    pub username: String,
    pub nickname: String,
    pub roles: Vec<String>,
    /// A confirmed email or a linked Google, Discord or Steam account: needed to share sessions.
    pub trusted: bool,
}

impl Account {
    pub fn developer(&self) -> bool {
        self.roles.iter().any(|r| r == "developer" || r == "admin")
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Saved {
    token: String,
    account: Account,
}

fn file() -> PathBuf {
    crate::settings_store::folder().join("account.json")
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
        crate::romevi::channels::set_developer_role(
            saved.as_ref().is_some_and(|s| s.account.developer()),
        );
        *slot = Some(saved);
    }
    slot.clone().flatten()
}

fn store(saved: Option<Saved>) {
    crate::romevi::channels::set_developer_role(
        saved.as_ref().is_some_and(|s| s.account.developer()),
    );
    match &saved {
        Some(s) => {
            let _ = std::fs::create_dir_all(crate::settings_store::folder());
            if let Ok(bytes) = serde_json::to_vec_pretty(s) {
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
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    f.write_all(bytes)
}

#[cfg(not(unix))]
fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, bytes)
}

/// The signed-in account, if any.
pub(crate) fn current() -> Option<Account> {
    load().map(|s| s.account)
}

/// The launcher's token, for the portal's launcher endpoints.
pub(crate) fn token() -> Option<String> {
    load().map(|s| s.token)
}

/// Forgets the sign-in here (after the portal said the token is no longer good).
pub(crate) fn forget() {
    store(None);
}

pub(crate) fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .user_agent(crate::brand::USER_AGENT)
        .try_proxy_from_env(true)
        .build()
}

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        let chars = chunk.len() + 1;
        for i in 0..chars {
            out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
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

/// The code from the browser's request to `/callback`, when its state is ours; None for any
/// other request (a favicon, a stray connection), which the caller answers and keeps waiting.
fn callback(stream: &mut TcpStream, state: &str) -> Option<Result<String, String>> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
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
    Some(
        pairs
            .get("code")
            .cloned()
            .ok_or_else(|| msg_str!("The portal did not sign the launcher in.").to_string()),
    )
}

#[derive(Deserialize)]
struct Issued {
    token: String,
    user: Account,
}

/// Signs in: opens the portal in the browser and waits (up to five minutes) for the player to
/// approve there. Blocks; call it off the window's thread and without the launcher's lock.
pub(crate) fn sign_in() -> Result<Account, String> {
    let verifier = base64url(&random(32)?);
    let state = base64url(&random(16)?);
    let listener =
        TcpListener::bind("127.0.0.1:0").map_err(|e| msg!("Could not start the sign-in: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let portal = crate::brand::portal_url();
    let mut page =
        url::Url::parse(&format!("{portal}/launcher/authorize")).map_err(|e| e.to_string())?;
    page.query_pairs_mut()
        .append_pair("challenge", &challenge(&verifier))
        .append_pair("redirect", &redirect)
        .append_pair("state", &state);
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
                match callback(&mut stream, &state) {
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
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100))
            }
            Err(e) => return Err(msg!("The sign-in stopped: {e}")),
        }
    };
    let device = format!("ROME VI launcher on {}", device_name());
    let response = agent()
        .post(&format!("{portal}/api/v1/launcher/token"))
        .send_json(serde_json::json!({ "code": code, "verifier": verifier, "redirect": redirect, "device": device }));
    let issued: Issued = match response {
        Ok(r) => r.into_json().map_err(|e| e.to_string())?,
        Err(ureq::Error::Status(_, r)) => return Err(portal_error(r)),
        Err(e) => return Err(msg!("Could not reach the ROME VI portal: {e}")),
    };
    store(Some(Saved {
        token: issued.token,
        account: issued.user.clone(),
    }));
    Ok(issued.user)
}

fn device_name() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        _ => "Linux",
    }
}

/// The portal's error message, or a sentence about the status.
pub(crate) fn portal_error(response: ureq::Response) -> String {
    let status = response.status();
    let message = response
        .into_json::<serde_json::Value>()
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_owned));
    message.unwrap_or_else(|| msg!("The ROME VI portal answered {status}."))
}

/// Asks the portal who the token belongs to, so roles and trust are current. A token the portal
/// no longer takes is forgotten; without a network the saved account stands.
pub(crate) fn refresh() -> Option<Account> {
    let token = token()?;
    match agent()
        .get(&format!(
            "{}/api/v1/launcher/me",
            crate::brand::portal_url()
        ))
        .set("Authorization", &format!("Bearer {token}"))
        .call()
    {
        Ok(r) => {
            if let Ok(account) = r.into_json::<Account>() {
                store(Some(Saved {
                    token,
                    account: account.clone(),
                }));
                return Some(account);
            }
            current()
        }
        Err(ureq::Error::Status(401, _)) => {
            forget();
            None
        }
        Err(_) => current(),
    }
}

/// Signs out here and on the portal (best effort: offline, the token lapses on its own).
pub(crate) fn sign_out() {
    if let Some(token) = token() {
        let _ = agent()
            .post(&format!(
                "{}/api/v1/launcher/logout",
                crate::brand::portal_url()
            ))
            .set("Authorization", &format!("Bearer {token}"))
            .call();
    }
    forget();
}

#[cfg(test)]
mod tests {
    use super::*;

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
                let mut s = TcpStream::connect(address).unwrap();
                write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
                let mut out = String::new();
                let _ = s.read_to_string(&mut out);
            })
        };
        let t = send("/callback?code=abc&state=ours");
        let (mut stream, _) = listener.accept().unwrap();
        assert_eq!(callback(&mut stream, "ours"), Some(Ok("abc".into())));
        answer(&mut stream, true);
        drop(stream);
        t.join().unwrap();
        let t = send("/callback?code=abc&state=theirs");
        let (mut stream, _) = listener.accept().unwrap();
        assert!(matches!(callback(&mut stream, "ours"), Some(Err(_))));
        drop(stream);
        t.join().unwrap();
        let t = send("/favicon.ico");
        let (mut stream, _) = listener.accept().unwrap();
        assert_eq!(callback(&mut stream, "ours"), None);
        drop(stream);
        t.join().unwrap();
    }
}
