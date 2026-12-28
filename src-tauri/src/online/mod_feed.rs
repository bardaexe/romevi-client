// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! New versions of ROME VI for games another launcher starts, and the repair of the one there is
//! ([`super::mod_home`]): product `mod` on the portal, a ZIP that holds one version's folder.
//!
//! What is in it is loaded into a game, so nothing is taken without a manifest signed with a key
//! this launcher carries, of exactly this download, that names every file. The version is laid in a
//! folder of its own while the game runs, its manifest last, and used at the game's next start. A
//! version whose files were changed or lost gets those files back in place.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;

use super::client::{self, Build, Package};
use super::feed::Channel;
use super::mod_home::{self, Manifest, Version};
use crate::net::release_manifest::{self, Wanted};

const PRODUCT: &str = "mod";
/// The package's file name on the portal.
const FILE: &str = "romevi-mod-windows.zip";
/// The package's own list of its files, which the portal reads. It is the one entry the manifest
/// does not name.
const LIST: &str = "SHA256SUMS";
/// Where a version is made before it is put among the installed ones.
const MAKING: &str = "downloading";
/// Where its package is downloaded to, with the part of an earlier try.
const DOWNLOADS: &str = "downloads";
/// The file that says who brings a version, and how long another program is waited for.
const TURN: &str = "update.lock";
const TURN_WAIT: Duration = Duration::from_secs(1);
/// How many versions stay: the newest, and the one to go back to.
const KEPT: usize = 2;

/// How soon a version that could not be brought is tried for again while the game runs, and how many
/// tries a game's start has.
const AGAIN: Duration = Duration::from_secs(5 * 60);
const TRIES: u32 = 5;
/// How often a wait looks whether the game still runs.
const LOOK: Duration = Duration::from_secs(1);

/// Where versions come from: the portal ([`Portal`]); tests bring their own.
pub(crate) trait Source {
    /// The downloads the portal lists, as it answers them.
    fn listed(&self) -> Result<Vec<u8>, String>;
    /// The signed manifest of a release; none for one without.
    fn manifest(&self, id: &str) -> Result<Option<String>, String>;
    /// The release's package at `to`, checked against the size and SHA-256 the portal gave.
    fn package(&self, build: &Build, to: &Path) -> Result<(), String>;
}

struct Portal;

impl Source for Portal {
    fn listed(&self) -> Result<Vec<u8>, String> {
        client::read_answer(client::portal_get("/api/v1/downloads")?)
    }

    fn manifest(&self, id: &str) -> Result<Option<String>, String> {
        let answer = client::portal_get(&format!("/api/v1/downloads/{id}/manifest"))?;
        let bytes = client::read_up_to(answer, release_manifest::ANSWER_MAX)?;
        Ok(release_manifest::of_answer(&bytes))
    }

    fn package(&self, build: &Build, to: &Path) -> Result<(), String> {
        let package = Package {
            name: FILE,
            size: build.size,
            sha256: &build.sha256,
        };
        client::fetch(client::Released::new(&build.id), &package, to, &|_| {})
    }
}

/// How it is with the next version, for the player's Game page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Update {
    Downloading,
    /// Used at the game's next start.
    Ready {
        version: String,
    },
    Failed {
        why: String,
    },
}

static NOW: Mutex<Option<Update>> = Mutex::new(None);

