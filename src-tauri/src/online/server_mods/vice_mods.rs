// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Mods from Vice Mods, which hands files to signed-in people only: the player signs in at Vice Mods in
//! their own browser (OAuth with PKCE, back to this PC's loopback address), and the launcher asks for one
//! file at a time with what came of it.
//!
//! **Off** until the portal's signed list both names the source in `sources_on` and carries ROME VI's
//! registration there ([`super::blocked::SignIn`]); nothing is asked of the player before. The addresses
//! of that registration are taken only at Vice Mods and at the host its sign-in runs on.
//!
//! The tokens are kept as ROME VI's own sign-in is ([`crate::online::kept`]). They go to those hosts and
//! nowhere else: not to a server, the portal or the game, and into no log.

use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

use super::addresses::{checked, is_vice_mods};
use super::blocked::{Blocked, SignIn, VICE_MODS};
use super::listing::{Row, ViceModsFile};
use crate::net::http::Http;
use crate::online::kept::{base64url, challenge, sealed, unsealed};

pub(crate) const SIGN_IN_HTTP: Http = Http::total(20).connect(10).redirects(0);
/// Where Vice Mods' sign-in runs.
const SIGN_IN_HOST: &str = "api.workos.com";
const DOWNLOADS: &str = "https://api.vicemods6.com/v1/downloads";
/// The file with the tokens, beside the account's.
const FILE: &str = "vicemods-sign-in.json";
/// How long the launcher waits for the browser to come back, and how often it looks.
const WAIT: Duration = Duration::from_secs(5 * 60);
const LOOK: Duration = Duration::from_millis(100);
/// How long the browser may take for its request line, and the longest one read.
const REQUEST_WITHIN: Duration = Duration::from_secs(5);
const MAX_LINE: u64 = 8192;
/// Random bytes of the verifier and of the state.
const VERIFIER_BYTES: usize = 32;
const STATE_BYTES: usize = 16;
/// A token this close to its end, in seconds, is renewed first.
const MARGIN: u64 = 120;
/// How long a token holds when the answer does not say, in seconds.
const UNSAID: u64 = 300;
const UNAUTHORIZED: u16 = 401;

/// The sign-in as it is kept, the tokens wrapped for this user.
#[derive(Clone, Serialize, Deserialize)]
struct Kept {
    /// The registration it was made with: another one signs in anew.
    client_id: String,
    access: String,
    refresh: Option<String>,
    ends: u64,
}

/// The token endpoint's answer.
#[derive(Deserialize)]
struct Issued {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
}

/// Vice Mods' answer for one file.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ticket {
    url: String,
    sha256: String,
    size_bytes: u64,
}

fn sign_in_host(host: &str) -> bool {
    host == SIGN_IN_HOST || is_vice_mods(host)
}

/// ROME VI's registration, while `list` turns the source on and its addresses are where they may be.
pub(super) fn registration(list: &Blocked) -> Result<SignIn, String> {
    if let Some(why) = list.off(VICE_MODS) {
        return Err(why);
    }
    let sign_in = list.vicemods.clone();
    let fit = sign_in.filter(|one| {
        !one.client_id.is_empty()
            && checked(&one.authorize_url, sign_in_host).is_some()
            && checked(&one.token_url, sign_in_host).is_some()
    });
    fit.ok_or_else(super::blocked::vice_mods_off)
}

fn file() -> std::path::PathBuf {
    crate::online::account::folder().join(FILE)
}

fn read(path: &Path) -> Option<Kept> {
    let kept: Kept = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let refresh = match &kept.refresh {
        Some(refresh) => Some(unsealed(refresh)?),
        None => None,
    };
    Some(Kept {
        access: unsealed(&kept.access)?,
        refresh,
        ..kept
    })
}

fn keep(path: &Path, kept: &Kept) {
    let wrapped = Kept {
        access: sealed(&kept.access),
        refresh: kept.refresh.as_deref().map(sealed),
        ..kept.clone()
    };
    if let Ok(bytes) = serde_json::to_vec(&wrapped) {
        let _ = crate::platform::write_private(path, &bytes);
    }
}

/// Whether the player is signed in at Vice Mods here.
pub(crate) fn signed_in() -> bool {
    file().is_file()
}

