// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Server mods: a server picks mods, and every player on it has exactly those. The launcher asks the
//! player before the join, once for all of them ([`consent`]); without that yes there is no join, and
//! nothing is downloaded before it.
//!
//! - [`listing`]: the server's list; [`blocked`], [`block_list`]: what ROME VI blocks everywhere.
//! - [`judge`]: what a package holds, by its bytes; [`packages`]: the programs kept here.
//! - [`bring`]: everything onto this PC, from the [`addresses`] a package may have, or from
//!   [`vice_mods`] with the player's [`vice_mods_token`] (off until the
//!   signed list says otherwise); [`trying`]: a game that ended right after it loaded a program.
//!
//! A join goes: the list is read on the launcher's own lease ([`Visit::question`]), the player says yes,
//! the mods come ([`Visit::bring`]) and are [`Ready`]. The game hears the programs on its pipe
//! ([`for_the_game`]) and loads them as it starts; as it joins, the launcher tells the server on that
//! join's lease that the set is ready ([`confirm`]). While the game is there the block list is read on
//! ([`watch`]).

pub(crate) mod addresses;
pub(crate) mod block_list;
mod blocked;
mod bring;
pub(crate) mod consent;
// Shared with the server, which uses more of it.
#[allow(dead_code)]
mod judge;
pub(crate) mod listing;
mod packages;
mod trying;
pub(crate) mod vice_mods;
pub(crate) mod vice_mods_token;

use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use self::blocked::Blocked;
use self::bring::{Net, Places};
use self::consent::News;
use self::listing::{Row, Set};
use super::assets::Cache;
use super::join::Joined;
use super::permissions;
use super::preflight::Player;
use super::switch::Target;

/// How often the block list is read while a game is on a server with mods, and how often the wait looks
/// whether it still is.
const READ_AGAIN: Duration = Duration::from_secs(5 * 60);
const LOOK: Duration = Duration::from_secs(2);
/// How often a set that changes while it is made ready is read anew.
const TRIES: usize = 3;
/// The most servers whose sets are held as ready; any more are of games long gone.
const MOST_READY: usize = 8;

/// SHA-256 of `bytes`, in lowercase hex digits.
fn sha256(bytes: &[u8]) -> String {
    super::join::hex(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref())
}

/// Unix seconds.
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Writes a file whole (a new one, then a rename).
fn write_whole(path: &Path, bytes: &[u8]) {
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let mut new = path.as_os_str().to_owned();
    new.push(".tmp");
    if std::fs::write(&new, bytes).is_ok() {
        let _ = std::fs::rename(&new, path);
    }
}

/// One mod as the window shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ModView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub creator: String,
    pub license: String,
    pub source: String,
    /// Its page there; empty without one.
    pub page: String,
    pub program: bool,
    pub size: u64,
    /// Why it is asked about; none: the player allowed it before.
    pub news: Option<News>,
    /// The portal's page to report it on.
    pub report: String,
}

/// What the player is asked about a server's mods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Asked {
    pub set: Set,
    pub news: BTreeMap<String, News>,
    /// The bytes to download, the server's own files counted too.
    pub download: u64,
}

impl Asked {
    /// The mods for the window, programs first. `server`: its name as the launcher knows it.
    pub(crate) fn views(&self, server: &str) -> Vec<ModView> {
        let mut rows: Vec<&Row> = self.set.mods.iter().collect();
        rows.sort_by_key(|row| !row.program);
        let news = |row: &Row| self.news.get(&row.id).copied();
        rows.into_iter()
            .map(|row| ModView {
                id: row.id.clone(),
                name: row.name.clone(),
                version: row.version.clone(),
                creator: row.creator.clone(),
                license: row.license.clone(),
                source: row.source.clone(),
                page: row.page.clone(),
                program: row.program,
                size: row.size,
                news: news(row),
                report: report_page(row, server),
            })
            .collect()
    }
}

