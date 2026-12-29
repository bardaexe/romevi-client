// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A server's mods onto this PC, after the player's yes and before the game goes there: every package
//! from its source (or from the server), checked against the pinned size and hash, looked into, and put
//! where the game takes it from. Files go into the game's asset cache, programs into the packages.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::addresses::{Hosts, Pinned, VIPER_MODS_HOST};
use super::block_list;
use super::blocked::Blocked;
use super::listing::{Deliver, Row, FROM_THE_SERVER, VICE_MODS};
use super::packages::{self, Looked};
use crate::net::transfer::{self, hooked, Hooks, STOPPED};
use crate::online::assets::{self, Cache, Resource, Source as _, PIECE};
use crate::online::join::Lease;
use crate::online::preflight::Player;
use crate::online::quic::Link;
use crate::platform::Scanned;

/// How long one answer of the server may take.
const ANSWER: Duration = Duration::from_secs(30);
/// How often a download looks whether the player stopped it.
const LOOK: Duration = Duration::from_millis(100);
/// What the name of a mod's files in the server's list of files begins with.
const RESOURCE: &str = "mod-";

/// Where one try for a package goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Server,
    Address(String),
    ViceMods,
}

/// The ways to `row`'s package, one after the other.
fn ways(row: &Row) -> Vec<Way> {
    let first = match row.deliver {
        Deliver::Server => Way::Server,
        Deliver::Source if row.source == VICE_MODS => Way::ViceMods,
        Deliver::Source => Way::Address(row.url.clone()),
    };
    let second = row.second.as_deref().map(|second| match second {
        FROM_THE_SERVER => Way::Server,
        address => Way::Address(address.to_owned()),
    });
    std::iter::once(first).chain(second).collect()
}

/// Brings `row`'s package to a file by one way (tests bring it themselves).
pub(super) trait Fetch {
    fn fetch(&mut self, row: &Row, way: &Way, to: &Path) -> Result<(), String>;
}

/// Where everything of this goes and comes from.
pub(super) struct Places<'a> {
    /// `server-mods`.
    pub home: &'a Path,
    pub cache: &'a Cache,
    /// The files the server lists, by resource.
    pub listed: &'a [Resource],
    pub blocked: &'a Blocked,
    pub scan: fn(&str, &[u8]) -> Scanned,
}

fn cannot(row: &Row, why: &str) -> String {
    if why == STOPPED {
        return why.to_owned();
    }
    msg!(
        "This server's mod {name} cannot be downloaded: {why}",
        name = row.name
    )
}

