// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Whether the ROME VI portal can be reached now, for a game that lost its connection and wants
//! its seat back: while the portal is down nobody joins a server, and that counts too. The game
//! asks about once a second until the portal answers (`portal` on its pipe, [`super::join`]), so
//! every ask is made anew: a kept "reached" would let it back in while the portal is down.
//!
//! Only a portal that cannot be connected to is down. One that answers with an error, or takes
//! too long to answer once connected, is not: a hiccup throws nobody out.

use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

use crate::net::http::Http;

/// How long the portal may take to be connected to, and in all, in seconds.
const CONNECT_SECS: u64 = 2;
const TOTAL_SECS: u64 = 3;
pub(crate) const REACH_HTTP: Http = Http::total(TOTAL_SECS)
    .connect(CONNECT_SECS)
    .proxy_from_env();

/// The longest an ask takes. Past it the portal's name is still being looked up, which the
/// limits above do not bound: it is not reached. The game goes on without an answer after ten
/// seconds, so this stays well below.
const DEADLINE: Duration = Duration::from_secs(4);

/// The portal's health check: small, and asked without the account.
const PATH: &str = "/api/health";

/// Whether the portal can be reached; the player's words when it cannot
/// ([`super::preflight::portal_down`], as a join says it). Blocks for [`DEADLINE`] at most.
pub(crate) fn check() -> Result<(), String> {
    within(DEADLINE, || {
        ask(&REACH_HTTP.agent(), &crate::core::brand::portal_url())
    })
}

/// What `ask` says, or that the portal is down when it says nothing within `limit`.
fn within(
    limit: Duration,
    ask: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let (said, hears) = channel();
    let asking = std::thread::Builder::new()
        .name("romevi-portal-check".into())
        .spawn(move || {
            let _ = said.send(ask());
        });
    if asking.is_err() {
        // Nothing was asked, so nothing says the portal is down.
        return Ok(());
    }
    match hears.recv_timeout(limit) {
        Ok(answer) => answer,
        Err(RecvTimeoutError::Timeout) => Err(super::preflight::portal_down("no answer in time")),
        Err(RecvTimeoutError::Disconnected) => Ok(()),
    }
}

/// Asks `portal` once: an error only when no connection to it could be made.
fn ask(agent: &ureq::Agent, portal: &str) -> Result<(), String> {
    use ureq::ErrorKind::{ConnectionFailed, Dns, ProxyConnect};
    match agent.get(&format!("{portal}{PATH}")).call() {
        Err(error @ ureq::Error::Transport(_))
            if matches!(error.kind(), ConnectionFailed | Dns | ProxyConnect) =>
        {
            Err(super::preflight::portal_down(error))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// How long a test waits for an answer that never comes.
    const SHORT: Duration = Duration::from_millis(200);

    fn agent() -> ureq::Agent {
        ureq::AgentBuilder::new().timeout_read(SHORT).build()
    }

    fn listening() -> (TcpListener, String) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let portal = format!("http://{}", listener.local_addr().unwrap());
        (listener, portal)
    }

    /// Asks a portal that answers with `status`.
    fn asked_with(status: &'static str) -> Result<(), String> {
        let (listener, portal) = listening();
        let answering = std::thread::spawn(move || {
            let mut reader = BufReader::new(listener.accept().unwrap().0);
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 0 && line != "\r\n" {
                line.clear();
            }
            let answer =
                format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            reader.get_mut().write_all(answer.as_bytes()).unwrap();
            first
        });
        let got = ask(&agent(), &portal);
        assert_eq!(answering.join().unwrap(), "GET /api/health HTTP/1.1\r\n");
        got
    }

    #[test]
    fn a_portal_that_answers_is_reached_even_with_an_error() {
        assert_eq!(asked_with("200 OK"), Ok(()));
        assert_eq!(asked_with("503 Service Unavailable"), Ok(()));
        assert_eq!(asked_with("404 Not Found"), Ok(()));
    }

    #[test]
    fn a_portal_that_takes_too_long_to_answer_is_not_down() {
        // Connected (the system takes the connection), and never answered.
        let (_listener, portal) = listening();
        assert_eq!(ask(&agent(), &portal), Ok(()));
    }

    #[test]
    fn a_portal_that_cannot_be_connected_to_is_down() {
        /// Another test running beside this one may be given the port that was just freed.
        const TRIES: usize = 5;
        let error = (0..TRIES)
            .find_map(|_| {
                let (listener, portal) = listening();
                drop(listener);
                ask(&agent(), &portal).err()
            })
            .unwrap();
        assert!(super::super::preflight::is_portal_down(&error), "{error}");
    }

    #[test]
    fn an_ask_that_never_ends_is_a_portal_that_is_down() {
        let (_never, waits) = channel::<()>();
        let error = within(SHORT, move || {
            let _ = waits.recv();
            Ok(())
        })
        .unwrap_err();
        assert!(super::super::preflight::is_portal_down(&error), "{error}");
        assert_eq!(within(DEADLINE, || Ok(())), Ok(()));
    }
}
