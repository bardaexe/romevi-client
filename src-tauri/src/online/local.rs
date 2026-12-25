// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A ROME VI server running on this PC: found by asking `127.0.0.1` for its public facts
//! (`PUBLIC 1` over QUIC, [`super::join::look_local`]), not through the portal. The look trusts
//! whatever server key the server shows: only on loopback, where there is no network to attack
//! ([`super::quic::Trust::Loopback`]). Join looks the same way and checks the key it saw against
//! the one the portal names for the server's portal id, if it names one ([`super::join`]).
//!
//! The portal lists only the servers it can reach from the internet. An owner testing on their
//! own PC, with no ports open, still plays on it: Servers shows it as "On this PC" and Join
//! starts the game into `127.0.0.1:<port>` like any listed server.
//!
//! Only the default port is asked: the launcher does not know where the server's `server.toml`
//! is, so other ports it may listen on are not looked for.
//!
//! **Its portal id.** A server that holds its license lease names its portal id in its answer
//! (`id`). Then it goes by that id ([`with_page`]): its online saves are the listed server's
//! ([`super::servers::world_of`]), and the game's telemetry token and Discord's party and page
//! link are the listed server's, as when it is joined from the list. When the portal lists it,
//! its page there ([`super::servers::by_id`], public, looked up off the probe and kept for a
//! while: [`Pages`]) gives the entry its logo, name, description and tags and a page to open;
//! the players, the slots and the address stay the server's own. The look only checks the claim
//! for plausibility: a page that says the portal reaches that server on another port is someone
//! else's, and the server stays local. Join checks it for real: the portal's join answer names
//! the key of the server with that id, and another key than the one this server showed stops
//! the join.
//!
//! A server with no portal id (older, or before its lease), or one whose claim does not hold,
//! goes by `local-<world>`, which is never a UUID, so the portal is never asked about it: no
//! telemetry token and no Discord party or page link
//! ([`crate::play::OnlineServer::portal_id`]). Its online saves are kept under a world of
//! its own, made from its sign-in key ([`world_of_key`]).

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;

use super::servers::Joinable;

/// The server's default port (`endpoint_add_udp "0.0.0.0:46060"`).
pub(crate) const DEFAULT_PORT: u16 = 46060;
/// The ports looked at, in order.
pub(crate) const PORTS: &[u16] = &[DEFAULT_PORT];
/// How long a look waits at each step: a server on this PC answers at once.
pub(crate) const PROBE_TIMEOUT: Duration = Duration::from_millis(500);
/// How long a server's portal page is kept before it is looked up again.
const PAGE_FOR: Duration = Duration::from_secs(5 * 60);
/// How long "no page" (not listed, or the portal unreachable) is kept.
const NO_PAGE_FOR: Duration = Duration::from_secs(60);
/// Bytes of a world id: 32 hex digits, like a UUID.
const WORLD_BYTES: usize = 16;
/// The byte of a UUID that holds its variant bits.
const VARIANT_BYTE: usize = 8;
/// Clears a UUID's top variant bit, so a local world can never be a listed server's UUID.
const NOT_RFC_VARIANT: u8 = 0x7f;
/// A sign-in key in hex is this many characters.
const SIGN_IN_KEY_HEX_LEN: usize = 64;
/// The most server pages kept at once: more than one look at the network finds.
const PAGES_KEPT: usize = 64;

/// A server on this PC that the game can join, as Servers shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LocalServer {
    /// Its portal id when it names one that holds ([`with_page`]); else `local-<world>`, stable
    /// for the server's sign-in key and never a portal id.
    pub id: String,
    /// `127.0.0.1:<port>`.
    pub address: String,
    pub port: u16,
    /// The portal's name for it when it has a page there; else its own.
    pub name: String,
    pub mode: String,
    pub players: u32,
    pub capacity: u32,
    /// Its page on the portal, when it names a portal id that the portal lists: what its owner
    /// set there, with this server's own players, slots and address, and online.
    pub page: Option<Joinable>,
    /// `ROMEVI_SERVER_WORLD` for it: its portal id's ([`super::servers::world_of`]) or its
    /// sign-in key's ([`world_of_key`]).
    #[serde(skip)]
    pub world: String,
    /// The portal id its answer names (a UUID), not yet checked.
    #[serde(skip)]
    pub claimed: Option<String>,
    /// The server key a server on the home network announced (64 hex), pinned when it is
    /// joined ([`super::lan`]); none for one on this PC, looked at with loopback trust.
    #[serde(skip)]
    pub key: Option<String>,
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
    let mut bytes: [u8; WORLD_BYTES] = digest.finish().as_ref()[..WORLD_BYTES]
        .try_into()
        .expect("SHA-256 is 32 bytes");
    bytes[VARIANT_BYTE] &= NOT_RFC_VARIANT;
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The id a server on this PC goes by in the launcher.
pub(crate) fn local_id(world: &str) -> String {
    format!("local-{world}")
}