impl Places<'_> {
    /// Whether every file of `row` that the server lists is here.
    fn has_files(&self, row: &Row) -> bool {
        let name = format!("{RESOURCE}{}", row.id);
        let resource = self.listed.iter().find(|resource| resource.name == name);
        resource.is_some_and(|resource| {
            !resource.files.is_empty() && resource.files.iter().all(|file| self.cache.has(file))
        })
    }

    /// Whether `row`'s package has to be fetched, as far as names and sizes say.
    fn lacks(&self, row: &Row) -> bool {
        if row.program {
            return !packages::has(self.home, row);
        }
        row.deliver == Deliver::Source && !self.has_files(row)
    }

    /// Whether something of `mods` is missing here that only Vice Mods has.
    pub(super) fn lacks_from_vice_mods(&self, mods: &[Row]) -> bool {
        mods.iter()
            .any(|row| self.lacks(row) && ways(row) == [Way::ViceMods])
    }

    /// Looks into the package of `row` at `path`; one that may not be used is deleted.
    fn look(&self, row: &Row, path: &Path) -> Result<Looked, String> {
        let looked = std::fs::read(path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| {
                let looked = packages::look(row, &bytes, self.scan)?;
                let hashes = packages::hashes_in(row, &bytes);
                match block_list::refuses(self.blocked, row, &hashes, super::now()) {
                    Some(why) => Err(why),
                    None => Ok(looked),
                }
            });
        if looked.is_err() {
            let _ = std::fs::remove_file(path);
        }
        looked
    }

    /// Fetches `row`'s package to a new file: where it is.
    fn get(&self, row: &Row, fetch: &mut dyn Fetch) -> Result<PathBuf, String> {
        let to = packages::path_of(self.home, &row.sha256).with_extension("new");
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder).map_err(|error| cannot(row, &error.to_string()))?;
        }
        let mut why = String::new();
        for way in ways(row) {
            match fetch.fetch(row, &way, &to) {
                Ok(()) => return Ok(to),
                Err(error) if error == STOPPED => return Err(error),
                Err(error) => why = error,
            }
        }
        Err(cannot(row, &why))
    }

    /// Fetches `row` and puts it in its place. `false`: it is a program, and the player allowed files.
    fn put(&self, row: &Row, fetch: &mut dyn Fetch) -> Result<bool, String> {
        let new = self.get(row, fetch)?;
        let looked = self.look(row, &new).map_err(|why| cannot(row, &why))?;
        let done = match looked {
            Looked::Program if row.program => {
                let kept = packages::path_of(self.home, &row.sha256);
                std::fs::rename(&new, &kept)
                    .and_then(|()| crate::platform::mark_from_internet(&kept))
                    .map(|()| true)
            }
            Looked::Program => Ok(false),
            Looked::Files(files) => files
                .iter()
                .try_for_each(|file| self.cache.put(&file.bytes))
                .map(|()| true),
        };
        let _ = std::fs::remove_file(&new);
        let done = done.map_err(|error| cannot(row, &error.to_string()))?;
        if done && !row.program && !self.has_files(row) {
            let why = msg_str!("the files in it are not the ones the server named");
            return Err(cannot(row, why));
        }
        Ok(done)
    }

    /// Everything `mods` need onto this PC. The ids of those that turned out to be programs though the
    /// server said files: nothing of them is kept, and the player is asked again.
    pub(super) fn bring(&self, mods: &[Row], fetch: &mut dyn Fetch) -> Result<Vec<String>, String> {
        let mut programs = Vec::new();
        for row in mods {
            let kept = packages::path_of(self.home, &row.sha256);
            let hash = std::slice::from_ref(&row.sha256);
            if let Some(why) = block_list::refuses(self.blocked, row, hash, super::now()) {
                if block_list::blocks(self.blocked, row, hash).is_some() {
                    let _ = std::fs::remove_file(&kept);
                }
                return Err(why);
            }
            // One that is here is looked into again: it may have been changed, or a file in it blocked.
            if row.program && packages::has(self.home, row) && self.look(row, &kept).is_ok() {
                continue;
            }
            if self.lacks(row) && !self.put(row, fetch)? {
                programs.push(row.id.clone());
            }
        }
        Ok(programs)
    }

    /// The bytes [`Self::bring`] would fetch.
    pub(super) fn missing(&self, mods: &[Row]) -> u64 {
        let lacking = mods.iter().filter(|row| self.lacks(row));
        lacking.map(|row| row.size).sum()
    }
}

/// The server's files by resource, on a stream of their own; none for a server that streams none.
pub(super) fn listed(link: &Link, lease: &Lease, protocol: &str) -> Result<Vec<Resource>, String> {
    let mut line = link.open(ANSWER)?;
    if !assets::open(&mut line, protocol, &lease.token)? {
        return Ok(Vec::new());
    }
    assets::resources(&mut line)
}

/// Packages from the internet and from the server the launcher is joined to.
pub(super) struct Net<'a, 'p> {
    pub link: &'a Link,
    pub lease: &'a Lease,
    pub protocol: &'a str,
    pub blocked: &'a Blocked,
    pub player: &'a mut Player<'p>,
    /// The bytes there are, and all of them.
    pub done: u64,
    pub total: u64,
}