/// The portal's form to report `row`, filled in.
fn report_page(row: &Row, server: &str) -> String {
    let portal = crate::core::brand::portal_url();
    let Ok(mut page) = url::Url::parse(&format!("{portal}/report-mod")) else {
        return String::new();
    };
    page.query_pairs_mut()
        .append_pair("name", &row.name)
        .append_pair("sha256", &row.sha256)
        .append_pair("page", &row.page)
        .append_pair("server", server);
    page.into()
}

/// What a join has to ask first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    Mods(Asked),
    /// The game ended right after it loaded these.
    TryAgain(String),
}

/// How bringing a set ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Brought {
    Ready,
    /// A mod the server called files is a program: the player is asked anew.
    AskAgain,
    /// A mod comes only from Vice Mods, which wants the player's token first.
    NeedsToken(TokenAsked),
}

/// Why the player is asked for their token for Vice Mods.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TokenAsked {
    /// There is none here.
    Missing,
    /// Vice Mods does not accept the one there was any more.
    Ended,
}

/// A set that is whole on this PC, and what it was made ready for.
#[derive(Clone)]
struct Ready {
    set: Set,
    /// The home of the game's asset cache.
    game_home: PathBuf,
}

static READY: Mutex<BTreeMap<String, Ready>> = Mutex::new(BTreeMap::new());

fn ready() -> std::sync::MutexGuard<'static, BTreeMap<String, Ready>> {
    READY.lock().unwrap_or_else(|e| e.into_inner())
}

/// The mods of one server while the player goes there.
pub(crate) struct Visit<'a> {
    key: &'a str,
    name: &'a str,
    blocked: Option<Blocked>,
    /// Hashes of packages the server calls files and this PC found to be programs.
    found: BTreeSet<String>,
    /// A program that ended the game and is tried again, to tell the server.
    crashed: Option<String>,
}

impl<'a> Visit<'a> {
    /// `key`: what the server's answers are kept under; `name`: as the launcher knows it.
    pub(crate) fn to(key: &'a str, name: &'a str) -> Self {
        Self {
            key,
            name,
            blocked: None,
            found: BTreeSet::new(),
            crashed: None,
        }
    }

    /// `told` with what this PC knows better: what it found to be a program is one.
    fn known(&self, told: &Set) -> Set {
        let mut set = told.clone();
        for row in &mut set.mods {
            row.program |= self.found.contains(&row.sha256);
        }
        set
    }

    /// The block list, read anew once for this join.
    fn blocked(&mut self) -> &Blocked {
        self.blocked.get_or_insert_with(block_list::refresh)
    }

    /// What has to be asked before the server's mods may come; none when the player's yes covers them.
    /// An error is a set nobody can join with here.
    pub(crate) fn question(&mut self, told: &Set) -> Result<Option<Ask>, String> {
        let set = self.known(told);
        if set.is_empty() {
            ready().remove(self.key);
            return Ok(None);
        }
        if set.has_programs() && !cfg!(windows) {
            return Err(msg_str!(
                "This server's mods have programs in them, which run on Windows only."
            )
            .into());
        }
        let list = self.blocked();
        for row in &set.mods {
            let hash = std::slice::from_ref(&row.sha256);
            if let Some(why) = block_list::refuses(list, row, hash, now()) {
                return Err(why);
            }
        }
        let news = consent::uncovered(consent::kept(self.key).as_ref(), &set);
        if !news.is_empty() {
            let programs = set.mods.iter().filter(|row| row.program);
            let missing = programs.filter(|row| !packages::has(&packages::home(), row));
            let download = missing.map(|row| row.size).sum();
            return Ok(Some(Ask::Mods(Asked {
                set,
                news,
                download,
            })));
        }
        let ended = trying::ended(&packages::home(), &set);
        Ok(ended.map(|ended| {
            self.crashed = ended.alone;
            Ask::TryAgain(ended.names)
        }))
    }

