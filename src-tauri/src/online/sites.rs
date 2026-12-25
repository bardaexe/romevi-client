// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's answers about a server's pages reaching sites on the web (`ui_sites` in a
//! resource's manifest): for each server, the sites allowed and the sites refused.
//!
//! The game asks the player, on a prompt of its own, the first time a server's pages list a site,
//! and sends the answer on its pipe (`site-answer`, one site at a time, join.rs); it asks every
//! few seconds what is decided (`site-consent`, answered `{server, allowed, refused}`) and gives
//! its pages only the sites allowed. The answers are kept here, in `site-consent.json` beside the
//! settings, on the player's PC only: no server and no portal is told them. Settings › General ›
//! Privacy lists them, and **Forget** takes one back ([`forget`]); a game playing now hears it at
//! its next ask.
//!
//! A server is known by its portal id, or its address when it has none (a server on this PC).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The file beside the settings that keeps the answers.
const FILE: &str = "site-consent.json";
/// The most servers kept; a new one past it is not kept (the game asks again next time).
const MAX_SERVERS: usize = 256;
/// The most sites kept for one server, allowed and refused together.
const MAX_SITES: usize = 128;
/// The longest site (`https://`, a host name of at most 253 characters, a port).
const MAX_SITE: usize = 270;
/// The longest server name kept.
const MAX_NAME: usize = 100;

/// One server's answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ServerSites {
    /// The server's name, as the launcher knew it when the player last answered.
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) allowed: BTreeSet<String>,
    #[serde(default)]
    pub(crate) refused: BTreeSet<String>,
}

/// One server's answers, for Settings › Privacy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ServerSitesView {
    /// The key [`forget`] takes.
    pub(crate) server: String,
    pub(crate) name: String,
    pub(crate) allowed: Vec<String>,
    pub(crate) refused: Vec<String>,
}

#[derive(Default)]
struct Store {
    /// The answers, read from the file on first use.
    servers: Option<BTreeMap<String, ServerSites>>,
    /// The names of the servers games were started for, by key.
    names: BTreeMap<String, String>,
}

static STORE: Mutex<Store> = Mutex::new(Store {
    servers: None,
    names: BTreeMap::new(),
});

fn file() -> PathBuf {
    crate::core::dirs::settings_folder().join(FILE)
}

fn read(path: &Path) -> BTreeMap<String, ServerSites> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Writes the answers (a new file, then a rename).
fn write(path: &Path, servers: &BTreeMap<String, ServerSites>) {
    let Ok(json) = serde_json::to_string_pretty(servers) else {
        return;
    };
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let temporary = path.with_extension("json.tmp");
    if std::fs::write(&temporary, json).is_ok() {
        let _ = std::fs::rename(&temporary, path);
    }
}

fn with<T>(work: impl FnOnce(&mut BTreeMap<String, ServerSites>, &Store) -> (T, bool)) -> T {
    let mut store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let path = file();
    let mut servers = store.servers.take().unwrap_or_else(|| read(&path));
    let (result, changed) = work(&mut servers, &store);
    if changed {
        write(&path, &servers);
    }
    store.servers = Some(servers);
    result
}

/// The key a server is known by: its portal id, or its address without one.
pub(crate) fn key<'a>(portal_id: &'a str, address: &'a str) -> &'a str {
    if portal_id.is_empty() {
        address
    } else {
        portal_id
    }
}

/// A game starts for the server `key` named `name`: the name its answers are kept under.
pub(crate) fn named(key: &str, name: &str) {
    let mut store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    store
        .names
        .insert(key.to_owned(), name.chars().take(MAX_NAME).collect());
}

/// The name of the server `key` a game was started for, when the launcher knows it (the captures'
/// answers are kept under it too, captures.rs).
pub(crate) fn name_of(key: &str) -> Option<String> {
    let store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    store
        .names
        .get(key)
        .cloned()
        .filter(|name| !name.is_empty())
}

/// A site as the game sends it, checked: `https://` and a host name (with `*.` and a port), in
/// lower case, no path. None for anything else.
fn site_of(site: &str) -> Option<String> {
    let rest = site.strip_prefix("https://")?;
    let fine = !rest.is_empty()
        && site.len() <= MAX_SITE
        && rest
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-.:*".contains(&b));
    fine.then(|| site.to_owned())
}

/// What the game gets for `site-consent`: the server's name and its sites allowed and refused.
pub(crate) fn answers(key: &str) -> Value {
    with(|servers, store| {
        let kept = servers.get(key).cloned().unwrap_or_default();
        let name = store
            .names
            .get(key)
            .cloned()
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| key.to_owned());
        let answer = json!({ "server": name, "allowed": kept.allowed, "refused": kept.refused });
        (answer, false)
    })
}

/// The player's answer about `site` for server `key`, given in the game.
pub(crate) fn answer(key: &str, site: &str, allow: bool) -> Result<(), String> {
    let site =
        site_of(site).ok_or_else(|| msg_str!("That is not a site on the web.").to_owned())?;
    with(|servers, store| {
        let name = store.names.get(key).map(String::as_str);
        let done = record(servers, key, name, site, allow);
        let changed = done.is_ok();
        (done, changed)
    })
}