/// Settings: signs the launcher out of Vice Mods; the next mod from there asks for it again.
pub(crate) fn sign_out() {
    let _ = std::fs::remove_file(file());
}

fn random<const N: usize>() -> Result<String, String> {
    crate::online::sign_in::random::<N>()
        .map(|bytes| base64url(&bytes))
        .map_err(|_| msg_str!("Could not start the sign-in.").to_owned())
}

fn failed(error: ureq::Error) -> String {
    match error {
        // Never the answer's text: it may hold what was sent.
        ureq::Error::Status(status, _) => msg!("Vice Mods answered {status}."),
        ureq::Error::Transport(_) => msg_str!("Vice Mods cannot be reached right now.").into(),
    }
}

fn issued(token_url: &str, client_id: &str, form: &[(&str, &str)]) -> Result<Kept, String> {
    let answer = SIGN_IN_HTTP.agent().post(token_url).send_form(form);
    let issued: Issued = answer
        .map_err(failed)?
        .into_json()
        .map_err(|_| msg_str!("Vice Mods did not sign you in. Try again.").to_owned())?;
    Ok(Kept {
        client_id: client_id.to_owned(),
        access: issued.access_token,
        refresh: issued.refresh_token,
        ends: super::now().saturating_add(issued.expires_in.unwrap_or(UNSAID)),
    })
}

/// The code of the browser's request, when its state is ours; none for any other request.
fn code_of(stream: &mut TcpStream, state: &str) -> Option<Result<String, String>> {
    let _ = stream.set_read_timeout(Some(REQUEST_WITHIN));
    let mut line = String::new();
    let mut reader = BufReader::new(stream.try_clone().ok()?).take(MAX_LINE);
    reader.read_line(&mut line).ok()?;
    let target = line.strip_prefix("GET ")?.split(' ').next()?;
    let url = url::Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    if url.path() != "/callback" {
        return None;
    }
    let said = |key: &str| {
        let mut pairs = url.query_pairs();
        pairs.find(|(k, _)| k == key).map(|(_, v)| v.into_owned())
    };
    // One of another sign-in, or of a page that only guesses, ends nothing.
    if said("state").as_deref() != Some(state) {
        return None;
    }
    Some(said("code").ok_or_else(|| {
        msg_str!("You did not sign in at Vice Mods, so its mods cannot be downloaded.").to_owned()
    }))
}

fn tell_browser(stream: &mut TcpStream, found: bool) {
    let (status, text) = if found {
        ("200 OK", "You can close this tab and go back to ROME VI.")
    } else {
        ("404 Not Found", "")
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
}

/// Signs the player in with `open`, which shows them a page in their own browser.
fn sign_in(
    registration: &SignIn,
    open: &dyn Fn(&str) -> Result<(), String>,
    stopped: &dyn Fn() -> bool,
) -> Result<Kept, String> {
    let (verifier, state) = (random::<VERIFIER_BYTES>()?, random::<STATE_BYTES>()?);
    let not_started = |error: std::io::Error| msg!("Could not start the sign-in: {error}");
    let listener = TcpListener::bind("127.0.0.1:0").map_err(not_started)?;
    let port = listener.local_addr().map_err(not_started)?.port();
    listener.set_nonblocking(true).map_err(not_started)?;
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let mut page = url::Url::parse(&registration.authorize_url).map_err(|e| e.to_string())?;
    page.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &registration.client_id)
        .append_pair("redirect_uri", &redirect)
        .append_pair("code_challenge", &challenge(&verifier))
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", &state);
    open(page.as_str())?;
    let since = Instant::now();
    let code = loop {
        if stopped() {
            return Err(crate::net::transfer::STOPPED.into());
        }
        if since.elapsed() > WAIT {
            return Err(msg_str!("The sign-in timed out. Try again.").into());
        }
        let Ok((mut stream, _)) = listener.accept() else {
            std::thread::sleep(LOOK);
            continue;
        };
        let _ = stream.set_nonblocking(false);
        let code = code_of(&mut stream, &state);
        tell_browser(&mut stream, code.is_some());
        if let Some(code) = code {
            break code?;
        }
    };
    issued(
        &registration.token_url,
        &registration.client_id,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", &registration.client_id),
            ("code", &code),
            ("redirect_uri", &redirect),
            ("code_verifier", &verifier),
        ],
    )
}