    /// The player allows all of `set`.
    pub(crate) fn allow(&self, set: &Set) {
        consent::keep(self.key, self.name, set);
    }

    /// Everything of `told` onto this PC, on the connection of the launcher's own join.
    pub(crate) fn bring(
        &mut self,
        told: &Set,
        joined: &Joined,
        protocol: &str,
        game_home: &Path,
        player: &mut Player,
    ) -> Result<Brought, String> {
        let set = self.known(told);
        let Some(lease) = joined.lease.as_ref().filter(|_| !set.is_empty()) else {
            return Ok(Brought::Ready);
        };
        if let Some(sha256) = self.crashed.take() {
            let _ = lease.call(json!({ "op": "mods-crashed", "sha256": sha256 }));
        }
        let listed = bring::listed(&joined.link, lease, protocol)?;
        let home = packages::home();
        let places = Places {
            home: &home,
            cache: &Cache::new(game_home),
            listed: &listed,
            blocked: self.blocked.get_or_insert_with(block_list::refresh),
            scan: crate::platform::scan,
        };
        let needs_token =
            || places.lacks_from_vice_mods(&set.mods) && vice_mods::needs_token(places.blocked);
        let had_token = vice_mods_token::kept().is_some();
        if needs_token() {
            return Ok(Brought::NeedsToken(TokenAsked::Missing));
        }
        let total = places.missing(&set.mods);
        let free = home.ancestors().find(|folder| folder.is_dir());
        if free
            .and_then(crate::platform::free_bytes)
            .is_some_and(|free| free < total)
        {
            return Err(msg_str!(
                "There is not enough free space for this server's mods on the drive they go to."
            )
            .into());
        }
        let mut net = Net {
            link: &joined.link,
            lease,
            protocol,
            blocked: places.blocked,
            player,
            done: 0,
            total,
        };
        let programs = match places.bring(&set.mods, &mut net) {
            Err(error) if error != crate::net::transfer::STOPPED && needs_token() => {
                return Ok(Brought::NeedsToken(if had_token {
                    TokenAsked::Ended
                } else {
                    TokenAsked::Missing
                }));
            }
            brought => brought?,
        };
        if !programs.is_empty() {
            let hashes = set.mods.iter().filter(|row| programs.contains(&row.id));
            self.found.extend(hashes.map(|row| row.sha256.clone()));
            return Ok(Brought::AskAgain);
        }
        self.is_ready(set, game_home);
        Ok(Brought::Ready)
    }

    /// Notes that `set` is whole here. A kept yes now names these versions, and packages nobody needs go.
    fn is_ready(&self, set: Set, game_home: &Path) {
        self.allow(&set);
        let mut ready = ready();
        if ready.len() >= MOST_READY && !ready.contains_key(self.key) {
            ready.clear();
        }
        let game_home = game_home.to_owned();
        ready.insert(self.key.to_owned(), Ready { set, game_home });
        clean_up(&ready);
    }
}

/// Deletes the packages no server needs.
fn clean_up(ready: &BTreeMap<String, Ready>) {
    let in_use = ready.values().flat_map(|ready| ready.set.programs());
    let in_use = in_use.map(str::to_owned).collect();
    packages::clean_up(&packages::home(), &consent::wanted_programs(), &in_use);
}

/// The player tries again what ended the game.
pub(crate) fn try_again() {
    trying::forget(&packages::home());
}

/// Whether the player's yes to server `key`'s mods holds now: it covers its streamed files too.
pub(super) fn are_ready(key: &str) -> bool {
    ready().contains_key(key)
}

/// Whether the game must be started for server `key`: programs load only while it starts.
pub(super) fn needs_a_start(key: &str) -> bool {
    ready()
        .get(key)
        .is_some_and(|ready| ready.set.has_programs())
}

