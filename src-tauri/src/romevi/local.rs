//! A ROME VI server running on this PC: found by asking `127.0.0.1` for its public facts
//! (`PUBLIC 1`, [`super::online::server_info_within`]), not through the portal.
//!
//! The portal lists only the servers it can reach from the internet. An owner testing on their
//! own PC, with no ports open, still plays on it: Servers shows it as "On this PC" and Join
//! starts the game into `127.0.0.1:<port>` like any listed server.
//!
//! Only the default port is asked: the launcher does not know where the server's `server.cfg`
//! is, so other `endpoint_add_tcp` ports are not looked for.
//!
//! Such a server has no portal id. Its id here is `local-<world>`, which is never a UUID, so the
//! portal is never asked about it: no telemetry token and no Discord party or page link
//! ([`crate::launcher::OnlineServer::portal_id`]). Its online saves are kept under a world of
//! its own, made from its sign-in key ([`world_of_key`]).

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use serde::Serialize;

/// The server's default port (`endpoint_add_tcp "0.0.0.0:46060"`).
pub(crate) const DEFAULT_PORT: u16 = 46060;
/// The ports looked at, in order.
pub(crate) const PORTS: &[u16] = &[DEFAULT_PORT];
/// How long a look waits at each step: a server on this PC answers at once.
pub(crate) const PROBE_TIMEOUT: Duration = Duration::from_millis(500);

/// A server on this PC that the game can join, as Servers shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LocalServer {
    /// `local-<world>`: stable for the server's sign-in key, never a portal id.
    pub id: String,
    /// `127.0.0.1:<port>`.
    pub address: String,
    pub port: u16,
    pub name: String,
    pub mode: String,
    pub players: u32,
    pub capacity: u32,
    /// `ROMEVI_SERVER_WORLD` for it ([`world_of_key`]).
    #[serde(skip)]
    pub world: String,
}

/// The world a server on this PC keeps its online saves under: 32 hex digits from its sign-in
/// key, so each local server has its own and they never mix with a listed server's. A listed
/// server's world is its UUID (RFC 9562, variant bits `10`); here the variant bit is always `0`,
/// so the two can never be the same.
pub(crate) fn world_of_key(public_key: &str) -> String {
    let key = public_key.trim().to_ascii_lowercase();
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    digest.update(b"romevi-local-world-1\n");
    digest.update(key.as_bytes());
    let mut bytes: [u8; 16] = digest.finish().as_ref()[..16]
        .try_into()
        .expect("SHA-256 is 32 bytes");
    bytes[8] &= 0x7f;
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The id a server on this PC goes by in the launcher.
pub(crate) fn local_id(world: &str) -> String {
    format!("local-{world}")
}

/// A sign-in key as servers write it: 64 hex digits, lowercased.
fn sign_in_key(text: &str) -> Option<String> {
    let key = text.trim().to_ascii_lowercase();
    (key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())).then_some(key)
}

/// What a server's answer makes of it: only one that takes ROME VI accounts can be joined.
fn joinable(port: u16, info: super::online::ServerInfo) -> Option<LocalServer> {
    if !info.sign_in {
        return None;
    }
    let key = sign_in_key(info.public_key.as_deref()?)?;
    let world = world_of_key(&key);
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    Some(LocalServer {
        id: local_id(&world),
        address: format!("{}:{port}", Ipv4Addr::LOCALHOST),
        port,
        name: info.name.trim().to_owned(),
        mode: info.mode.trim().to_owned(),
        players: count(info.players),
        capacity: count(info.capacity),
        world,
    })
}

/// The server on `127.0.0.1:<port>`, if one answers as a ROME VI server within
/// [`PROBE_TIMEOUT`].
pub(crate) fn probe(port: u16) -> Option<LocalServer> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let info = super::online::server_info_within(address, PROBE_TIMEOUT).ok()?;
    joinable(port, info)
}

