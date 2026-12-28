// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the player allows a server, asked before the join ([`super::join_prompt`]) and never while they
//! play. One place for every kind; the answers themselves are kept in:
//!
//! - [`super::sites`]: sites on the web;
//! - [`super::captures`]: screenshots, the microphone, the game's picture, and files that come while the
//!   player plays;
//! - [`super::asset_consent`]: the files of a join, as sizes belong to them;
//! - the portal: profile fields, as it holds the values ([`super::profile_shares`]).
//!
//! "Only this time" is kept in memory for one visit: from the join until the game leaves the server,
//! through every reconnect. The game asks every two seconds what counts now (`permissions` on its pipe,
//! [`for_the_game`]) and refuses the rest, so an answer taken back counts at once. No server is told an
//! answer by the launcher.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use super::{asset_consent, asset_game, captures, server_mods, sites};

pub(crate) const SCREENSHOTS: &str = "screenshots";
pub(crate) const MICROPHONE: &str = "microphone";
pub(crate) const SCREEN: &str = "screen";
pub(crate) const LATE_FILES: &str = "late_files";
pub(crate) const PROFILE: &str = "profile";
pub(crate) const SITE: &str = "site";
/// Not a wish: the files of a join, listed beside the others.
const FILES: &str = "files";
/// Not one either: the server's mods, all of them together.
const MODS: &str = "mods";
/// The kinds in the window's order, the most sensitive first.
const KINDS: [&str; 6] = [MICROPHONE, SCREEN, SCREENSHOTS, PROFILE, LATE_FILES, SITE];
/// The profile fields a server may ask for; picture, username and nickname go to every server.
pub(crate) const PROFILE_FIELDS: [&str; 2] = [EMAIL, "about"];
pub(crate) const EMAIL: &str = "email";

/// One thing a server may be allowed: a kind, and which one of it where there are several.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct Permission {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
}

impl Permission {
    /// The permission of these words; none for one this launcher does not know.
    pub(crate) fn of(kind: &str, what: Option<&str>) -> Option<Self> {
        let known = match (kind, what) {
            (SITE, Some(site)) => sites::site_of(site).is_some(),
            (PROFILE, Some(field)) => PROFILE_FIELDS.contains(&field),
            (SITE | PROFILE, None) => false,
            (kind, None) => KINDS.contains(&kind),
            _ => false,
        };
        known.then(|| Self {
            kind: kind.to_owned(),
            what: what.map(str::to_owned),
        })
    }

    /// Its place in the window.
    pub(super) fn rank(&self) -> (usize, usize) {
        let place = |list: &[&str], word: &str| {
            let found = list.iter().position(|known| *known == word);
            found.unwrap_or(list.len())
        };
        let field = self.what.as_deref().unwrap_or_default();
        (place(&KINDS, &self.kind), place(&PROFILE_FIELDS, field))
    }
}

/// The player's answer to one wish.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Choice {
    /// Kept for the server.
    Allow,
    /// Until the game leaves the server.
    Visit,
    /// Kept too, so that it is not asked again.
    Refuse,
}

/// One visit: what was allowed for it only.
#[derive(Clone, Debug, Default)]
struct Visit {
    number: u64,
    allowed: BTreeSet<Permission>,
}

#[derive(Default)]
struct Visits {
    last: u64,
    /// By server key.
    now: BTreeMap<String, Visit>,
}

static VISITS: Mutex<Visits> = Mutex::new(Visits {
    last: 0,
    now: BTreeMap::new(),
});
/// The most visits remembered: more are of games long gone.
const MOST_VISITS: usize = 16;

fn visits() -> std::sync::MutexGuard<'static, Visits> {
    VISITS.lock().unwrap_or_else(|e| e.into_inner())
}

impl Visits {
    fn begins(&mut self, key: &str, allowed: BTreeSet<Permission>) {
        if self.now.len() >= MOST_VISITS && !self.now.contains_key(key) {
            self.now.clear();
        }
        self.last += 1;
        let number = self.last;
        self.now.insert(key.to_owned(), Visit { number, allowed });
    }

    /// Visit `number` of server `key` is over. A newer one of the same server goes on.
    fn ends(&mut self, key: &str, number: u64) -> bool {
        let over = self.now.get(key).is_some_and(|now| now.number == number);
        if over {
            self.now.remove(key);
        }
        over
    }

    fn allows(&self, key: &str, permission: &Permission) -> bool {
        let visit = self.now.get(key);
        visit.is_some_and(|visit| visit.allowed.contains(permission))
    }
}

/// A join to server `key` was let through: `allowed` holds for this visit only.
pub(super) fn begins(key: &str, allowed: &BTreeSet<Permission>) {
    visits().begins(key, allowed.clone());
}

/// The number of the visit to server `key`, for [`ends`]; none without a join of the launcher's.
pub(super) fn visit_number(key: &str) -> Option<u64> {
    visits().now.get(key).map(|visit| visit.number)
}