/// Why something in the ready `set` is blocked by now, files inside its programs looked at too.
fn blocked_now(list: &Blocked, set: &Set) -> Option<String> {
    let home = packages::home();
    set.mods.iter().find_map(|row| {
        let package = row
            .program
            .then(|| std::fs::read(packages::path_of(&home, &row.sha256)).ok())
            .flatten();
        let hashes = match package {
            Some(bytes) => packages::hashes_in(row, &bytes),
            None => vec![row.sha256.clone()],
        };
        block_list::blocks(list, row, &hashes)
    })
}

fn changed() -> String {
    msg_str!("This server changed its mods. Join it again from ROME VI.").into()
}

/// The game joins server `key` on `joined`: the server hears on that very lease that its mods are all
/// here. One that changed them since is followed as far as the player's yes and the running game allow;
/// nothing is asked here.
pub(super) fn confirm(key: &str, joined: &Joined, protocol: &str) -> Result<(), String> {
    let Some(lease) = joined.lease.as_ref() else {
        return Ok(());
    };
    let mut told = lease.mods.clone();
    for _ in 0..TRIES {
        if told.is_empty() {
            return Ok(());
        }
        let ready = ready().get(key).cloned().ok_or_else(changed)?;
        if ready.set.mark != told.mark {
            follow(key, &ready, &told, joined, protocol)?;
        } else if let Some(why) = blocked_now(&block_list::refresh(), &ready.set) {
            return Err(why);
        }
        let answer = lease.call(json!({ "op": "mods-ready", "mark": told.mark }))?;
        if answer["ready"] == json!(true) {
            return Ok(());
        }
        told = listing::read(&json!({ "count": 1 }), |at| {
            lease.call(json!({ "op": "mods", "at": at }))
        })?;
    }
    Err(changed())
}

/// Another set than the one the game was started with: only its files may be others.
fn follow(
    key: &str,
    before: &Ready,
    told: &Set,
    joined: &Joined,
    protocol: &str,
) -> Result<(), String> {
    let name = super::sites::name_of(key).unwrap_or_else(|| key.to_owned());
    let mut visit = Visit::to(key, &name);
    if visit.question(told)?.is_some() || before.set.programs() != told.programs() {
        return Err(changed());
    }
    let mut player = Player {
        ask: &mut |_| super::join_prompt::Answer::Unasked,
        progress: &mut |_, _| {},
        stopped: &|| false,
    };
    match visit.bring(told, joined, protocol, &before.game_home, &mut player)? {
        Brought::Ready => Ok(()),
        Brought::AskAgain | Brought::NeedsToken(_) => Err(changed()),
    }
}

/// The answer to the game's `mods` on its pipe: program number `at` of the server `target`, which this
/// game was started for. None of them while one is not here or the block list does not allow it.
pub(super) fn for_the_game(target: &Target, at: usize) -> Value {
    let key = super::sites::key(&target.server_id, &target.server);
    let set = ready().get(key).map(|ready| ready.set.clone());
    let set = set.unwrap_or_default();
    let programs: Vec<&Row> = set.mods.iter().filter(|row| row.program).collect();
    let fine = programs.is_empty() || {
        let (home, list) = (packages::home(), block_list::kept_now());
        programs.iter().all(|row| {
            let hash = std::slice::from_ref(&row.sha256);
            packages::has(&home, row) && block_list::refuses(&list, row, hash, now()).is_none()
        })
    };
    let programs = if fine { programs } else { Vec::new() };
    let one = programs.get(at).map(|row| {
        json!({ "id": row.id, "name": row.name, "version": row.version, "sha256": row.sha256,
            "entry": row.entry })
    });
    json!({ "server": target.server, "mark": set.mark, "count": programs.len(), "mod": one })
}

/// Takes the game off the server with this key, with why, for the player.
type TakesOff = Box<dyn Fn(&str, String) + Send>;
static TAKES_OFF: Mutex<Option<TakesOff>> = Mutex::new(None);