/// A sign-in key as servers write it: 64 hex digits, lowercased.
fn sign_in_key(text: &str) -> Option<String> {
    let key = text.trim().to_ascii_lowercase();
    (key.len() == SIGN_IN_KEY_HEX_LEN && key.bytes().all(|b| b.is_ascii_hexdigit())).then_some(key)
}

/// What a server's answer makes of it: only one that takes ROME VI accounts can be joined. It
/// goes by its local id here; [`with_page`] decides about the portal id it names.
pub(super) fn joinable(port: u16, info: super::join::ServerInfo) -> Option<LocalServer> {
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
        page: None,
        world,
        claimed: info.id.as_deref().and_then(super::servers::server_id),
        key: None,
    })
}

/// Whether the portal's page for the id a server on this PC or this network names can be that
/// server. This only catches a contradiction: the portal listing another key for that id, or,
/// where the key is not known, reaching the server with that id on another port. (Join checks the
/// server key itself.)
fn plausible(server: &LocalServer, page: &Joinable) -> bool {
    match (&server.key, &page.key) {
        (Some(shown), Some(listed)) => shown.eq_ignore_ascii_case(listed),
        _ => !(page.online && page.port.is_some_and(|port| port != server.port)),
    }
}

/// The server as Servers shows it and Join starts into it, given the portal's page for the id
/// it names (`None`: not listed, the portal unreachable, or not looked up yet).
///
/// - No portal id: as it is (`local-<world>`, its own world, no page).
/// - A page that contradicts it ([`plausible`]): the same, as if it named none.
/// - Otherwise it goes by the portal id and that id's world; with a page, the page's name and
///   the page itself, with the server's own players, slots and address, and online.
pub(crate) fn with_page(mut server: LocalServer, page: Option<Joinable>) -> LocalServer {
    let Some(id) = server.claimed.clone() else {
        return server;
    };
    if page.as_ref().is_some_and(|page| !plausible(&server, page)) {
        return server;
    }
    server.world = super::servers::world_of(&id);
    server.id = id;
    if let Some(mut page) = page.filter(|page| page.id == server.id) {
        page.players = server.players;
        page.max_players = server.capacity;
        let address = server.address.parse::<SocketAddr>().ok();
        page.address = address.map(|address| address.ip().to_string());
        page.port = Some(server.port);
        page.online = true;
        if !page.name.trim().is_empty() {
            server.name = page.name.clone();
        }
        server.page = Some(page);
    }
    server
}

/// Servers' portal pages by id, for the servers on this PC: looked up at most every
/// [`PAGE_FOR`] (a miss every [`NO_PAGE_FOR`]), not at every 3-second look, and one lookup at a
/// time.
#[derive(Default)]
pub(crate) struct Pages(Mutex<HashMap<String, Cached>>);

struct Cached {
    /// When it was looked up (or the lookup started).
    at: Instant,
    page: Option<Joinable>,
    looking: bool,
}

impl Pages {
    /// The page kept for `id`, however old.
    fn kept(&self, id: &str) -> Option<Joinable> {
        let pages = self.0.lock().unwrap_or_else(|e| e.into_inner());
        pages.get(id).and_then(|cached| cached.page.clone())
    }

    /// The page kept for `id`, and whether to look it up now: never looked up, or kept too
    /// long. A lookup that never came back is given up on after [`NO_PAGE_FOR`].
    fn get(&self, id: &str, now: Instant) -> (Option<Joinable>, bool) {
        let mut pages = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let stale = pages.get(id).is_none_or(|cached| {
            let age = now.saturating_duration_since(cached.at);
            if cached.looking {
                age >= NO_PAGE_FOR
            } else {
                age >= if cached.page.is_some() {
                    PAGE_FOR
                } else {
                    NO_PAGE_FOR
                }
            }
        });
        if !stale {
            return (pages[id].page.clone(), false);
        }
        // Only servers on this PC and this network are kept.
        if pages.len() >= PAGES_KEPT && !pages.contains_key(id) {
            pages.clear();
        }
        let cached = pages.entry(id.to_owned()).or_insert(Cached {
            at: now,
            page: None,
            looking: true,
        });
        cached.at = now;
        cached.looking = true;
        (cached.page.clone(), true)
    }