/// A token that still holds: the kept one, renewed when it is about to end, else a new sign-in.
fn token(
    registration: &SignIn,
    path: &Path,
    open: &dyn Fn(&str) -> Result<(), String>,
    stopped: &dyn Fn() -> bool,
) -> Result<String, String> {
    let kept = read(path).filter(|kept| kept.client_id == registration.client_id);
    if let Some(kept) = &kept {
        if kept.ends > super::now() + MARGIN {
            return Ok(kept.access.clone());
        }
    }
    let renewed = kept.and_then(|kept| kept.refresh).and_then(|refresh| {
        let form = [
            ("grant_type", "refresh_token"),
            ("client_id", registration.client_id.as_str()),
            ("refresh_token", refresh.as_str()),
        ];
        let mut renewed = issued(&registration.token_url, &registration.client_id, &form).ok()?;
        renewed.refresh = renewed.refresh.or_else(|| Some(refresh.clone()));
        Some(renewed)
    });
    let kept = match renewed {
        Some(renewed) => renewed,
        None => sign_in(registration, open, stopped)?,
    };
    keep(path, &kept);
    Ok(kept.access)
}

/// Why Vice Mods gives no file, by its own code.
fn no_file(code: &str, status: u16) -> String {
    match code {
        "mature_content" => {
            msg_str!("Vice Mods shows it only to accounts that allow mature content").into()
        }
        "file_revoked" => msg_str!("Vice Mods took this file back").into(),
        "version_yanked" => msg_str!("Vice Mods no longer offers this version").into(),
        _ => msg!("Vice Mods answered {status}."),
    }
}

/// The address `ticket` gives for `row`, when it is the pinned file at Vice Mods.
fn address_of(ticket: &Ticket, row: &Row) -> Result<String, String> {
    let pinned = ticket.sha256.eq_ignore_ascii_case(&row.sha256) && ticket.size_bytes == row.size;
    if !pinned || checked(&ticket.url, is_vice_mods).is_none() {
        return Err(msg_str!("Vice Mods has another file than the server named").into());
    }
    Ok(ticket.url.clone())
}