/// `takes_off` is called for a game that may not stay on its server with these mods.
pub(crate) fn on_must_leave(takes_off: impl Fn(&str, String) + Send + 'static) {
    *TAKES_OFF.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(takes_off));
}

fn must_leave(key: &str, why: String) {
    if let Some(takes_off) = &*TAKES_OFF.lock().unwrap_or_else(|e| e.into_inner()) {
        takes_off(key, why);
    }
}

/// Reads the block list for as long as the visit to server `key` that begins now goes on, when the server
/// has mods: a game with one that is blocked meanwhile leaves.
pub(super) fn watch(key: &str) {
    let Some(visit) = permissions::visit_number(key).filter(|_| are_ready(key)) else {
        return;
    };
    let key = key.to_owned();
    let watching = move || {
        let mut read = Instant::now();
        while permissions::visit_number(&key) == Some(visit) {
            std::thread::sleep(LOOK);
            if read.elapsed() < READ_AGAIN {
                continue;
            }
            read = Instant::now();
            let set = ready().get(&key).map(|ready| ready.set.clone());
            let why = set.and_then(|set| blocked_now(&block_list::refresh(), &set));
            if let Some(why) = why {
                ready().remove(&key);
                return must_leave(&key, why);
            }
        }
    };
    let _ = std::thread::Builder::new()
        .name("romevi-mod-blocks".into())
        .spawn(watching);
}

/// Settings: the yes to server `key`'s mods is taken back, all of it. A game there with one of its
/// programs in it leaves; files are asked about at the next join.
pub(super) fn take_back(key: &str) {
    if !consent::forget(key) {
        return;
    }
    let had_programs = needs_a_start(key);
    {
        let mut ready = ready();
        ready.remove(key);
        clean_up(&ready);
    }
    if had_programs && permissions::visit_number(key).is_some() {
        must_leave(
            key,
            msg_str!("You took back your yes to this server's mods.").into(),
        );
    }
}

#[cfg(test)]
pub(super) mod testing {
    /// An empty folder of this test's own.
    pub(crate) fn folder(name: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("romevi-server-mods-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }
}

#[cfg(test)]
mod tests {
    use super::listing::testing::{a_mod, a_set};
    use super::*;

    #[test]
    fn what_this_pc_found_to_be_a_program_is_one_whatever_the_server_says() {
        let mut visit = Visit::to("srv", "Leaf City");
        let told = a_set(vec![a_mod("bench", false, b"MZ")]);
        assert!(!visit.known(&told).has_programs());
        visit.found.insert(told.mods[0].sha256.clone());
        let known = visit.known(&told);
        assert!(known.has_programs());
        assert_eq!(known.mark, told.mark, "still the server's own set");
    }

    #[test]
    fn the_window_gets_programs_first_and_a_page_to_report_each() {
        let set = a_set(vec![a_mod("bench", false, b"a"), a_mod("menu", true, b"b")]);
        let asked = Asked {
            news: BTreeMap::from([("menu".to_owned(), News::Changed)]),
            set,
            download: 1,
        };
        let views = asked.views("Leaf & City");
        assert_eq!(views[0].id, "menu");
        assert_eq!((views[0].news, views[1].news), (Some(News::Changed), None));
        assert!(views[0].report.contains("/report-mod?name=MENU&sha256="));
        assert!(views[0].report.ends_with("server=Leaf+%26+City"));
    }

    #[test]
    fn a_game_hears_nothing_of_mods_without_a_set_made_ready() {
        let target = Target {
            server: "127.0.0.1:46060".into(),
            ..Target::default()
        };
        for target in [target, Target::default()] {
            let answer = for_the_game(&target, 0);
            assert_eq!(answer["count"], 0);
            assert_eq!(answer["mod"], Value::Null);
            assert_eq!(answer["server"], json!(target.server));
        }
        assert!(!are_ready("127.0.0.1:46060"));
    }
}