/// The game left the server of visit `number`, or is gone.
pub(super) fn ends(key: &str, number: u64) {
    if visits().ends(key, number) {
        asset_game::ends(key);
        super::to_front::tell_window();
    }
}

/// The player's kept answer; none when they never gave one. Profile fields are the portal's.
pub(super) fn kept(key: &str, permission: &Permission) -> Option<bool> {
    match (permission.kind.as_str(), &permission.what) {
        (SITE, Some(site)) => sites::kept(key, site),
        (PROFILE, _) => None,
        (kind, _) => captures::kept(key, kind),
    }
}

/// Keeps an answer for the server. "Only this time" does not come here ([`begins`]).
pub(crate) fn keep(key: &str, permission: &Permission, allow: bool) -> Result<(), String> {
    match (permission.kind.as_str(), &permission.what) {
        (SITE, Some(site)) => sites::answer(key, site, allow),
        (PROFILE, Some(field)) => super::profile_shares::set(key, field, allow),
        (kind, _) => captures::answer(key, kind, allow),
    }
}

/// Settings: the player changes the answer about `kind` for server `key`; it counts at once.
pub(crate) fn change(key: &str, kind: &str, what: Option<&str>, allow: bool) -> Result<(), String> {
    if kind == FILES {
        // Nothing to allow without sizes: the next join tells them and asks.
        if !allow {
            asset_consent::forget(key);
        }
        return Ok(());
    }
    if kind == MODS {
        // Allowed only before a join, with the list there.
        if !allow {
            server_mods::take_back(key);
        }
        return Ok(());
    }
    // Profile fields are changed on the portal, which takes a moment ([`super::profile_shares::set`]).
    let permission = Permission::of(kind, what)
        .filter(|permission| permission.kind != PROFILE)
        .ok_or_else(|| msg_str!("That is not a permission.").to_owned())?;
    keep(key, &permission, allow)?;
    take_back(key, &permission);
    Ok(())
}

/// Settings: what was allowed for this visit only is allowed no more.
pub(crate) fn take_back(key: &str, permission: &Permission) {
    if let Some(visit) = visits().now.get_mut(key) {
        visit.allowed.remove(permission);
    }
}

/// Settings: every answer this PC keeps for server `key` goes, and the next join asks.
pub(crate) fn forget(key: &str) {
    sites::forget(key, None);
    captures::forget(key, None);
    asset_consent::forget(key);
    server_mods::take_back(key);
    if let Some(visit) = visits().now.get_mut(key) {
        visit.allowed.clear();
    }
}

/// Whether the player allows server `key` this now, kept or for this visit.
pub(super) fn allowed(key: &str, permission: &Permission) -> bool {
    kept(key, permission) == Some(true) || visits().allows(key, permission)
}

/// What the game gets for `permissions`: everything the server may do now, and everything with an answer, to
/// tell a script a no from a question never put. Whatever is not `allowed` is refused.
pub(super) fn for_the_game(key: &str, name: &str) -> Value {
    let (yes, no) = answers(key);
    let mut allowed: BTreeSet<Permission> = yes.into_iter().collect();
    if let Some(visit) = visits().now.get(key) {
        allowed.extend(visit.allowed.iter().cloned());
    }
    let answered: BTreeSet<&Permission> = allowed.iter().chain(&no).collect();
    json!({
        "key": key,
        "server": name,
        "allowed": allowed,
        "answered": answered,
    })
}

/// The kept answers about server `key`: allowed, and refused.
fn answers(key: &str) -> (Vec<Permission>, Vec<Permission>) {
    let of = |kind: &str, what: Option<String>| Permission {
        kind: kind.to_owned(),
        what,
    };
    let (mut yes, mut no) = (Vec::new(), Vec::new());
    let kinds = captures::kept_all(key);
    let sites = sites::kept_all(key);
    yes.extend(kinds.0.iter().map(|kind| of(kind, None)));
    no.extend(kinds.1.iter().map(|kind| of(kind, None)));
    yes.extend(sites.0.into_iter().map(|site| of(SITE, Some(site))));
    no.extend(sites.1.into_iter().map(|site| of(SITE, Some(site))));
    (yes, no)
}

/// One answer, for Settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct AnswerView {
    #[serde(flatten)]
    pub permission: Permission,
    pub allowed: bool,
    /// For this visit only.
    pub visit: bool,
}

/// The mods of a yes, in numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct ModsView {
    pub count: usize,
    pub programs: usize,
}

/// One server's answers, for Settings › Privacy.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct ServerView {
    /// The key the actions take.
    pub server: String,
    pub name: String,
    pub answers: Vec<AnswerView>,
    /// The size the player allowed a join to download without asking.
    pub files_bytes: Option<u64>,
    /// The server's mods the player allows; none without such a yes.
    pub mods: Option<ModsView>,
    /// When it last took a screenshot, in Unix seconds.
    pub last_screenshot: Option<u64>,
    /// The bytes of files that came while playing on this visit.
    pub late_files_bytes: Option<u64>,
}