/// The first server on this PC that answers on `ports`. Blocks for at most
/// [`PROBE_TIMEOUT`] a step per port.
pub(crate) fn find(ports: &[u16]) -> Option<LocalServer> {
    ports.iter().find_map(|&port| probe(port))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD_NO_PAD;
    use base64::Engine as _;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::time::Instant;

    const KEY: &str = "8f3a4c1d2e5b6a7980f1e2d3c4b5a69788f9e0d1c2b3a4958677889900aabbcc";

    /// A listener on a free port that answers each connection with `reply` (none: reads the
    /// request and never answers).
    fn fake(reply: Option<String>) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let reply = reply.clone();
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream);
                    let mut line = String::new();
                    let _ = reader.read_line(&mut line);
                    match reply {
                        Some(reply) if line == "PUBLIC 1\n" => {
                            let _ = reader.get_mut().write_all(reply.as_bytes());
                        }
                        Some(_) => {}
                        None => std::thread::sleep(Duration::from_secs(5)),
                    }
                });
            }
        });
        port
    }

    fn public(info: serde_json::Value) -> String {
        format!("SERVER 1 {}\n", STANDARD_NO_PAD.encode(info.to_string()))
    }

    fn server(sign_in: bool, key: Option<&str>) -> serde_json::Value {
        serde_json::json!({ "name": " My test server ", "protocol": "10", "mode": "free-roam",
            "players": 1, "capacity": 8, "password": false, "sign_in": sign_in, "launcher": true,
            "public_key": key })
    }

    /// A port nothing listens on: one that was free a moment ago.
    fn closed_port() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    }

    #[test]
    fn a_server_that_answers_right_is_found() {
        let port = fake(Some(public(server(true, Some(&KEY.to_uppercase())))));
        let found = probe(port).expect("the server answered");
        let world = world_of_key(KEY);
        assert_eq!(
            found,
            LocalServer {
                id: format!("local-{world}"),
                address: format!("127.0.0.1:{port}"),
                port,
                name: "My test server".into(),
                mode: "free-roam".into(),
                players: 1,
                capacity: 8,
                world,
            }
        );
        // The first port that answers.
        assert_eq!(find(&[closed_port(), port]).map(|s| s.port), Some(port));
    }

    #[test]
    fn a_wrong_answer_is_no_server() {
        for reply in [
            "HTTP/1.1 400 Bad Request\r\n\r\n".to_owned(),
            "SERVER 1 not-base64!\n".to_owned(),
            public(serde_json::json!({ "hello": "world" })),
            // Not ROME VI accounts, or no usable sign-in key: it can't be joined.
            public(server(false, Some(KEY))),
            public(server(true, None)),
            public(server(true, Some("abc"))),
        ] {
            let port = fake(Some(reply.clone()));
            assert_eq!(probe(port), None, "{reply}");
        }
    }

    #[test]
    fn nothing_listening_or_silent_is_no_server_and_quick() {
        let start = Instant::now();
        assert_eq!(probe(closed_port()), None);
        // A listener that never answers: given up on after the short timeout.
        let silent = fake(None);
        assert_eq!(probe(silent), None);
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn the_local_id_and_world_never_look_like_a_portal_server() {
        let world = world_of_key(KEY);
        assert_eq!(world.len(), 32);
        assert!(world
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
        // The UUID variant digit: 8-b for every portal id, 0-7 here.
        assert!(matches!(world.as_bytes()[16], b'0'..=b'7'), "{world}");
        // Stable for the key, whatever its case; another key, another world.
        assert_eq!(world_of_key(&KEY.to_uppercase()), world);
        assert_ne!(world_of_key(&KEY.replace('8', "9")), world);
        let id = local_id(&world);
        assert!(id.starts_with("local-"));
        assert_eq!(crate::romevi::servers::server_id(&id), None);
        // A portal server's world is its UUID's digits, variant 8-b.
        let portal = crate::romevi::servers::world_of("0193b3f2-7c1a-7d2e-9f00-1234567890ab");
        assert!(matches!(portal.as_bytes()[16], b'8'..=b'b'));
    }
}