/// The address of `row`'s package at Vice Mods, for a few minutes. The player signs in first when they
/// have not yet.
pub(super) fn address(
    list: &Blocked,
    row: &Row,
    stopped: &dyn Fn() -> bool,
) -> Result<String, String> {
    let registration = registration(list)?;
    let ViceModsFile { version, file } = row.vicemods.as_ref().ok_or_else(|| {
        msg_str!("the server does not say which file of Vice Mods it is").to_owned()
    })?;
    let path = self::file();
    let token = token(&registration, &path, &crate::platform::open_url, stopped)?;
    let answer = SIGN_IN_HTTP
        .agent()
        .post(DOWNLOADS)
        .set("Authorization", &format!("Bearer {token}"))
        .send_json(json!({ "versionId": version, "fileId": file }));
    match answer {
        Ok(answer) => {
            let ticket: Ticket = answer
                .into_json()
                .map_err(|_| msg_str!("Vice Mods cannot be reached right now.").to_owned())?;
            address_of(&ticket, row)
        }
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            sign_out();
            Err(msg_str!("Your sign-in at Vice Mods has ended. Join again.").into())
        }
        Err(ureq::Error::Status(status, answer)) => {
            let said: serde_json::Value = answer.into_json().unwrap_or_default();
            Err(no_file(said["code"].as_str().unwrap_or_default(), status))
        }
        Err(error) => Err(failed(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::listing::testing::a_mod;
    use super::*;
    use std::sync::mpsc;

    fn list(sources_on: &[&str], authorize_url: &str) -> Blocked {
        serde_json::from_value(json!({ "format": 1, "serial": 1, "issued": 1,
            "sources_on": sources_on, "vicemods": { "client_id": "client_test",
                "authorize_url": authorize_url, "token_url": "https://api.workos.com/token" } }))
        .unwrap()
    }

    #[test]
    fn the_source_is_off_until_the_list_names_it_with_addresses_it_may_have() {
        let good = "https://api.workos.com/authorize";
        assert!(registration(&Blocked::default()).is_err());
        assert!(registration(&list(&[], good)).is_err());
        assert!(registration(&list(&["vicemods"], good)).is_ok());
        for bad in [
            "http://api.workos.com/authorize",
            "https://example.com/authorize",
            "https://vicemods6.com.example.com/",
            "",
        ] {
            assert!(registration(&list(&["vicemods"], bad)).is_err(), "{bad}");
        }
    }

    /// A stand-in for the sign-in server: answers each request for a token, and tells what was asked.
    fn stand_in(answers: Vec<&'static str>) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/token", listener.local_addr().unwrap());
        let (tell, told) = mpsc::channel();
        std::thread::spawn(move || {
            for body in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    let lower = line.to_ascii_lowercase();
                    if let Some(value) = lower.strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                }
                let mut form = vec![0; length];
                reader.read_exact(&mut form).unwrap();
                tell.send(String::from_utf8(form).unwrap()).unwrap();
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (url, told)
    }

    /// A browser that comes back at once: first with a state that is not ours, then with ours.
    fn browser(page: &str) -> Result<(), String> {
        let page = url::Url::parse(page).unwrap();
        let said = |key: &str| {
            let mut pairs = page.query_pairs();
            pairs.find(|(k, _)| k == key).unwrap().1.into_owned()
        };
        assert_eq!(said("code_challenge_method"), "S256");
        let (back, state) = (said("redirect_uri"), said("state"));
        std::thread::spawn(move || {
            let wrong = ureq::get(&format!("{back}?code=stolen&state=x")).call();
            assert!(matches!(wrong, Err(ureq::Error::Status(404, _))));
            ureq::get(&format!("{back}?code=ours&state={state}"))
                .call()
                .unwrap();
        });
        Ok(())
    }

    #[test]
    fn the_player_signs_in_once_and_a_token_that_ends_is_renewed() {
        let (token_url, told) = stand_in(vec![
            r#"{"access_token":"one","refresh_token":"again","expires_in":1}"#,
            r#"{"access_token":"two","expires_in":3600}"#,
        ]);
        let registration = SignIn {
            client_id: "client_test".into(),
            authorize_url: "https://api.workos.com/authorize".into(),
            token_url,
        };
        let path = super::super::testing::folder("vicemods").join(FILE);
        let get = |open: &dyn Fn(&str) -> Result<(), String>| {
            token(&registration, &path, open, &|| false).unwrap()
        };
        assert_eq!(get(&browser), "one");
        let form = told.recv().unwrap();
        assert!(form.contains("code=ours") && form.contains("code_verifier="));
        let again = |_: &str| -> Result<(), String> { panic!("asked again") };
        assert_eq!(get(&again), "two", "renewed");
        assert!(told.recv().unwrap().contains("refresh_token=again"));
        assert_eq!(get(&again), "two", "still good");
        assert_eq!(read(&path).unwrap().refresh.as_deref(), Some("again"));
    }

    #[test]
    fn stop_ends_the_wait_for_the_browser() {
        let registration = SignIn {
            client_id: "client_test".into(),
            authorize_url: "https://api.workos.com/authorize".into(),
            token_url: "https://api.workos.com/token".into(),
        };
        let ended = sign_in(&registration, &|_| Ok(()), &|| true);
        assert_eq!(ended.err().unwrap(), crate::net::transfer::STOPPED);
    }

    #[test]
    fn only_the_pinned_file_at_vice_mods_is_taken() {
        let row = a_mod("menu", true, b"menu");
        let ticket = |url: &str, sha256: &str, size_bytes| Ticket {
            url: url.into(),
            sha256: sha256.into(),
            size_bytes,
        };
        let good = "https://cdn.vicemods6.com/menu.vmod";
        assert!(address_of(&ticket(good, &row.sha256, 4), &row).is_ok());
        assert!(address_of(&ticket(good, &"0".repeat(64), 4), &row).is_err());
        assert!(address_of(&ticket(good, &row.sha256, 5), &row).is_err());
        let elsewhere = ticket("https://example.com/menu.vmod", &row.sha256, 4);
        assert!(address_of(&elsewhere, &row).is_err());
    }
}