/// The source a site is known by in the block list.
fn source_of(address: &str) -> &'static str {
    let url = url::Url::parse(address).ok();
    match url.as_ref().and_then(url::Url::host_str) {
        Some("gitlab.com") => "gitlab",
        Some("codeberg.org") => "codeberg",
        Some(VIPER_MODS_HOST) => "vipermods",
        _ => "github",
    }
}

impl Net<'_, '_> {
    fn fetch_from_address(
        &mut self,
        row: &Row,
        url: String,
        hosts: Hosts,
        to: &Path,
    ) -> Result<(), String> {
        let (stop, got) = (Arc::new(AtomicBool::new(false)), AtomicU64::new(0));
        let before = self.done;
        let result = std::thread::scope(|scope| {
            let stopped = stop.clone();
            let got = &got;
            let download = scope.spawn(move || {
                let hooks = Hooks {
                    stopped: Box::new(move || stopped.load(Ordering::Acquire)),
                    ..Hooks::default()
                };
                let wanted = transfer::Wanted {
                    name: &row.name,
                    size: Some(row.size),
                    max: row.size,
                    sha256: Some(&row.sha256),
                };
                let source = Arc::new(Pinned { url, hosts });
                let hears = |bytes: u64, _: Option<u64>| got.store(bytes, Ordering::Release);
                hooked(hooks, || transfer::fetch(&wanted, to, source, &hears))
            });
            while !download.is_finished() {
                std::thread::sleep(LOOK);
                (self.player.progress)(before + got.load(Ordering::Acquire), self.total);
                if (self.player.stopped)() {
                    stop.store(true, Ordering::Release);
                }
            }
            download.join()
        });
        match result {
            Ok(result) => result.map(|_| ()),
            Err(_) => Err(msg_str!("the download ended by itself").into()),
        }
    }

    /// The package from the server, a piece at a time.
    fn fetch_from_server(&mut self, row: &Row, to: &Path) -> Result<(), String> {
        use std::io::Write;
        let mut line = self.link.open(ANSWER)?;
        let refused = || msg_str!("the server does not hand it out").to_owned();
        if !assets::open(&mut line, self.protocol, &self.lease.token)? {
            return Err(refused());
        }
        let mut file = std::fs::File::create(to).map_err(|error| error.to_string())?;
        let mut offset = 0;
        while offset < row.size {
            if (self.player.stopped)() {
                return Err(STOPPED.into());
            }
            let piece = line.data(&format!("ASSET {} {offset}", row.blake3), PIECE)?;
            offset += piece.len() as u64;
            if piece.is_empty() || offset > row.size {
                return Err(refused());
            }
            file.write_all(&piece).map_err(|error| error.to_string())?;
            (self.player.progress)(self.done + offset, self.total);
        }
        Ok(())
    }
}