/// Every server with an answer, by name.
pub(crate) fn list() -> Vec<ServerView> {
    let mut servers: BTreeMap<String, ServerView> = BTreeMap::new();
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    for entry in sites::list() {
        names.insert(entry.server.clone(), entry.name);
        servers.entry(entry.server).or_default();
    }
    for entry in captures::list() {
        names.insert(entry.server.clone(), entry.name);
        servers.entry(entry.server).or_default().last_screenshot = entry.last_screenshot;
    }
    for entry in asset_consent::list().into_iter().filter(|kept| kept.allow) {
        names.insert(entry.server.clone(), entry.name);
        servers.entry(entry.server).or_default().files_bytes = Some(entry.approved_bytes);
    }
    for (server, yes) in server_mods::consent::list() {
        names.insert(server.clone(), yes.name);
        let programs = yes.mods.iter().filter(|one| one.program).count();
        servers.entry(server).or_default().mods = Some(ModsView {
            count: yes.mods.len(),
            programs,
        });
    }
    let visiting: BTreeMap<String, Visit> = visits().now.clone();
    for (key, visit) in &visiting {
        if !visit.allowed.is_empty() {
            servers.entry(key.clone()).or_default();
        }
    }
    let mut views: Vec<ServerView> = servers
        .into_iter()
        .map(|(key, mut view)| {
            view.answers = answer_views(&key, visiting.get(&key));
            view.late_files_bytes = asset_game::late_files_used(&key);
            let name = names.remove(&key).filter(|name| *name != key);
            view.name = name
                .or_else(|| sites::name_of(&key))
                .unwrap_or_else(|| key.clone());
            view.server = key;
            view
        })
        .collect();
    views.sort_by_cached_key(|view| (view.name.to_lowercase(), view.server.clone()));
    views
}

fn answer_views(key: &str, visit: Option<&Visit>) -> Vec<AnswerView> {
    let (yes, no) = answers(key);
    let view = |permission: &Permission, allowed, visit| AnswerView {
        permission: permission.clone(),
        allowed,
        visit,
    };
    let kept = (yes.iter().map(|one| view(one, true, false)))
        .chain(no.iter().map(|one| view(one, false, false)));
    let once = visit.into_iter().flat_map(|visit| &visit.allowed);
    let mut views: Vec<AnswerView> = kept.chain(once.map(|one| view(one, true, true))).collect();
    views.sort_by_cached_key(|view| (view.permission.rank(), view.permission.clone(), !view.visit));
    // A yes for this visit is the newer word on the same thing.
    views.dedup_by(|later, first| later.permission == first.permission);
    views
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(kind: &str) -> Permission {
        Permission::of(kind, None).unwrap()
    }

    #[test]
    fn only_permissions_this_launcher_knows_exist() {
        for kind in [SCREENSHOTS, MICROPHONE, SCREEN, LATE_FILES] {
            assert!(Permission::of(kind, None).is_some());
            assert!(Permission::of(kind, Some("more")).is_none());
        }
        assert!(Permission::of(PROFILE, Some("email")).is_some());
        assert!(Permission::of(PROFILE, Some("nickname")).is_none());
        assert!(Permission::of(SITE, Some("https://a.example.com")).is_some());
        assert!(Permission::of(SITE, Some("https://a.example.com/x")).is_none());
        assert!(Permission::of(FILES, None).is_none(), "files have sizes");
    }

    #[test]
    fn only_this_time_ends_with_its_own_visit() {
        let mut visits = Visits::default();
        let microphone = of(MICROPHONE);
        visits.begins("srv", BTreeSet::from([microphone.clone()]));
        let first = visits.now["srv"].number;
        assert!(visits.allows("srv", &microphone));
        assert!(!visits.allows("srv", &of(SCREEN)));
        assert!(!visits.allows("other", &microphone));
        // They join the same server again before the old game is quite gone.
        visits.begins("srv", BTreeSet::from([microphone.clone()]));
        assert!(!visits.ends("srv", first), "the new visit goes on");
        assert!(visits.allows("srv", &microphone));
        let second = visits.now["srv"].number;
        assert!(visits.ends("srv", second));
        assert!(!visits.allows("srv", &microphone));
        // A join on which it was not allowed again.
        visits.begins("srv", BTreeSet::new());
        assert!(!visits.allows("srv", &microphone));
    }

    #[test]
    fn a_visits_yes_goes_when_it_is_taken_back() {
        let key = "permissions-taken-back";
        begins(key, &BTreeSet::from([of(SCREEN), of(MICROPHONE)]));
        take_back(key, &of(SCREEN));
        assert!(!visits().allows(key, &of(SCREEN)));
        assert!(visits().allows(key, &of(MICROPHONE)));
        let number = visit_number(key).unwrap();
        ends(key, number);
        assert_eq!(visit_number(key), None);
    }
}