/// Keeps `allow` for `site` (checked) of server `key`, named `name` when the launcher knows it.
fn record(
    servers: &mut BTreeMap<String, ServerSites>,
    key: &str,
    name: Option<&str>,
    site: String,
    allow: bool,
) -> Result<(), String> {
    if !servers.contains_key(key) && servers.len() >= MAX_SERVERS {
        return Err(msg_str!("Too many servers' answers are kept.").to_owned());
    }
    let sites = servers.entry(key.to_owned()).or_default();
    let known = sites.allowed.contains(&site) || sites.refused.contains(&site);
    if !known && sites.allowed.len() + sites.refused.len() >= MAX_SITES {
        return Err(msg_str!("Too many answers are kept for this server.").to_owned());
    }
    if let Some(name) = name.filter(|name| !name.is_empty()) {
        sites.name = name.to_owned();
    }
    sites.allowed.remove(&site);
    sites.refused.remove(&site);
    if allow {
        sites.allowed.insert(site);
    } else {
        sites.refused.insert(site);
    }
    Ok(())
}

/// Settings › Privacy's **Forget**: the answer about `site` for server `key` goes (the game asks
/// again); with no site, every answer for that server.
pub(crate) fn forget(key: &str, site: Option<&str>) {
    with(|servers, _| ((), remove(servers, key, site)));
}

/// Takes the answer about `site` of server `key` away (all of them with none): whether one went.
fn remove(servers: &mut BTreeMap<String, ServerSites>, key: &str, site: Option<&str>) -> bool {
    let Some(site) = site else {
        return servers.remove(key).is_some();
    };
    let Some(sites) = servers.get_mut(key) else {
        return false;
    };
    let gone = sites.allowed.remove(site) | sites.refused.remove(site);
    if sites.allowed.is_empty() && sites.refused.is_empty() {
        servers.remove(key);
    }
    gone
}

/// Every server's answers, for Settings › Privacy.
pub(crate) fn list() -> Vec<ServerSitesView> {
    with(|servers, _| {
        let views = servers
            .iter()
            .map(|(server, sites)| ServerSitesView {
                server: server.clone(),
                name: if sites.name.is_empty() {
                    server.clone()
                } else {
                    sites.name.clone()
                },
                allowed: sites.allowed.iter().cloned().collect(),
                refused: sites.refused.iter().cloned().collect(),
            })
            .collect();
        (views, false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_sites_on_the_web_are_taken() {
        assert_eq!(
            site_of("https://cdn.example.com"),
            Some("https://cdn.example.com".into())
        );
        assert_eq!(
            site_of("https://*.example.com:8443"),
            Some("https://*.example.com:8443".into())
        );
        assert_eq!(site_of("http://example.com"), None);
        assert_eq!(site_of("https://example.com/path"), None);
        assert_eq!(site_of("https://Example.com"), None);
        assert_eq!(site_of("https://"), None);
        assert_eq!(site_of(&format!("https://{}", "a".repeat(MAX_SITE))), None);
    }

    #[test]
    fn a_server_without_a_portal_id_is_known_by_its_address() {
        assert_eq!(key("", "127.0.0.1:46060"), "127.0.0.1:46060");
        assert_eq!(key("0193b7d2-aaaa", "203.0.113.9:46060"), "0193b7d2-aaaa");
    }

    #[test]
    fn an_answer_replaces_the_last_one_and_a_forget_takes_it_back() {
        let mut servers = BTreeMap::new();
        let site = || "https://a.example.com".to_owned();
        record(&mut servers, "srv", Some("Leaf City"), site(), true).unwrap();
        assert_eq!(servers["srv"].name, "Leaf City");
        assert!(servers["srv"].allowed.contains(&site()));
        record(&mut servers, "srv", None, site(), false).unwrap();
        assert!(servers["srv"].allowed.is_empty());
        assert!(servers["srv"].refused.contains(&site()));
        assert_eq!(servers["srv"].name, "Leaf City");
        assert!(remove(&mut servers, "srv", Some("https://a.example.com")));
        assert!(servers.is_empty(), "a server with no answers left goes");
        assert!(!remove(&mut servers, "srv", None));
    }

    #[test]
    fn the_answers_kept_are_bounded() {
        let mut servers = BTreeMap::new();
        for n in 0..MAX_SITES {
            record(
                &mut servers,
                "srv",
                None,
                format!("https://s{n}.example.com"),
                true,
            )
            .unwrap();
        }
        let more = record(
            &mut servers,
            "srv",
            None,
            "https://more.example.com".into(),
            true,
        );
        assert!(more.is_err());
        // An answer already kept may still change.
        record(
            &mut servers,
            "srv",
            None,
            "https://s0.example.com".into(),
            false,
        )
        .unwrap();
        for n in 1..MAX_SERVERS {
            record(
                &mut servers,
                &format!("srv{n}"),
                None,
                "https://a.example.com".into(),
                true,
            )
            .unwrap();
        }
        let another = record(
            &mut servers,
            "new",
            None,
            "https://a.example.com".into(),
            true,
        );
        assert!(another.is_err());
    }

    #[test]
    fn answers_are_kept_on_disk() {
        let folder =
            std::env::temp_dir().join(format!("romevi-site-consent-{}", std::process::id()));
        let path = folder.join(FILE);
        let mut servers = BTreeMap::new();
        servers.insert(
            "srv".to_owned(),
            ServerSites {
                name: "Leaf City".into(),
                allowed: ["https://a.example.com".to_owned()].into(),
                refused: BTreeSet::new(),
            },
        );
        write(&path, &servers);
        assert_eq!(read(&path), servers);
        // A file that is not ours reads as no answers.
        std::fs::write(&path, "not json").unwrap();
        assert!(read(&path).is_empty());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