    /// What a lookup found: the page, or none (not listed, or the portal unreachable).
    fn put(&self, id: &str, page: Option<Joinable>, now: Instant) {
        let mut pages = self.0.lock().unwrap_or_else(|e| e.into_inner());
        pages.insert(
            id.to_owned(),
            Cached {
                at: now,
                page,
                looking: false,
            },
        );
    }
}

fn pages() -> &'static Pages {
    static PAGES: OnceLock<Pages> = OnceLock::new();
    PAGES.get_or_init(Pages::default)
}

/// The server on `127.0.0.1:<port>`, if one answers as a ROME VI server within
/// [`PROBE_TIMEOUT`]; by its local id ([`with_page`] decides about its portal id).
pub(crate) fn probe(port: u16) -> Option<LocalServer> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let (info, _key) = super::join::look_local(address, PROBE_TIMEOUT).ok()?;
    joinable(port, info)
}

/// The first server on this PC that answers on `ports`, by its local id.
pub(super) fn answers(ports: &[u16]) -> Option<LocalServer> {
    ports.iter().find_map(|&port| probe(port))
}

/// The first server on this PC that answers on `ports`, with the portal page kept for the id it
/// names (none is looked up): what Join starts into. Blocks for at most [`PROBE_TIMEOUT`] a step
/// per port.
pub(crate) fn find(ports: &[u16]) -> Option<LocalServer> {
    let server = answers(ports)?;
    let page = server.claimed.as_deref().and_then(|id| pages().kept(id));
    Some(with_page(server, page))
}

/// [`find`] for Servers: a page not kept yet, or kept too long, is looked up on a thread of its
/// own, so this look never waits for the portal; the next look shows what it found.
pub(crate) fn find_for_list(ports: &[u16]) -> Option<LocalServer> {
    answers(ports).map(for_list)
}

/// `server` as Servers shows it: with its portal page as far as it is known, looked up on a
/// thread of its own when it is time to.
pub(super) fn for_list(server: LocalServer) -> LocalServer {
    let page = server
        .claimed
        .clone()
        .and_then(|id| look_up(pages(), &id, Instant::now(), spawn_lookup));
    with_page(server, page)
}

/// The page kept for `id`; `fetch` starts a lookup when [`Pages::get`] says to.
fn look_up(pages: &Pages, id: &str, now: Instant, fetch: impl FnOnce(String)) -> Option<Joinable> {
    let (page, stale) = pages.get(id, now);
    if stale {
        fetch(id.to_owned());
    }
    page
}

fn spawn_lookup(id: String) {
    let _ = std::thread::Builder::new()
        .name("romevi-local-page".into())
        .spawn(move || {
            // Not listed (404) or the portal unreachable: the entry stays as it is, quietly.
            let page = super::servers::by_id(&id).ok();
            pages().put(&id, page, Instant::now());
        });
}

#[cfg(test)]
mod tests {
    use super::super::quic::tests::Fake;
    use super::*;
    use base64::engine::general_purpose::STANDARD_NO_PAD;
    use base64::Engine as _;
    use std::sync::Arc;
    use std::time::Instant;

    const KEY: &str = "8f3a4c1d2e5b6a7980f1e2d3c4b5a69788f9e0d1c2b3a4958677889900aabbcc";

    /// A QUIC server on a free loopback port, with a key of its own, that answers `PUBLIC 1`
    /// with `reply` (none: never answers). Kept running until the test ends.
    fn fake(reply: Option<String>) -> u16 {
        let server = Fake::start(Arc::new(move |line: &str| match &reply {
            Some(reply) if line == "PUBLIC 1" => Some(reply.clone()),
            Some(_) => Some("ERROR frame".into()),
            None => None,
        }));
        let port = server.address.port();
        std::mem::forget(server);
        port
    }

    fn public(info: serde_json::Value) -> String {
        format!("SERVER 1 {}", STANDARD_NO_PAD.encode(info.to_string()))
    }

    fn server(sign_in: bool, key: Option<&str>) -> serde_json::Value {
        serde_json::json!({ "name": " My test server ", "protocol": "10", "mode": "free-roam",
            "players": 1, "capacity": 8, "password": false, "sign_in": sign_in, "launcher": true,
            "public_key": key })
    }