pub(crate) fn update() -> Option<Update> {
    NOW.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn is_now(update: Option<Update>) {
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = update;
}

/// The number of the last [`follow`]: an earlier one ends.
static FOLLOWS: AtomicU64 = AtomicU64::new(0);
/// How many threads bring a version now.
static BRINGING: AtomicUsize = AtomicUsize::new(0);

/// Whether a version is being brought: the program that does it stays that long.
pub(crate) fn bringing() -> bool {
    BRINGING.load(Ordering::Acquire) > 0
}

/// [`bringing`] while it lives.
struct Brings;

impl Brings {
    fn begin() -> Self {
        BRINGING.fetch_add(1, Ordering::AcqRel);
        Self
    }
}

impl Drop for Brings {
    fn drop(&mut self) {
        BRINGING.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Looks for a newer version than the one in `folder`, which a game that just started runs, on a thread
/// of its own: once, and a few times again after a failure ([`TRIES`]), for as long as a game is
/// `there` and no other one asked for the same. What is being brought when the game ends is brought to
/// its end. `changed` hears of every step. A version made on this PC follows no channel.
pub(crate) fn follow(
    folder: &Path,
    changed: impl Fn() + Send + 'static,
    there: impl Fn() -> bool + Send + 'static,
) {
    let keys = mod_home::keys();
    let channel = mod_home::manifest(folder, &keys)
        .ok()
        .and_then(|manifest| Channel::parse(&manifest.channel));
    let Some(channel) = channel else { return };
    let spawned = std::thread::Builder::new().name("romevi-mod-update".into());
    let _ = spawned.spawn(move || {
        crate::platform::let_others_first();
        is_now(None);
        let turn = FOLLOWS.fetch_add(1, Ordering::AcqRel) + 1;
        tries(&|| look(channel, &keys, &changed), &|| {
            let since = Instant::now();
            while since.elapsed() < AGAIN {
                if !there() || FOLLOWS.load(Ordering::Acquire) != turn {
                    return false;
                }
                std::thread::sleep(LOOK);
            }
            true
        });
    });
}

/// `look` once, and again while it fails and `goes_on` after its wait: [`TRIES`] in all.
fn tries(look: &dyn Fn() -> bool, goes_on: &dyn Fn() -> bool) {
    for tried in 1..=TRIES {
        if look() || tried == TRIES || !goes_on() {
            return;
        }
    }
}

/// One look for a newer version, which is brought if there is one. Whether it was no failure.
fn look(channel: Channel, keys: &[&str], changed: &dyn Fn()) -> bool {
    let _brings = Brings::begin();
    let begins = || {
        is_now(Some(Update::Downloading));
        changed();
    };
    let done = match bring(&mod_home::home(), channel, keys, &Portal, &begins) {
        // What an earlier look brought is still there for the next start.
        Ok(None) => {
            if !matches!(update(), Some(Update::Ready { .. })) {
                is_now(None);
            }
            true
        }
        Ok(Some(version)) => {
            is_now(Some(Update::Ready { version }));
            // The game may have ended meanwhile, with the older first DLL left in its folder.
            super::attached::after::renew_first_dll();
            true
        }
        Err(why) => {
            eprintln!("ROME VI for other launchers was not updated: {why}");
            let why = crate::core::i18n::localize(&why);
            is_now(Some(Update::Failed { why }));
            false
        }
    };
    changed();
    done
}

/// Brings a complete version when there is none, and puts back what is wrong of the newest one:
/// ROME VI in a game asks for it when it has nothing it may load. Blocks on the network.
pub(crate) fn repair() -> Result<Option<String>, String> {
    let (home, keys) = (mod_home::home(), mod_home::keys());
    if keys.is_empty() {
        return Err(no_key());
    }
    let channel = mod_home::installed(&home)
        .into_iter()
        .filter_map(|(_, folder)| mod_home::manifest(&folder, &keys).ok())
        .find_map(|manifest| Channel::parse(&manifest.channel));
    let channel = channel.unwrap_or(Channel::Release);
    bring(&home, channel, &keys, &Portal, &|| {})
}

/// Once a game has ended: ROME VI's own first DLL in its mods folders is brought to the newest
/// version's, on a thread of its own.
pub(super) fn renew_first_dll(mods_folders: Vec<PathBuf>) {
    let brings = Brings::begin();
    let spawned = std::thread::Builder::new().name("romevi-first-dll".into());
    let _ = spawned.spawn(move || {
        let _brings = brings;
        let keys = mod_home::keys();
        if let Some(folder) = mod_home::newest(&mod_home::home(), &keys) {
            renew_in(&mods_folders, &folder, &keys);
        }
    });
}

/// Replaces `romevi.dll` in each of `mods_folders` with the one of the version in `folder`. Only a file
/// whose SHA-256 is one ROME VI gave out is touched: the name says nothing. It is swapped whole, and
/// whatever fails leaves the old one, which goes on working. How many were replaced.
fn renew_in(mods_folders: &[PathBuf], folder: &Path, keys: &[&str]) -> usize {
    let Some((new, sha256, known)) = mod_home::first_dlls(folder, keys) else {
        return 0;
    };
    let ours = |file: &Path| {
        // One a mod manager linked here is the manager's to change.
        let plain = std::fs::symlink_metadata(file).is_ok_and(|known| known.is_file());
        let found = plain.then(|| super::client_runtimes::file_sha256(file).ok());
        found.flatten().filter(|found| known.contains(found))
    };
    let mut renewed = 0;
    for mods in mods_folders {
        let file = mods.join(super::attached::OWN_MOD);
        if ours(&file).is_none_or(|found| found == sha256) {
            continue;
        }
        // No runtime loads a file of this ending.
        let beside = mods.join(format!("{}.new", super::attached::OWN_MOD));
        let swapped = std::fs::copy(&new, &beside)
            .and_then(|_| super::client_runtimes::file_sha256(&beside))
            .is_ok_and(|written| written == sha256)
            && std::fs::rename(&beside, &file).is_ok();
        if swapped {
            renewed += 1;
        } else {
            let _ = std::fs::remove_file(&beside);
        }
    }
    renewed
}

fn no_key() -> String {
    msg_str!("This launcher has no key to check ROME VI's files with.").into()
}

fn not_signed() -> String {
    msg_str!("The download is not one ROME VI signed, so it was not used.").into()
}

/// The channel's version laid in `home` when it is newer than the newest complete one there: its
/// name, or none when nothing is to do. `begins` is called before the package is downloaded.
fn bring(
    home: &Path,
    channel: Channel,
    keys: &[&str],
    source: &dyn Source,
    begins: &dyn Fn(),
) -> Result<Option<String>, String> {
    if keys.is_empty() {
        return Err(no_key());
    }
    let Some(build) = client::pick(&source.listed()?, PRODUCT, FILE, channel)? else {
        return Ok(None);
    };
    let Some(offered) = Version::parse(&build.version) else {
        return Ok(None);
    };
    std::fs::create_dir_all(home).map_err(not_laid)?;
    // Another program of ROME VI is at it already.
    let Some(_turn) = crate::platform::Turn::take(&home.join(TURN), TURN_WAIT) else {
        return Ok(None);
    };
    let whole = |folder: &Path| {
        mod_home::manifest(folder, keys).is_ok_and(|manifest| {
            wrong(folder, &manifest).is_empty() && strange(folder, &manifest).is_empty()
        })
    };
    let newest = mod_home::installed(home)
        .into_iter()
        .find(|(_, folder)| whole(folder));
    if newest.is_some_and(|(version, _)| version >= offered) {
        return Ok(None);
    }
    let text = source.manifest(&build.id)?.ok_or_else(not_signed)?;
    let manifest = confirmed(&text, &build, channel, keys)?;
    begins();
    let making = home.join(MAKING);
    let _ = std::fs::remove_dir_all(&making);
    std::fs::create_dir_all(&making).map_err(not_laid)?;
    // What came of an earlier download is gone on with: it is not made in the folder above.
    let downloads = home.join(DOWNLOADS);
    std::fs::create_dir_all(&downloads).map_err(not_laid)?;
    let archive = downloads.join(FILE);
    let laid = source.package(&build, &archive).and_then(|()| {
        let laid = lay(&archive, &text, &manifest, home, &making);
        let _ = std::fs::remove_dir_all(&downloads);
        laid
    });
    let _ = std::fs::remove_dir_all(&making);
    laid?;
    prune(home, &whole);
    Ok(Some(build.version))
}

fn not_laid(error: std::io::Error) -> String {
    msg!("ROME VI's files could not be written: {error}")
}

/// The manifest `text`, when it is signed with one of `keys`, of exactly this `build`, and names the
/// files the game loads.
fn confirmed(
    text: &str,
    build: &Build,
    channel: Channel,
    keys: &[&str],
) -> Result<Manifest, String> {
    let wanted = Wanted {
        product: PRODUCT,
        channel: channel.id(),
        platform: "windows",
        version: &build.version,
        name: FILE,
        size: build.size,
        sha256: &build.sha256,
    };
    let manifest = release_manifest::open(text, keys)
        .ok()
        .filter(|manifest| release_manifest::names(manifest, &wanted))
        .and_then(mod_home::of_a_version)
        .ok_or_else(not_signed)?;
    let named = |path: &&str| manifest.files.iter().any(|file| file.path == *path);
    if mod_home::IN_GAME.iter().all(named) {
        Ok(manifest)
    } else {
        Err(not_signed())
    }
}

/// The folder of a version with the launcher that runs beside a game. ROME VI in the game starts it
/// only when nothing unsigned lies beside it, where Windows would load a DLL from.
const LAUNCHER: &str = "launcher";

/// What lies in the launcher's folder of the version in `folder` and is not in `manifest`.
fn strange(folder: &Path, manifest: &Manifest) -> Vec<PathBuf> {
    let known: Vec<PathBuf> = (manifest.files.iter())
        .map(|file| mod_home::at(folder, &file.path))
        .collect();
    let entries = std::fs::read_dir(folder.join(LAUNCHER))
        .into_iter()
        .flatten();
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !known.iter().any(|known| known.starts_with(path)))
        .collect()
}

/// The files of `manifest` that are missing in `folder` or are not as it says, by their paths.
fn wrong(folder: &Path, manifest: &Manifest) -> Vec<String> {
    let files = manifest.files.iter();
    files
        .filter(|file| !file.is_in(folder))
        .map(|file| file.path.clone())
        .collect()
}

/// Lays the version in `archive` among the installed ones: a new one is made whole in `making`
/// first; of one that is there already only the wrong files are replaced, as a game may run it.
fn lay(
    archive: &Path,
    text: &str,
    manifest: &Manifest,
    home: &Path,
    making: &Path,
) -> Result<(), String> {
    let folder = mod_home::folder_of(home, &manifest.version).ok_or_else(not_signed)?;
    let made = making.join(&manifest.version);
    unpack(archive, manifest, &made)?;
    if !folder.exists() {
        std::fs::write(made.join(mod_home::MANIFEST), text).map_err(not_laid)?;
        std::fs::create_dir_all(folder.parent().unwrap_or(home)).map_err(not_laid)?;
        std::fs::rename(&made, &folder).map_err(not_laid)?;
        // Read once where they lie now: a virus scanner looks at a new file the first time it is
        // read, and a game that starts does not wait for that then.
        return if wrong(&folder, manifest).is_empty() {
            Ok(())
        } else {
            Err(not_signed())
        };
    }
    for path in strange(&folder, manifest) {
        let removed = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        removed.map_err(not_laid)?;
    }
    for path in wrong(&folder, manifest) {
        let (from, to) = (mod_home::at(&made, &path), mod_home::at(&folder, &path));
        std::fs::create_dir_all(to.parent().unwrap_or(&folder)).map_err(not_laid)?;
        std::fs::rename(from, to).map_err(not_laid)?;
    }
    let new = made.join(mod_home::MANIFEST);
    std::fs::write(&new, text).map_err(not_laid)?;
    std::fs::rename(new, folder.join(mod_home::MANIFEST)).map_err(not_laid)
}

/// The package's files in `folder`, each as the manifest says: one that is not, one that is missing
/// and one the manifest does not name refuse the whole package.
fn unpack(archive: &Path, manifest: &Manifest, folder: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive).map_err(not_laid)?;
    let mut package = zip::ZipArchive::new(file).map_err(|_| not_signed())?;
    for index in 0..package.len() {
        let entry = package.by_index(index).map_err(|_| not_signed())?;
        let name = entry.name().map_err(|_| not_signed())?;
        let name = name.trim_start_matches("./").to_owned();
        if entry.is_dir() || name == LIST {
            continue;
        }
        let known = manifest.files.iter().find(|file| file.path == name);
        let to = mod_home::at(folder, &known.ok_or_else(not_signed)?.path);
        std::fs::create_dir_all(to.parent().unwrap_or(folder)).map_err(not_laid)?;
        let mut out = std::fs::File::create(&to).map_err(not_laid)?;
        // Never more than it says, whatever is in the stream.
        let size = entry.size();
        std::io::copy(&mut entry.take(size), &mut out).map_err(not_laid)?;
    }
    if wrong(folder, manifest).is_empty() {
        Ok(())
    } else {
        Err(not_signed())
    }
}

/// Removes the versions older than the [`KEPT`] newest whole ones. One a game runs cannot be moved
/// and stays.
fn prune(home: &Path, whole: &dyn Fn(&Path) -> bool) {
    let mut kept = 0;
    for (_, folder) in mod_home::installed(home) {
        if kept < KEPT {
            kept += usize::from(whole(&folder));
            continue;
        }
        let aside = home.join(MAKING);
        let _ = std::fs::remove_dir_all(&aside);
        if std::fs::rename(&folder, &aside).is_ok() {
            let _ = std::fs::remove_dir_all(&aside);
        }
    }
}

#[cfg(test)]
#[path = "mod_feed_tests.rs"]
mod tests;