impl Fetch for Net<'_, '_> {
    fn fetch(&mut self, row: &Row, way: &Way, to: &Path) -> Result<(), String> {
        match way {
            Way::Server => self.fetch_from_server(row, to)?,
            Way::Address(address) => {
                if let Some(why) = self.blocked.off(source_of(address)) {
                    return Err(why);
                }
                self.fetch_from_address(row, address.clone(), Hosts::Open, to)?;
            }
            Way::ViceMods => {
                let address = super::vice_mods::address(self.blocked, row, self.player.stopped)?;
                self.fetch_from_address(row, address, Hosts::ViceMods, to)?;
            }
        }
        self.done += row.size;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::listing::testing::a_mod;
    use super::super::sha256;
    use super::*;
    use crate::online::assets::Listed;
    use std::collections::BTreeMap;

    /// Packages by hash, and every try.
    #[derive(Default)]
    struct Shelf {
        packages: BTreeMap<String, Vec<u8>>,
        tried: Vec<Way>,
        /// The ways that bring nothing.
        broken: Vec<Way>,
    }

    impl Fetch for Shelf {
        fn fetch(&mut self, row: &Row, way: &Way, to: &Path) -> Result<(), String> {
            self.tried.push(way.clone());
            if self.broken.contains(way) {
                return Err("no answer".into());
            }
            let bytes = self.packages.get(&row.sha256).ok_or("not there")?;
            std::fs::write(to, bytes).map_err(|e| e.to_string())
        }
    }

    fn dictionary() -> Vec<u8> {
        let mut bytes = b"RSC8\x03\x1f\0\0\x10\0\0\0\0\0\0\0".to_vec();
        bytes.resize(32, 0);
        bytes
    }

    fn files_mod() -> Row {
        Row {
            url: "https://github.com/a/b/releases/download/v1/bench.ztd".into(),
            ..a_mod("bench", false, &dictionary())
        }
    }

    fn listing_of(bytes: &[u8]) -> Vec<Resource> {
        vec![Resource {
            name: "mod-bench".into(),
            files: vec![Listed {
                size: bytes.len() as u64,
                hash: blake3::hash(bytes).to_hex().to_string(),
            }],
        }]
    }

    fn today() -> Blocked {
        Blocked {
            format: 1,
            serial: 1,
            issued: super::super::now(),
            ..Blocked::default()
        }
    }

    struct Pc {
        home: PathBuf,
        cache: Cache,
    }

    impl Pc {
        fn new(name: &str) -> Self {
            let home = super::super::testing::folder(name);
            let cache = Cache::new(&home.join("game"));
            Self { home, cache }
        }

        fn places<'a>(&'a self, listed: &'a [Resource], blocked: &'a Blocked) -> Places<'a> {
            Places {
                home: &self.home,
                cache: &self.cache,
                listed,
                blocked,
                scan: |_, _| Scanned::NothingFound,
            }
        }
    }

    fn shelf(packages: &[&[u8]]) -> Shelf {
        let packages = packages.iter().map(|one| (sha256(one), one.to_vec()));
        Shelf {
            packages: packages.collect(),
            ..Shelf::default()
        }
    }

    #[test]
    fn files_go_into_the_games_cache_and_are_fetched_once() {
        let pc = Pc::new("bring-files");
        let (row, listed, blocked) = (files_mod(), listing_of(&dictionary()), today());
        let places = pc.places(&listed, &blocked);
        assert_eq!(places.missing(std::slice::from_ref(&row)), 32);
        let mut shelf = shelf(&[&dictionary()]);
        let mods = [row];
        assert_eq!(places.bring(&mods, &mut shelf), Ok(Vec::new()));
        assert!(pc.cache.has(&listed[0].files[0]));
        assert_eq!(places.bring(&mods, &mut shelf), Ok(Vec::new()));
        assert_eq!((shelf.tried.len(), places.missing(&mods)), (1, 0));
        // The server hands these out itself, with its other files.
        let from_server = Row {
            deliver: Deliver::Server,
            ..a_mod("lamp", false, b"lamp")
        };
        assert_eq!(places.bring(&[from_server], &mut shelf), Ok(Vec::new()));
        assert_eq!(shelf.tried.len(), 1);
    }

    #[test]
    fn files_that_are_a_program_or_others_than_listed_are_not_kept() {
        let pc = Pc::new("bring-lie");
        let blocked = today();
        let program = b"MZ hidden".to_vec();
        let lie = Row {
            url: "https://github.com/a/b/bench.ztd".into(),
            ..a_mod("bench", false, &program)
        };
        let places = pc.places(&[], &blocked);
        let asked = places.bring(std::slice::from_ref(&lie), &mut shelf(&[&program]));
        assert_eq!(asked, Ok(vec!["bench".to_owned()]));
        assert!(!packages::path_of(&pc.home, &lie.sha256).exists());
        let others = listing_of(b"another file");
        let places = pc.places(&others, &blocked);
        assert!(places
            .bring(&[files_mod()], &mut shelf(&[&dictionary()]))
            .is_err());
    }

    #[test]
    fn a_program_is_kept_under_its_hash_and_a_changed_one_is_fetched_again() {
        let pc = Pc::new("bring-program");
        let (package, blocked) = (b"MZ menu".to_vec(), today());
        let row = Row {
            second: Some("server".into()),
            ..a_mod("menu", true, &package)
        };
        let places = pc.places(&[], &blocked);
        let mut shelf = shelf(&[&package]);
        shelf.broken = vec![Way::Address(row.url.clone())];
        let mods = [row.clone()];
        assert_eq!(places.bring(&mods, &mut shelf), Ok(Vec::new()));
        assert_eq!(shelf.tried.last(), Some(&Way::Server), "the second source");
        let kept = packages::path_of(&pc.home, &row.sha256);
        assert_eq!(std::fs::read(&kept).unwrap(), package);
        std::fs::write(&kept, b"MZ evil").unwrap();
        assert_eq!(places.bring(&mods, &mut shelf), Ok(Vec::new()));
        assert_eq!(std::fs::read(&kept).unwrap(), package);
        shelf.packages.clear();
        std::fs::remove_file(&kept).unwrap();
        let error = places.bring(&mods, &mut shelf).unwrap_err();
        assert!(error.contains("MENU") && error.contains("not there"));
    }

    #[test]
    fn a_token_is_needed_only_for_a_missing_mod_that_is_nowhere_else() {
        let pc = Pc::new("bring-vicemods");
        let blocked = today();
        let places = pc.places(&[], &blocked);
        let here = a_mod("lamps", true, b"MZ lamps");
        let only = Row {
            source: VICE_MODS.into(),
            ..a_mod("menu", true, b"MZ menu")
        };
        let also = Row {
            second: Some("server".into()),
            ..only.clone()
        };
        assert!(places.lacks_from_vice_mods(&[here.clone(), only.clone()]));
        assert!(!places.lacks_from_vice_mods(&[here, also]));
        let kept = packages::path_of(&pc.home, &only.sha256);
        std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
        std::fs::write(&kept, b"MZ menu").unwrap();
        assert!(!places.lacks_from_vice_mods(&[only]));
    }

    #[test]
    fn an_address_belongs_to_the_source_the_block_list_calls_it() {
        for (address, source) in [
            (
                "https://viper-mods.com/mods/v/lamps/1.0.0/lamps.zip",
                "vipermods",
            ),
            ("https://codeberg.org/a/b/lamps.zip", "codeberg"),
            ("https://release-assets.githubusercontent.com/a", "github"),
        ] {
            assert_eq!(source_of(address), source, "{address}");
        }
    }

    #[test]
    fn what_comes_is_checked_whatever_the_source_says() {
        let pc = Pc::new("bring-hash");
        let blocked = today();
        let row = a_mod("menu", true, b"MZ menu");
        let mut shelf = Shelf::default();
        shelf
            .packages
            .insert(row.sha256.clone(), b"MZ evil".to_vec());
        let places = pc.places(&[], &blocked);
        assert!(places
            .bring(std::slice::from_ref(&row), &mut shelf)
            .is_err());
        assert!(!packages::has(&pc.home, &row));
    }

    #[test]
    fn a_blocked_mod_is_not_even_fetched_and_a_kept_one_goes() {
        let pc = Pc::new("bring-blocked");
        let row = a_mod("menu", true, b"MZ menu");
        let mods = [row.clone()];
        let mut shelf = shelf(&[b"MZ menu"]);
        let too_old = Blocked::default();
        assert!(pc.places(&[], &too_old).bring(&mods, &mut shelf).is_err());
        assert!(shelf.tried.is_empty(), "a list that is too old");
        let fine = today();
        pc.places(&[], &fine).bring(&mods, &mut shelf).unwrap();
        let blocked: Blocked = serde_json::from_value(serde_json::json!({ "format": 1,
            "serial": 2, "issued": super::super::now(), "mods": [{ "sha256": row.sha256 }] }))
        .unwrap();
        assert!(pc.places(&[], &blocked).bring(&mods, &mut shelf).is_err());
        assert_eq!(shelf.tried.len(), 1);
        assert!(!packages::has(&pc.home, &row));
    }
}