    /// A UDP port nothing listens on: one that was free a moment ago.
    fn closed_port() -> u16 {
        let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.local_addr().unwrap().port()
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
                page: None,
                world,
                claimed: None,
                key: None,
            }
        );
        // The first port that answers.
        assert_eq!(find(&[closed_port(), port]).map(|s| s.port), Some(port));
    }

    #[test]
    fn a_wrong_answer_is_no_server() {
        for reply in [
            "HTTP/1.1 400 Bad Request".to_owned(),
            "SERVER 1 not-base64!".to_owned(),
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
        /// Both probes give up within this.
        const QUICK: Duration = Duration::from_secs(4);
        assert!(start.elapsed() < QUICK, "{:?}", start.elapsed());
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
        assert_eq!(crate::online::servers::server_id(&id), None);
        // A portal server's world is its UUID's digits, variant 8-b.
        let portal = crate::online::servers::world_of("0193b3f2-7c1a-7d2e-9f00-1234567890ab");
        assert!(matches!(portal.as_bytes()[16], b'8'..=b'b'));
    }

    const ID: &str = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";

    /// What the portal's page says for [`ID`]: listed, not reachable from the internet.
    fn portal_page() -> Joinable {
        serde_json::from_value(serde_json::json!({
            "id": ID, "name": "Vice Roleplay", "owner": "dor", "owner_id": "u1",
            "description": "A city.", "tags": ["roleplay", "economy"], "region": "IL",
            "details": [], "upvotes": 3, "online": false, "address": null, "port": null,
            "players": null, "max_players": null, "version": null, "online_since": null,
            "peak_24h": 5, "icon_url": "https://portal.example/icon.png",
            "banner_url": "https://portal.example/banner.png"
        }))
        .unwrap()
    }

    fn claiming(id: Option<&str>) -> LocalServer {
        let world = world_of_key(KEY);
        LocalServer {
            id: local_id(&world),
            address: "127.0.0.1:46060".into(),
            port: 46060,
            name: "My test server".into(),
            mode: "free-roam".into(),
            players: 2,
            capacity: 16,
            page: None,
            world,
            claimed: id.map(str::to_owned),
            key: None,
        }
    }

    #[test]
    fn the_portal_id_is_read_from_the_answer_when_it_is_one() {
        for (id, claimed) in [
            (serde_json::json!(ID), Some(ID)),
            (serde_json::json!(ID.to_uppercase()), Some(ID)),
            (serde_json::json!("local-1234"), None),
            (serde_json::json!("../../admin"), None),
            (serde_json::json!(""), None),
            (serde_json::Value::Null, None),
        ] {
            let mut answer = server(true, Some(KEY));
            answer["id"] = id.clone();
            let port = fake(Some(public(answer)));
            let found = probe(port).expect("the server answered");
            assert_eq!(found.claimed.as_deref(), claimed, "{id}");
            // Found by its local id until with_page decides.
            assert!(found.id.starts_with("local-"));
        }
        // An older server, with no id at all.
        let port = fake(Some(public(server(true, Some(KEY)))));
        assert_eq!(probe(port).unwrap().claimed, None);
    }

    #[test]
    fn with_its_page_the_entry_shows_the_portal_and_keeps_its_own_numbers_and_address() {
        let shown = with_page(claiming(Some(ID)), Some(portal_page()));
        assert_eq!(shown.id, ID);
        assert_eq!(shown.world, crate::online::servers::world_of(ID));
        assert_eq!(shown.name, "Vice Roleplay");
        assert_eq!(shown.address, "127.0.0.1:46060");
        assert_eq!((shown.players, shown.capacity), (2, 16));
        let page = shown.page.expect("its page");
        assert_eq!(page.description, "A city.");
        assert_eq!(page.tags, ["roleplay", "economy"]);
        assert_eq!(
            page.icon_url.as_deref(),
            Some("https://portal.example/icon.png")
        );
        // Live numbers and the address are the server's own, never the portal's.
        assert_eq!((page.players, page.max_players), (2, 16));
        assert_eq!(page.address.as_deref(), Some("127.0.0.1"));
        assert_eq!(page.port, Some(46060));
        assert!(page.online);
        // A listed server the portal reaches on the same port: the address is still this PC's.
        let mut reached = portal_page();
        reached.online = true;
        reached.address = Some("203.0.113.7".into());
        reached.port = Some(46060);
        reached.players = 9;
        let shown = with_page(claiming(Some(ID)), Some(reached));
        let page = shown.page.expect("its page");
        assert_eq!(page.address.as_deref(), Some("127.0.0.1"));
        assert_eq!(page.players, 2);
    }

    #[test]
    fn without_a_page_it_is_the_bare_entry_and_the_portal_id_only_picks_the_world() {
        // No id: the local id and world, as before.
        let bare = with_page(claiming(None), Some(portal_page()));
        assert_eq!(bare, claiming(None));
        assert!(bare.id.starts_with("local-"));
        // An id the portal has no page for (not listed, unreachable, not looked up yet): the
        // bare entry, but its saves and Join are the portal server's.
        let unlisted = with_page(claiming(Some(ID)), None);
        assert_eq!(unlisted.page, None);
        assert_eq!(unlisted.name, "My test server");
        assert_eq!(unlisted.id, ID);
        assert_eq!(unlisted.world, crate::online::servers::world_of(ID));
    }

    #[test]
    fn a_page_that_contradicts_the_server_is_not_its_own() {
        let mut elsewhere = portal_page();
        elsewhere.online = true;
        elsewhere.address = Some("203.0.113.7".into());
        elsewhere.port = Some(30120);
        let shown = with_page(claiming(Some(ID)), Some(elsewhere));
        assert_eq!(shown.page, None);
        assert!(shown.id.starts_with("local-"), "{}", shown.id);
        assert_eq!(shown.world, world_of_key(KEY));
        // A page for another id is not shown.
        let mut other = portal_page();
        other.id = "0193b3f2-7c1a-7d2e-9f00-000000000000".into();
        assert_eq!(with_page(claiming(Some(ID)), Some(other)).page, None);
    }

    #[test]
    fn a_page_with_another_key_is_never_a_network_servers() {
        let on_network = || LocalServer {
            address: "192.168.1.20:46060".into(),
            key: Some(KEY.into()),
            ..claiming(Some(ID))
        };
        let mut page = portal_page();
        page.online = true;
        // Its router shows another port outside; the key says it is the same server.
        page.port = Some(30120);
        page.key = Some(KEY.to_uppercase());
        let shown = with_page(on_network(), Some(page.clone()));
        assert_eq!(shown.id, ID);
        let address = shown.page.unwrap().address;
        assert_eq!(address.as_deref(), Some("192.168.1.20"));
        page.port = Some(46060);
        page.key = Some(KEY.replace('8', "9"));
        let shown = with_page(on_network(), Some(page));
        assert!(shown.page.is_none() && shown.id.starts_with("local-"));
    }

    #[test]
    fn pages_are_kept_for_a_while_and_looked_up_once_at_a_time() {
        let pages = Pages::default();
        let start = Instant::now();
        let mut asked = Vec::new();
        let look =
            |at: Instant, asked: &mut Vec<String>| look_up(&pages, ID, at, |id| asked.push(id));
        // First look: nothing kept, one lookup.
        assert_eq!(look(start, &mut asked), None);
        assert_eq!(asked.len(), 1);
        // While it runs, the 3-second looks don't start another.
        assert_eq!(look(start + Duration::from_secs(3), &mut asked), None);
        assert_eq!(asked.len(), 1);
        pages.put(ID, Some(portal_page()), start + Duration::from_secs(4));
        let kept = look(start + Duration::from_secs(6), &mut asked).expect("kept");
        assert_eq!(kept.name, "Vice Roleplay");
        assert_eq!(asked.len(), 1);
        assert_eq!(pages.kept(ID).map(|p| p.name), Some("Vice Roleplay".into()));
        // Kept for PAGE_FOR, then looked up again, showing the old one meanwhile.
        let later = start + Duration::from_secs(4) + PAGE_FOR;
        assert!(look(later, &mut asked).is_some());
        assert_eq!(asked.len(), 2);
        // No page (404 or unreachable): asked again after NO_PAGE_FOR only.
        pages.put(ID, None, later);
        assert_eq!(look(later + Duration::from_secs(30), &mut asked), None);
        assert_eq!(asked.len(), 2);
        assert_eq!(look(later + NO_PAGE_FOR, &mut asked), None);
        assert_eq!(asked.len(), 3);
        // A lookup that never came back is given up on.
        assert_eq!(look(later + NO_PAGE_FOR * 2, &mut asked), None);
        assert_eq!(asked.len(), 4);
    }

    #[test]
    fn join_uses_the_kept_page_and_never_waits_for_the_portal() {
        let mut answer = server(true, Some(KEY));
        answer["id"] = serde_json::json!(ID);
        let port = fake(Some(public(answer)));
        // Nothing kept for this id in the launcher's own pages: Join goes by the portal id.
        let start = Instant::now();
        let found = find(&[port]).expect("found");
        /// Join finds the server within this, without the portal.
        const QUICK: Duration = Duration::from_secs(2);
        assert!(start.elapsed() < QUICK);
        assert_eq!(found.id, ID);
        assert_eq!(found.world, crate::online::servers::world_of(ID));
        assert_eq!(found.address, format!("127.0.0.1:{port}"));
    }
}
