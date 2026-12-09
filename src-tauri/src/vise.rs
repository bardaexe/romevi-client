//! VISE (the VI Script Extender, letilav0/VISE, MIT): a mod loader beside a build's program, on
//! the Mods page, per build, on Windows. Opt-in: nothing is downloaded until the player presses
//! Install, and the launcher never hosts or mirrors VISE. Files come only from VISE's GitHub
//! releases. Mods for it (vise_mods.rs) come from the GitHub repositories the player adds.
//!
//! VISE's contract for launchers (its `docs/launcher-integration.md`, v0.3.1):
//! - It loads through `xinput1_4.dll`, a proxy beside the program (Windows looks beside a
//!   program first), which loads `vise_core.dll`, then `plugins/*.asi` in name order,
//!   `scripts/*.luau` and the loose overrides in `mods/`.
//! - The newest release's `VISE-Runner-Bundle-<version>-windows-x64.zip` has one top folder,
//!   taken off here. The release has a `SHA256SUMS.txt` for the zip, and the bundle one of its
//!   own for every file in it: both are checked, with the asset's own `digest` when GitHub gives
//!   one.
//! - An update overwrites the runtime, `profiles/` and the bundled plugins, and never the
//!   player's: `vise.ini`, `plugins/vise-menu-settings.json`, `plugins/vise-mnk.ini` (and any
//!   file `vise-bundle.json` lists as preserved), `mods/`, `scripts/` or another plugin.
//! - Off renames `xinput1_4.dll` to `xinput1_4.dll.off`. A plugin or script is off in
//!   `plugins/.disabled/` or `scripts/.disabled/`.
//! - A `xinput1_4.dll` that was there before is kept as `xinput1_4.dll.pre-vise.bak`, as VISE's
//!   own installer does, and put back on removal.
//!
//! Adapted from Ignition (zro-zro-zro-zro/Ignition, MIT), `Vise.cs`: the bundle's asset and its
//! top folder, `vise.ini` kept, VISE kept off when it was off, and VISE's own mouse and keyboard
//! plugin off on larp (larp reads mouse and keyboard itself; with both, the camera jitters).
//!
//! Beyond both: every file the launcher writes is in a record in the launcher's own folder for
//! the build (the `store`), so Remove takes out only those; the verified bundle is kept there so
//! a build update that replaces the program folder gets VISE back at the next Play
//! ([`before_play`]), which also updates VISE by itself when a newer release is out.
//!
//! VISE is either-or with Vice Mods VI's own VISE package (it must not be combined with a proxy
//! install) and with the launcher's PS4/PS5 pad bridge (pad_bridge.rs), which uses the same DLL
//! name. VISE also has a Linux `LD_PRELOAD` bundle; support for it here is later work.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub(crate) const REPO: &str = "letilav0/VISE";
const LATEST: &str = "https://api.github.com/repos/letilav0/VISE/releases/latest";

pub(crate) const PROXY: &str = "xinput1_4.dll";
const PROXY_OFF: &str = "xinput1_4.dll.off";
const BACKUP: &str = "xinput1_4.dll.pre-vise.bak";
const CORE: &str = "vise_core.dll";
const MANIFEST: &str = "vise-bundle.json";
const SUMS: &str = "SHA256SUMS.txt";
const LOG: &str = "vise.log";
/// VISE's own mouse and keyboard plugin: off on larp builds.
const MNK: &str = "plugins/vise-mnk.asi";
/// Where Vice Mods VI's VISE package lives, in the folder it deploys to.
const VICE_MODS_VISE: &str = "vicemods/plugins/vicemods/vise-menu/vise";

/// The player's files, never overwritten (and kept on Remove when changed).
const PRESERVED: &[&str] = &[
    "vise.ini",
    "plugins/vise-menu-settings.json",
    "plugins/vise-mnk.ini",
];
/// The bundle's files that are not VISE's own: its installer, read-me and lists.
const LEFT_OUT: &[&str] = &["Install-VISE.cmd", "README.md", "SHA256SUMS.txt"];

/// In the store: the record and the verified bundle.
const RECORD: &str = "record.json";
const BUNDLE: &str = "bundle.zip";

const MAX_ANSWER: u64 = 2 << 20;
const MAX_SUMS: u64 = 1 << 20;
const MAX_BUNDLE: u64 = 256 << 20;
const MAX_FILES: u64 = 512 << 20;
const MAX_ENTRIES: usize = 10_000;
/// The newest release is asked for at most this often (seconds).
pub(crate) const CHECK_EVERY: u64 = 60 * 60;

// ------------------------------------------------------------------ GitHub's answers

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(crate) struct GhAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
    /// `sha256:<hex>`, on assets uploaded since 2025.
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(crate) struct GhRelease {
    pub tag_name: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<GhAsset>,
}

impl GhAsset {
    /// The SHA-256 GitHub gives for the asset, lowercase hex.
    pub(crate) fn sha256(&self) -> Option<String> {
        let hex = self.digest.as_deref()?.strip_prefix("sha256:")?;
        is_sha(hex).then(|| hex.to_ascii_lowercase())
    }
}

fn is_sha(hex: &str) -> bool {
    hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A tag or version without its leading `v`.
pub(crate) fn bare(tag: &str) -> &str {
    tag.strip_prefix(['v', 'V']).unwrap_or(tag)
}

/// The numbers of a version (`v1.2.3-beta` gives 1, 2, 3), or none.
fn numbers(version: &str) -> Option<Vec<u64>> {
    let core = bare(version.trim()).split(['-', '+', ' ']).next()?;
    core.split('.')
        .map(|part| part.parse::<u64>().ok())
        .collect::<Option<Vec<u64>>>()
        .filter(|parts| !parts.is_empty())
}

/// Whether `latest` is newer than `installed`. Versions of numbers are compared as numbers; any
/// other different text counts as newer (a tag is the author's word for a new version).
pub(crate) fn is_newer(latest: &str, installed: &str) -> bool {
    match (numbers(latest), numbers(installed)) {
        (Some(mut a), Some(mut b)) => {
            let len = a.len().max(b.len());
            a.resize(len, 0);
            b.resize(len, 0);
            a > b || (a == b && installed.contains('-') && !latest.contains('-'))
        }
        _ => bare(latest.trim()) != bare(installed.trim()),
    }
}

/// The newest VISE release: its version, the Windows bundle and the release's checksum list.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Latest {
    pub version: String,
    pub bundle: GhAsset,
    pub sums: GhAsset,
}

fn bundle_pattern() -> &'static regex::Regex {
    static PATTERN: OnceLock<regex::Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        regex::Regex::new(r"^VISE-Runner-Bundle-(\d+(?:\.\d+){1,3})-windows-x64\.zip$").unwrap()
    })
}

/// Reads `releases/latest`: a release with the Windows bundle and a `SHA256SUMS.txt`.
pub(crate) fn parse_latest(bytes: &[u8]) -> Option<Latest> {
    let release: GhRelease = serde_json::from_slice(bytes).ok()?;
    if release.draft || release.prerelease {
        return None;
    }
    let (version, bundle) = release.assets.iter().find_map(|asset| {
        let found = bundle_pattern().captures(&asset.name)?;
        Some((found[1].to_owned(), asset.clone()))
    })?;
    let sums = release.assets.iter().find(|a| a.name == SUMS)?.clone();
    Some(Latest {
        version,
        bundle,
        sums,
    })
}

// ------------------------------------------------------------------ checksum lists

/// A `SHA256SUMS.txt` in GNU coreutils' form (`<sha256>  <path>`, or ` *<path>` for binary):
/// path to lowercase hex. None when a line is not one, or a path would leave its folder.
pub(crate) fn parse_sums(text: &str) -> Option<BTreeMap<String, String>> {
    let mut sums = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let (hex, rest) = line.split_at_checked(64)?;
        if !is_sha(hex) {
            return None;
        }
        let path = rest
            .strip_prefix("  ")
            .or_else(|| rest.strip_prefix(" *"))?;
        let parts = crate::build_zip::entry_parts(path)?;
        if parts.is_empty() {
            return None;
        }
        sums.insert(parts.join("/"), hex.to_ascii_lowercase());
    }
    Some(sums)
}

/// Whether `bytes` are what the list says for `path`.
pub(crate) fn sum_matches(sums: &BTreeMap<String, String>, path: &str, bytes: &[u8]) -> bool {
    sums.get(path).is_some_and(|hex| *hex == sha256(bytes))
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    hex(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// ------------------------------------------------------------------ the record

/// What the launcher put in a program folder for VISE, kept in the store.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Record {
    pub version: String,
    /// The bundle's file name and SHA-256, as kept in the store.
    pub asset: String,
    pub sha256: String,
    pub on: bool,
    /// A `xinput1_4.dll` that was there before became `xinput1_4.dll.pre-vise.bak`.
    pub backup: bool,
    /// Each bundle file written, by its path in the bundle, and the SHA-256 written.
    pub files: BTreeMap<String, String>,
    /// The player's files that the launcher wrote first (from the bundle): Remove deletes them
    /// when they are unchanged.
    pub created: BTreeMap<String, String>,
    /// VISE's mouse and keyboard plugin was put off by the launcher (larp).
    pub mnk_off: bool,
    /// The version before the last update, and when it went in (Unix seconds).
    pub updated_from: Option<String>,
    pub updated_at: u64,
}

pub(crate) fn read_record(store: &Path) -> Option<Record> {
    serde_json::from_slice(&fs::read(store.join(RECORD)).ok()?).ok()
}

fn write_record(store: &Path, record: &Record) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(record).map_err(|error| error.to_string())?;
    write_atomic(&store.join(RECORD), &bytes)
}

pub(crate) fn failed(error: impl std::fmt::Display) -> String {
    msg!("Could not change VISE's files: {error}")
}

/// A relative path (`/` between parts) under `root`.
pub(crate) fn under(root: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(root.to_path_buf(), |path, part| path.join(part))
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    fs::File::create(&part)
        .and_then(|mut file| file.write_all(bytes))
        .map_err(failed)?;
    if path.exists() {
        fs::remove_file(path).map_err(failed)?;
    }
    fs::rename(&part, path).map_err(failed)
}

/// Moves a file, across drives too.
pub(crate) fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    if to.exists() {
        fs::remove_file(to).map_err(failed)?;
    }
    if fs::rename(from, to).is_err() {
        fs::copy(from, to).map_err(failed)?;
        fs::remove_file(from).map_err(failed)?;
    }
    Ok(())
}

fn file_sha(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|bytes| sha256(&bytes))
}

/// The place a plugin or script is in when it is off: `plugins/.disabled/…`, `scripts/.disabled/…`.
pub(crate) fn disabled(relative: &str) -> Option<String> {
    let (top, rest) = relative.split_once('/')?;
    matches!(top, "plugins" | "scripts").then(|| format!("{top}/.disabled/{rest}"))
}

/// Deletes the empty folders in `dir`, then `dir` itself if it is empty.
pub(crate) fn remove_empty(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                remove_empty(&entry.path());
            }
        }
    }
    let _ = fs::remove_dir(dir);
}

// ------------------------------------------------------------------ what is in the folder

/// Why VISE is not offered for a build, or cannot go in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Blocker {
    /// Vice Mods VI's own VISE package is there: the two must not run together.
    ViceMods,
    /// The launcher's PS4/PS5 pad bridge is beside the program (the same DLL name).
    Pads,
    /// Another tool's VISE is there.
    OtherVise,
    /// A `xinput1_4.dll` from another tool, and a backup of an earlier one is already there.
    Foreign,
}

/// Vice Mods VI's VISE package in any of `dirs` (the program's folder, the game folder).
pub(crate) fn vice_mods_package(dirs: &[&Path]) -> bool {
    dirs.iter().any(|dir| under(dir, VICE_MODS_VISE).is_dir())
}

/// VISE in a program folder, for the window.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct State {
    pub installed: bool,
    pub on: bool,
    pub version: Option<String>,
    /// Installed, but its files are gone from the folder (an update replaced it): back at the
    /// next Play.
    pub missing: bool,
    pub blocker: Option<Blocker>,
    /// Updated by itself recently: the version before.
    pub updated_from: Option<String>,
    pub mnk_off: bool,
}

/// Whether `path` holds what the record says the launcher wrote as `relative`.
fn is_ours(path: &Path, record: &Record, relative: &str) -> bool {
    record
        .files
        .get(relative)
        .is_some_and(|hex| file_sha(path).as_deref() == Some(hex.as_str()))
}

pub(crate) fn state(dir: &Path, store: &Path, others: &[&Path], now: u64) -> State {
    let mut dirs = vec![dir];
    dirs.extend(others);
    let vice_mods = vice_mods_package(&dirs).then_some(Blocker::ViceMods);
    let Some(record) = read_record(store) else {
        return State {
            blocker: vice_mods.or_else(|| blocker_before_install(dir)),
            ..State::default()
        };
    };
    let on = is_ours(&dir.join(PROXY), &record, PROXY);
    let core = dir.join(CORE).is_file();
    let recent = now.saturating_sub(record.updated_at) < 3 * 24 * 60 * 60;
    State {
        installed: true,
        on: on && core,
        version: Some(record.version.clone()),
        missing: !core,
        blocker: vice_mods
            .or_else(|| (crate::pad_bridge::in_folder(dir) && !record.on).then_some(Blocker::Pads)),
        updated_from: record.updated_from.clone().filter(|_| recent),
        mnk_off: record.mnk_off,
    }
}

/// What stops a first install in `dir`, if anything (Vice Mods VI's package aside).
fn blocker_before_install(dir: &Path) -> Option<Blocker> {
    if crate::pad_bridge::in_folder(dir) {
        return Some(Blocker::Pads);
    }
    if dir.join(CORE).exists() || dir.join(MANIFEST).exists() || dir.join(PROXY_OFF).exists() {
        return Some(Blocker::OtherVise);
    }
    (dir.join(PROXY).exists() && dir.join(BACKUP).exists()).then_some(Blocker::Foreign)
}

pub(crate) fn blocker_text(blocker: Blocker) -> &'static str {
    match blocker {
        Blocker::ViceMods => msg_str!(
            "Script mods for this build are managed in Vice Mods VI, so the launcher's VISE stays out of it: the two must not run together."
        ),
        Blocker::Pads => msg_str!(
            "PS4/PS5 controllers (Settings) puts a file named xinput1_4.dll beside this build's program, and VISE needs that name. Turn PS4/PS5 controllers off first."
        ),
        Blocker::OtherVise => msg_str!(
            "This build's folder already has a VISE that another tool installed. The launcher leaves it alone."
        ),
        Blocker::Foreign => msg_str!(
            "This build's folder has an xinput1_4.dll from another tool, and a backup of an earlier one is already there. The launcher leaves both alone."
        ),
    }
}

// ------------------------------------------------------------------ install, update, remove

/// A bundle's files, checked against its own `SHA256SUMS.txt`, by their path in the bundle.
pub(crate) struct Bundle {
    pub files: Vec<(String, Vec<u8>)>,
    pub bundled_plugins: BTreeSet<String>,
    pub preserved: BTreeSet<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ManifestWire {
    schema: String,
    bundled_plugins: Vec<String>,
    preserved_user_files: Vec<String>,
}

fn not_vise() -> String {
    msg_str!("The download is not a VISE bundle the launcher can check: nothing was installed.")
        .to_owned()
}

fn too_large() -> String {
    msg_str!("The download is larger than it should be: nothing was kept.").to_owned()
}

/// The parts of a ZIP's entries without the one folder they all sit in, if they do.
pub(crate) fn strip_top(paths: &mut [Vec<String>]) {
    let Some(top) = paths.first().and_then(|p| p.first()).cloned() else {
        return;
    };
    if paths.iter().all(|p| p.len() > 1 && p[0] == top) {
        for p in paths.iter_mut() {
            p.remove(0);
        }
    }
}

/// Reads a bundle: every file VISE installs must be in its `SHA256SUMS.txt` with the same
/// SHA-256, and VISE's own files must be there.
pub(crate) fn read_bundle(zip: &Path) -> Result<Bundle, String> {
    let broken = |error: zip::result::ZipError| {
        msg!("The VISE download could not be read: {error}. Nothing was installed.")
    };
    let file = fs::File::open(zip).map_err(failed)?;
    let mut archive = zip::ZipArchive::new(file).map_err(broken)?;
    if archive.len() > MAX_ENTRIES {
        return Err(too_large());
    }
    let mut entries = Vec::new();
    let mut total = 0u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(broken)?;
        if entry.is_dir() {
            continue;
        }
        if entry.is_symlink() {
            return Err(not_vise());
        }
        let raw = entry.name().map_err(broken)?.into_owned();
        let parts = crate::build_zip::entry_parts(&raw).ok_or_else(not_vise)?;
        if parts.is_empty() {
            continue;
        }
        total = total.saturating_add(entry.size());
        entries.push((
            index,
            parts
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<String>>(),
        ));
    }
    if total > MAX_FILES {
        return Err(too_large());
    }
    let mut paths: Vec<Vec<String>> = entries.iter().map(|(_, p)| p.clone()).collect();
    strip_top(&mut paths);
    let mut read = |index: usize| -> Result<Vec<u8>, String> {
        let entry = archive.by_index(index).map_err(broken)?;
        let mut bytes = Vec::new();
        entry
            .take(MAX_FILES + 1)
            .read_to_end(&mut bytes)
            .map_err(failed)?;
        Ok(bytes)
    };
    let sums_at = paths
        .iter()
        .position(|p| p.len() == 1 && p[0] == SUMS)
        .ok_or_else(not_vise)?;
    let sums =
        parse_sums(&String::from_utf8_lossy(&read(entries[sums_at].0)?)).ok_or_else(not_vise)?;
    let mut files = Vec::new();
    for ((index, _), parts) in entries.iter().zip(&paths) {
        let relative = parts.join("/");
        if LEFT_OUT.contains(&relative.as_str())
            || parts[0].eq_ignore_ascii_case("licenses")
            || (parts.len() == 1 && parts[0].to_ascii_uppercase().starts_with("LICENSE"))
        {
            continue;
        }
        let bytes = read(*index)?;
        if !sum_matches(&sums, &relative, &bytes) {
            return Err(msg!(
                "{relative} in the VISE download does not match the bundle's SHA256SUMS.txt: nothing was installed."
            ));
        }
        files.push((relative, bytes));
    }
    for needed in [PROXY, CORE, MANIFEST] {
        if !files.iter().any(|(path, _)| path == needed) {
            return Err(not_vise());
        }
    }
    let manifest: ManifestWire = files
        .iter()
        .find(|(path, _)| path == MANIFEST)
        .and_then(|(_, bytes)| serde_json::from_slice(bytes).ok())
        .unwrap_or_default();
    if manifest.schema != "vise.bundle_manifest.v1" {
        return Err(not_vise());
    }
    let mut preserved: BTreeSet<String> = PRESERVED.iter().map(|s| s.to_string()).collect();
    preserved.extend(manifest.preserved_user_files);
    Ok(Bundle {
        files,
        bundled_plugins: manifest.bundled_plugins.into_iter().collect(),
        preserved,
    })
}

/// What happened, for the Play log.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Installed {
    pub version: String,
    pub previous: Option<String>,
    pub backed_up: bool,
    pub mnk_off: bool,
}

/// Puts a checked bundle in `dir` (install, update or put back), following VISE's rules. A first
/// install turns VISE on; an update keeps it on or off. `larp`: VISE's mouse and keyboard plugin
/// goes off at the first install.
pub(crate) fn install(
    dir: &Path,
    store: &Path,
    zip: &Path,
    version: &str,
    asset: &str,
    larp: bool,
    now: u64,
) -> Result<Installed, String> {
    let bundle = read_bundle(zip)?;
    let mut record = read_record(store).unwrap_or_default();
    let first = record.version.is_empty();
    let mut outcome = Installed {
        version: version.to_owned(),
        ..Installed::default()
    };
    if first {
        if let Some(blocker) = blocker_before_install(dir) {
            return Err(blocker_text(blocker).to_owned());
        }
        record.on = true;
        // Another tool's xinput1_4.dll is kept, as VISE's own installer keeps it.
        let proxy = dir.join(PROXY);
        if proxy.exists() {
            fs::rename(&proxy, dir.join(BACKUP)).map_err(failed)?;
            record.backup = true;
            outcome.backed_up = true;
        }
    } else {
        // An xinput1_4.dll that is not VISE's (the pad bridge, another tool's) is never replaced.
        let proxy = dir.join(PROXY);
        if proxy.exists() && !is_ours(&proxy, &record, PROXY) {
            let bundled = bundle.files.iter().find(|(p, _)| p == PROXY);
            if bundled.is_none_or(|(_, bytes)| file_sha(&proxy) != Some(sha256(bytes))) {
                return Err(msg_str!(
                    "This build's folder has an xinput1_4.dll that is not VISE's. It is left alone, so VISE cannot go in."
                )
                .to_owned());
            }
        }
        if record.version != version {
            outcome.previous = Some(record.version.clone());
        }
    }
    let old = std::mem::take(&mut record.files);
    for (relative, bytes) in &bundle.files {
        let hex = sha256(bytes);
        if bundle.preserved.contains(relative) {
            // The player's settings: written only when there are none.
            let path = under(dir, relative);
            if !path.exists() {
                write_atomic(&path, bytes)?;
                record.created.insert(relative.clone(), hex);
            }
            continue;
        }
        let target = place_of(dir, relative, &record, &bundle);
        let path = under(dir, &target);
        let players = relative.starts_with("scripts/") || relative.starts_with("mods/");
        if players && path.exists() {
            // The player's scripts and loose files: replaced only while unchanged.
            let unchanged = old
                .get(relative)
                .is_some_and(|was| file_sha(&path).as_deref() == Some(was.as_str()));
            if !unchanged {
                continue;
            }
        }
        write_atomic(&path, bytes)?;
        record.files.insert(relative.clone(), hex);
    }
    // The runtime files an older bundle had and this one does not.
    for (relative, was) in &old {
        if record.files.contains_key(relative) {
            continue;
        }
        let path = under(dir, &place_of(dir, relative, &record, &bundle));
        if file_sha(&path).as_deref() == Some(was.as_str()) {
            let _ = fs::remove_file(path);
        }
    }
    for folder in ["mods", "mods/stream"] {
        fs::create_dir_all(under(dir, folder)).map_err(failed)?;
    }
    if first && larp && record.files.contains_key(MNK) {
        let off = disabled(MNK).unwrap_or_default();
        move_file(&under(dir, MNK), &under(dir, &off))?;
        record.mnk_off = true;
        outcome.mnk_off = true;
    }
    let kept = store.join(BUNDLE);
    if zip != kept {
        fs::create_dir_all(store).map_err(failed)?;
        fs::copy(zip, &kept).map_err(failed)?;
    }
    record.sha256 = file_sha(&kept).unwrap_or_default();
    record.asset = asset.to_owned();
    if let Some(previous) = &outcome.previous {
        record.updated_from = Some(previous.clone());
        record.updated_at = now;
    }
    record.version = version.to_owned();
    write_record(store, &record)?;
    Ok(outcome)
}

/// Where a bundle file goes: off plugins stay off, and the proxy is `.off` while VISE is off.
fn place_of(dir: &Path, relative: &str, record: &Record, bundle: &Bundle) -> String {
    if relative == PROXY {
        return if record.on { PROXY } else { PROXY_OFF }.to_owned();
    }
    if bundle.bundled_plugins.contains(relative) || record.files.contains_key(relative) {
        if let Some(off) = disabled(relative) {
            if !under(dir, relative).exists() && under(dir, &off).exists() {
                return off;
            }
        }
    }
    relative.to_owned()
}

fn need_install() -> String {
    msg_str!("Install VISE first.").to_owned()
}

/// Turns VISE (and every mod it loads) on or off: `xinput1_4.dll` <-> `xinput1_4.dll.off`.
pub(crate) fn set_on(dir: &Path, store: &Path, on: bool) -> Result<(), String> {
    let mut record = read_record(store).ok_or_else(need_install)?;
    let (from, to) = if on {
        (PROXY_OFF, PROXY)
    } else {
        (PROXY, PROXY_OFF)
    };
    let (from_path, to_path) = (dir.join(from), dir.join(to));
    if is_ours(&to_path, &record, PROXY) {
        // Already so.
    } else if to_path.exists() {
        return Err(msg_str!(
            "This build's folder has an xinput1_4.dll that is not VISE's. It is left alone, so VISE cannot go in."
        )
        .to_owned());
    } else if is_ours(&from_path, &record, PROXY) {
        fs::rename(&from_path, &to_path).map_err(failed)?;
    } else {
        return Err(msg_str!(
            "VISE's files are not in this build's folder. Press Play once to put them back, or install VISE again."
        )
        .to_owned());
    }
    record.on = on;
    write_record(store, &record)
}

/// Takes out every file the launcher put there for VISE (its mods' too, see vise_mods.rs), puts
/// back an `xinput1_4.dll` that was there before, and deletes the store. The player's own
/// settings, scripts and files stay.
pub(crate) fn remove(dir: &Path, store: &Path) -> Result<(), String> {
    let Some(record) = read_record(store) else {
        return Ok(());
    };
    crate::vise_mods::remove_all(dir, store)?;
    for (relative, hex) in &record.files {
        let mut places = vec![relative.clone()];
        places.extend(disabled(relative));
        if relative == PROXY {
            places.push(PROXY_OFF.to_owned());
        }
        for place in places {
            let path = under(dir, &place);
            if file_sha(&path).as_deref() == Some(hex.as_str()) {
                fs::remove_file(&path).map_err(failed)?;
            }
        }
    }
    for (relative, hex) in &record.created {
        let path = under(dir, relative);
        if file_sha(&path).as_deref() == Some(hex.as_str()) {
            let _ = fs::remove_file(path);
        }
    }
    let _ = fs::remove_file(dir.join(LOG));
    if record.backup && !dir.join(PROXY).exists() && dir.join(BACKUP).is_file() {
        fs::rename(dir.join(BACKUP), dir.join(PROXY)).map_err(failed)?;
    }
    for folder in ["plugins", "scripts", "mods", "profiles", "tools"] {
        remove_empty(&dir.join(folder));
    }
    fs::remove_dir_all(store).map_err(failed)
}

// ------------------------------------------------------------------ downloads

/// Where downloads may come from or be sent on to: GitHub.
fn allowed(url: &str) -> bool {
    [
        "https://github.com/",
        "https://api.github.com/",
        "https://codeload.github.com/",
        "https://objects.githubusercontent.com/",
        "https://release-assets.githubusercontent.com/",
    ]
    .iter()
    .any(|host| url.starts_with(host))
}

/// Downloads `url` into `to` (at most `max` bytes), and gives its SHA-256.
pub(crate) fn fetch_to(
    url: &str,
    to: &Path,
    max: u64,
    progress: &dyn Fn(u64),
) -> Result<String, String> {
    let name = to
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let unreachable = |error: String| msg!("Could not download {name}: {error}");
    if !allowed(url) {
        return Err(unreachable("not a GitHub address".into()));
    }
    let response = crate::download::agent()
        .get(url)
        .call()
        .map_err(|e| unreachable(crate::download::request_error(e)))?;
    if !allowed(response.get_url()) {
        return Err(unreachable("sent on to another site".into()));
    }
    if response
        .header("Content-Length")
        .and_then(|length| length.parse::<u64>().ok())
        .is_some_and(|length| length > max)
    {
        return Err(too_large());
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let mut file = fs::File::create(&part).map_err(failed)?;
    let mut reader = response.into_reader().take(max + 1);
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 16];
    let mut got = 0u64;
    let result = loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => break Ok(()),
            Ok(n) => n,
            Err(e) => break Err(unreachable(e.to_string())),
        };
        got += read as u64;
        if got > max {
            break Err(too_large());
        }
        digest.update(&buffer[..read]);
        if let Err(e) = file.write_all(&buffer[..read]) {
            break Err(failed(e));
        }
        progress(got);
    };
    drop(file);
    if let Err(error) = result {
        let _ = fs::remove_file(&part);
        return Err(error);
    }
    let _ = fs::remove_file(to);
    fs::rename(&part, to).map_err(failed)?;
    Ok(hex(digest.finish().as_ref()))
}

/// The newest release, from GitHub's API (with its ETag and rate limit, github.rs).
pub(crate) fn fetch_latest() -> Result<Latest, String> {
    let bytes = crate::github::get(LATEST, MAX_ANSWER).map_err(api_error)?;
    parse_latest(&bytes).ok_or_else(|| {
        msg_str!("VISE's newest release on GitHub has no Windows bundle with a checksum list.")
            .to_owned()
    })
}

pub(crate) fn api_error(error: crate::github::Error) -> String {
    match error {
        crate::github::Error::Limited(_) => {
            msg_str!("GitHub is limiting requests from this network for now. Try again in a while.")
                .to_owned()
        }
        crate::github::Error::Status(404) => {
            msg_str!("GitHub has no such repository, or it is private.").to_owned()
        }
        crate::github::Error::Status(code) => msg!("GitHub answered {code}."),
        crate::github::Error::TooLarge => too_large(),
        crate::github::Error::Other(error) => msg!("Could not reach GitHub: {error}"),
    }
}

/// Downloads the newest bundle into `folder` and checks it against the release's
/// `SHA256SUMS.txt` and the asset's digest. Gives the zip's path.
pub(crate) fn download(
    latest: &Latest,
    folder: &Path,
    progress: &dyn Fn(u64),
) -> Result<PathBuf, String> {
    let sums_path = folder.join(SUMS);
    fetch_to(
        &latest.sums.browser_download_url,
        &sums_path,
        MAX_SUMS,
        &|_| {},
    )?;
    let sums = fs::read_to_string(&sums_path)
        .ok()
        .and_then(|text| parse_sums(&text));
    let _ = fs::remove_file(&sums_path);
    let expected = sums
        .and_then(|sums| sums.get(&latest.bundle.name).cloned())
        .ok_or_else(not_vise)?;
    let zip = folder.join(&latest.bundle.name);
    let got = fetch_to(
        &latest.bundle.browser_download_url,
        &zip,
        MAX_BUNDLE,
        progress,
    )?;
    if got != expected || latest.bundle.sha256().is_some_and(|digest| digest != got) {
        let _ = fs::remove_file(&zip);
        return Err(msg_str!(
            "The VISE download does not match the SHA-256 its release publishes, so nothing was installed."
        )
        .to_owned());
    }
    Ok(zip)
}

// ------------------------------------------------------------------ the newest release, kept

/// The newest release, asked for at most every [`CHECK_EVERY`] seconds.
#[derive(Default)]
struct Known {
    latest: Option<Latest>,
    checked: u64,
}

fn known() -> &'static Mutex<Known> {
    static KNOWN: OnceLock<Mutex<Known>> = OnceLock::new();
    KNOWN.get_or_init(Default::default)
}

/// The newest release known, without asking.
pub(crate) fn latest_known() -> Option<Latest> {
    known().lock().unwrap().latest.clone()
}

/// Whether the newest release should be asked for again.
pub(crate) fn latest_stale(now: u64) -> bool {
    now.saturating_sub(known().lock().unwrap().checked) >= CHECK_EVERY
}

/// Asks GitHub for the newest release now, and keeps it.
pub(crate) fn check_latest(now: u64) -> Result<Latest, String> {
    let result = fetch_latest();
    let mut known = known().lock().unwrap();
    known.checked = now;
    if let Ok(latest) = &result {
        known.latest = Some(latest.clone());
    }
    result
}

// ------------------------------------------------------------------ before Play

/// Before Play: puts VISE (and its mods) back when an update replaced the program folder, and
/// updates VISE when a newer release is out (asked for at most hourly). Lines for the Play log;
/// nothing here stops the game from starting.
pub(crate) fn before_play(dir: &Path, store: &Path, larp: bool, now: u64) -> Vec<String> {
    let Some(record) = read_record(store) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    if !dir.join(CORE).is_file() {
        let kept = store.join(BUNDLE);
        let line = if file_sha(&kept).as_deref() == Some(record.sha256.as_str()) {
            match install(dir, store, &kept, &record.version, &record.asset, larp, now) {
                Ok(_) => format!(
                    "VISE: put VISE {} back beside the program from the launcher's copy (the build's folder was replaced).",
                    record.version
                ),
                Err(error) => format!("VISE: could not put VISE back: {error}"),
            }
        } else {
            "VISE: its files are gone from the build's folder and the launcher's copy is missing: install it again on the Mods page.".into()
        };
        lines.push(line);
        lines.extend(crate::vise_mods::put_back(dir, store));
    }
    if latest_stale(now) {
        if let Err(error) = check_latest(now) {
            lines.push(format!(
                "VISE: could not check for a newer VISE ({error}); playing with {}.",
                record.version
            ));
        }
    }
    if let Some(latest) = latest_known().filter(|l| is_newer(&l.version, &record.version)) {
        let folder = store.join("download");
        let result = download(&latest, &folder, &|_| {}).and_then(|zip| {
            let done = install(
                dir,
                store,
                &zip,
                &latest.version,
                &latest.bundle.name,
                larp,
                now,
            );
            let _ = fs::remove_dir_all(&folder);
            done
        });
        lines.push(match result {
            Ok(_) => format!(
                "VISE: downloaded {} from github.com/{REPO} (SHA-256 checked against the release's and the bundle's SHA256SUMS.txt) and updated VISE {} to {}.",
                latest.bundle.name, record.version, latest.version
            ),
            Err(error) => format!(
                "VISE: could not update to {} ({error}); playing with {}.",
                latest.version, record.version
            ),
        });
    }
    let record = read_record(store).unwrap_or(record);
    let mods = crate::vise_mods::read(store);
    let on = mods.iter().filter(|m| m.on).count();
    if record.mnk_off {
        lines.push("VISE: its mouse and keyboard plugin (vise-mnk.asi) is off for this larp build, as larp reads mouse and keyboard itself; it is in plugins/.disabled/.".into());
    }
    lines.push(if record.on {
        format!(
            "VISE {} is on for this build, with {on} of {} mods on.",
            record.version,
            mods.len()
        )
    } else {
        format!(
            "VISE {} is off for this build: the game starts without it and its mods.",
            record.version
        )
    });
    lines
}

/// The line for the Play log when VISE's mouse and keyboard plugin went off at install.
pub(crate) const MNK_OFF_LINE: &str = "VISE: turned VISE's mouse and keyboard plugin (vise-mnk.asi) off, as larp reads mouse and keyboard itself (with both, the camera jitters). It is in plugins/.disabled/.";

// ------------------------------------------------------------------ the window

/// What runs in the background for the Mods page: one change at a time.
#[derive(Clone, Debug, Default)]
pub(crate) struct Work {
    /// The build a change runs for, and what it says.
    pub busy: Option<(String, String)>,
    /// What the last change said, for which build, and whether it failed.
    pub said: Option<(String, String, bool)>,
    /// Several files fit a mod being added: the player picks one.
    pub choose: Option<Choice>,
    /// The newest VISE release is being asked for.
    pub checking_latest: bool,
    /// The mods' update check runs for these builds.
    pub checking: BTreeSet<String>,
    /// When each build's mods were last checked (Unix seconds).
    pub checked: BTreeMap<String, u64>,
}

/// A mod being added, with several files that fit.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Choice {
    pub build: String,
    /// `owner/repo`.
    pub source: String,
    pub version: String,
    pub names: Vec<String>,
}

pub(crate) fn work() -> std::sync::MutexGuard<'static, Work> {
    static WORK: OnceLock<Mutex<Work>> = OnceLock::new();
    WORK.get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A build VISE can go beside, for the section's picker.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct BuildChoice {
    pub repo: String,
    pub name: String,
}

/// A mod in the section.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct ModView {
    pub id: String,
    pub name: String,
    /// `owner/repo`, and its page.
    pub source: String,
    pub page: String,
    pub version: String,
    pub on: bool,
    /// A newer version, when the last check found one.
    pub update: Option<String>,
}

/// The Mods page's VISE section for one build.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct View {
    /// VISE is offered on this system (Windows).
    pub available: bool,
    pub builds: Vec<BuildChoice>,
    /// The build shown.
    pub build: Option<String>,
    #[serde(flatten)]
    pub state: State,
    /// Why VISE is not offered for this build, in words.
    pub blocked: Option<String>,
    /// Vice Mods VI manages this build's script mods (it is set up there, or vm6's VISE Menu
    /// package is in its folders): the section shows one line instead of VISE.
    pub managed: bool,
    /// The newest release, when it is newer than the installed one (or to install).
    pub latest: Option<String>,
    pub busy: Option<String>,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub choose: Option<Choice>,
    pub checking: bool,
    pub mods: Vec<ModView>,
}

pub(crate) fn mod_views(store: &Path) -> Vec<ModView> {
    crate::vise_mods::read(store)
        .into_iter()
        .map(|m| ModView {
            source: m.source.label().to_owned(),
            page: m.source.page(),
            id: m.id,
            name: m.name,
            version: m.version,
            on: m.on,
            update: m.latest,
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vl-vise-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub(crate) fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut out);
            let options = zip::write::SimpleFileOptions::default();
            for (name, bytes) in files {
                writer.start_file(*name, options).unwrap();
                writer.write_all(bytes).unwrap();
            }
            writer.finish().unwrap();
        }
        out.into_inner()
    }

    const MANIFEST_JSON: &str = r#"{"schema":"vise.bundle_manifest.v1","version":"VERSION","abi":"1.1","entry_proxy":"xinput1_4.dll","core_library":"vise_core.dll","bundled_plugins":["plugins/vise-menu.asi","plugins/vise-mnk.asi"],"preserved_user_files":["vise.ini","plugins/vise-menu-settings.json","plugins/vise-mnk.ini"]}"#;

    /// A bundle as VISE's packaging makes it: one top folder, and its own SHA256SUMS.txt.
    fn bundle(version: &str, core: &[u8]) -> Vec<u8> {
        let manifest = MANIFEST_JSON.replace("VERSION", version);
        let files: Vec<(&str, &[u8])> = vec![
            ("xinput1_4.dll", b"vise proxy"),
            ("vise_core.dll", core),
            ("vise-bundle.json", manifest.as_bytes()),
            ("vise.ini", b"[vise]\nenable_overlay = true\n"),
            ("profiles/1.0.2.1.json", b"{}"),
            ("plugins/vise-menu.asi", b"menu"),
            ("plugins/vise-mnk.asi", b"mnk"),
            ("scripts/reminder.luau", b"print('hi')"),
            ("mods/README.txt", b"loose files"),
            ("Install-VISE.cmd", b"@echo off"),
            ("README.md", b"# VISE"),
        ];
        let sums: String = files
            .iter()
            .map(|(path, bytes)| format!("{}  {path}\n", sha256(bytes)))
            .collect();
        let top = format!("VISE-Runner-Bundle-{version}-windows-x64");
        let mut named: Vec<(String, Vec<u8>)> = files
            .iter()
            .map(|(path, bytes)| (format!("{top}/{path}"), bytes.to_vec()))
            .collect();
        named.push((format!("{top}/SHA256SUMS.txt"), sums.into_bytes()));
        let refs: Vec<(&str, &[u8])> = named
            .iter()
            .map(|(p, b)| (p.as_str(), b.as_slice()))
            .collect();
        zip_of(&refs)
    }

    fn write_zip(root: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let path = root.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    /// Every file under `dir`, relative, `/` between parts.
    pub(crate) fn listing(dir: &Path) -> Vec<String> {
        fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
            for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(root, &path, out);
                } else {
                    let rel = path.strip_prefix(root).unwrap();
                    out.push(
                        rel.components()
                            .map(|c| c.as_os_str().to_string_lossy().into_owned())
                            .collect::<Vec<_>>()
                            .join("/"),
                    );
                }
            }
        }
        let mut out = Vec::new();
        walk(dir, dir, &mut out);
        out.sort();
        out
    }

    #[test]
    fn sha256sums_are_read_in_gnu_form_and_checked() {
        let a = sha256(b"a");
        let text = format!("{a}  plugins/vise-menu.asi\r\n\n{a} *vise_core.dll\n# note\n");
        let sums = parse_sums(&text).unwrap();
        assert_eq!(sums.len(), 2);
        assert!(sum_matches(&sums, "plugins/vise-menu.asi", b"a"));
        assert!(sum_matches(&sums, "vise_core.dll", b"a"));
        assert!(!sum_matches(&sums, "vise_core.dll", b"b"));
        assert!(!sum_matches(&sums, "missing.dll", b"a"));
        // A short hash, a path out of the folder or from the root: not a list to trust.
        assert!(parse_sums("abc  file\n").is_none());
        assert!(parse_sums(&format!("{a}  ../evil.dll\n")).is_none());
        assert!(parse_sums(&format!("{a}  /etc/passwd\n")).is_none());
        assert!(parse_sums(&format!("{a}  C:/x.dll\n")).is_none());
        assert!(parse_sums(&format!("{a} nospace\n")).is_none());
    }

    #[test]
    fn the_latest_release_names_the_windows_bundle_and_its_sums() {
        let json = br#"{"tag_name":"v0.3.1","draft":false,"prerelease":false,"assets":[
            {"name":"VISE-Linux-Runner-Bundle-0.3.1-linux-x64.tar.gz","browser_download_url":"https://github.com/letilav0/VISE/releases/download/v0.3.1/l.tar.gz","size":10},
            {"name":"VISE-Runner-Bundle-0.3.1-windows-x64.zip","browser_download_url":"https://github.com/letilav0/VISE/releases/download/v0.3.1/w.zip","size":20,"digest":"sha256:ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789"},
            {"name":"SHA256SUMS.txt","browser_download_url":"https://github.com/letilav0/VISE/releases/download/v0.3.1/SHA256SUMS.txt","size":5}]}"#;
        let latest = parse_latest(json).unwrap();
        assert_eq!(latest.version, "0.3.1");
        assert_eq!(
            latest.bundle.name,
            "VISE-Runner-Bundle-0.3.1-windows-x64.zip"
        );
        assert_eq!(latest.sums.name, "SHA256SUMS.txt");
        assert_eq!(
            latest.bundle.sha256().as_deref(),
            Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789")
        );
        // Without a checksum list, or as a pre-release: not offered.
        let no_sums = br#"{"tag_name":"v0.3.1","assets":[{"name":"VISE-Runner-Bundle-0.3.1-windows-x64.zip","browser_download_url":"https://github.com/x","size":1}]}"#;
        assert!(parse_latest(no_sums).is_none());
        let pre = br#"{"tag_name":"v0.4.0","prerelease":true,"assets":[]}"#;
        assert!(parse_latest(pre).is_none());
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(is_newer("0.3.10", "0.3.9"));
        assert!(is_newer("v1.0", "0.9.9"));
        assert!(!is_newer("0.3.1", "v0.3.1"));
        assert!(!is_newer("0.3.0", "0.3.1"));
        assert!(!is_newer("1.0.0", "1.0"));
        assert!(!is_newer("1.0.0-beta", "1.0.0"));
        // Tags that are not versions: a different one is newer.
        assert!(is_newer("nightly-2", "nightly-1"));
        assert!(!is_newer("nightly-1", "nightly-1"));
    }

    #[test]
    fn install_and_remove_leave_only_the_program_and_put_a_foreign_dll_back() {
        let root = temp("install-remove");
        let (dir, store) = (root.join("bin"), root.join("store"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("larp.exe"), b"program").unwrap();
        fs::write(dir.join(PROXY), b"someone else's xinput").unwrap();
        let zip = write_zip(&root, "b.zip", &bundle("0.3.1", b"core 1"));
        let done = install(&dir, &store, &zip, "0.3.1", "b.zip", true, 100).unwrap();
        assert!(done.backed_up && done.mnk_off);
        assert_eq!(fs::read(dir.join(PROXY)).unwrap(), b"vise proxy");
        assert_eq!(
            fs::read(dir.join(BACKUP)).unwrap(),
            b"someone else's xinput"
        );
        assert!(dir.join(CORE).is_file());
        assert!(!dir.join("Install-VISE.cmd").exists() && !dir.join("README.md").exists());
        assert!(dir.join("plugins/.disabled/vise-mnk.asi").is_file());
        assert!(!dir.join(MNK).exists());
        assert!(dir.join("mods/stream").is_dir());
        let s = state(&dir, &store, &[], 100);
        assert!(s.installed && s.on && !s.missing && s.mnk_off);
        // VISE's log, written by it while the game ran, goes too.
        fs::write(dir.join(LOG), b"log").unwrap();
        remove(&dir, &store).unwrap();
        assert_eq!(listing(&dir), vec!["larp.exe", "xinput1_4.dll"]);
        assert_eq!(fs::read(dir.join(PROXY)).unwrap(), b"someone else's xinput");
        assert!(!store.exists());
    }

    #[test]
    fn an_update_keeps_the_players_files_and_off_stays_off() {
        let root = temp("update");
        let (dir, store) = (root.join("bin"), root.join("store"));
        fs::create_dir_all(&dir).unwrap();
        let zip = write_zip(&root, "a.zip", &bundle("0.3.1", b"core 1"));
        install(&dir, &store, &zip, "0.3.1", "a.zip", false, 100).unwrap();
        // The player's settings and changes, and their own plugin and loose file.
        fs::write(dir.join("vise.ini"), b"[vise]\nenable_overlay = false\n").unwrap();
        fs::write(dir.join("plugins/vise-menu-settings.json"), b"{\"mine\":1}").unwrap();
        fs::write(dir.join("scripts/reminder.luau"), b"print('changed')").unwrap();
        fs::write(dir.join("plugins/other.asi"), b"third party").unwrap();
        fs::write(dir.join("mods/stream/car.zdr"), b"asset").unwrap();
        // VISE off, and its menu plugin off.
        set_on(&dir, &store, false).unwrap();
        fs::create_dir_all(dir.join("plugins/.disabled")).unwrap();
        fs::rename(
            dir.join("plugins/vise-menu.asi"),
            dir.join("plugins/.disabled/vise-menu.asi"),
        )
        .unwrap();
        let zip = write_zip(&root, "b.zip", &bundle("0.3.2", b"core 2"));
        let done = install(&dir, &store, &zip, "0.3.2", "b.zip", false, 200).unwrap();
        assert_eq!(done.previous.as_deref(), Some("0.3.1"));
        assert_eq!(fs::read(dir.join(CORE)).unwrap(), b"core 2");
        assert!(!dir.join(PROXY).exists());
        assert_eq!(fs::read(dir.join(PROXY_OFF)).unwrap(), b"vise proxy");
        assert!(!dir.join("plugins/vise-menu.asi").exists());
        assert!(dir.join("plugins/.disabled/vise-menu.asi").is_file());
        assert_eq!(
            fs::read(dir.join("vise.ini")).unwrap(),
            b"[vise]\nenable_overlay = false\n"
        );
        assert_eq!(
            fs::read(dir.join("plugins/vise-menu-settings.json")).unwrap(),
            b"{\"mine\":1}"
        );
        assert_eq!(
            fs::read(dir.join("scripts/reminder.luau")).unwrap(),
            b"print('changed')"
        );
        assert_eq!(
            fs::read(dir.join("plugins/other.asi")).unwrap(),
            b"third party"
        );
        assert_eq!(fs::read(dir.join("mods/stream/car.zdr")).unwrap(), b"asset");
        let s = state(&dir, &store, &[], 200);
        assert!(s.installed && !s.on);
        assert_eq!(s.version.as_deref(), Some("0.3.2"));
        assert_eq!(s.updated_from.as_deref(), Some("0.3.1"));
        // Remove keeps what the player changed or added.
        remove(&dir, &store).unwrap();
        let left = listing(&dir);
        assert_eq!(
            left,
            vec![
                "mods/stream/car.zdr",
                "plugins/other.asi",
                "plugins/vise-menu-settings.json",
                "scripts/reminder.luau",
                "vise.ini",
            ]
        );
    }

    #[test]
    fn a_bundle_that_does_not_match_its_sums_is_refused() {
        let root = temp("bad-sums");
        let (dir, store) = (root.join("bin"), root.join("store"));
        fs::create_dir_all(&dir).unwrap();
        let mut files = vec![("t/xinput1_4.dll", b"proxy".as_slice())];
        let wrong = format!("{}  xinput1_4.dll\n", sha256(b"other"));
        files.push(("t/SHA256SUMS.txt", wrong.as_bytes()));
        let zip = write_zip(&root, "x.zip", &zip_of(&files));
        assert!(install(&dir, &store, &zip, "1", "x.zip", false, 0).is_err());
        assert!(listing(&dir).is_empty());
        let evil = zip_of(&[("../evil.dll", b"x")]);
        let zip = write_zip(&root, "y.zip", &evil);
        assert!(install(&dir, &store, &zip, "1", "y.zip", false, 0).is_err());
    }

    #[test]
    fn vice_mods_package_and_the_pad_bridge_are_seen() {
        let root = temp("blockers");
        let (dir, game, store) = (root.join("bin"), root.join("game"), root.join("store"));
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(game.join(VICE_MODS_VISE)).unwrap();
        assert_eq!(
            state(&dir, &store, &[&game], 0).blocker,
            Some(Blocker::ViceMods)
        );
        assert_eq!(state(&dir, &store, &[], 0).blocker, None);
        fs::write(dir.join(PROXY), b"MZ..VILAUNCHER-PAD-BRIDGE/1..").unwrap();
        assert_eq!(state(&dir, &store, &[], 0).blocker, Some(Blocker::Pads));
        let zip = write_zip(&root, "b.zip", &bundle("0.3.1", b"core"));
        assert!(install(&dir, &store, &zip, "0.3.1", "b.zip", false, 0).is_err());
        // The pad bridge's file is never touched.
        assert_eq!(
            fs::read(dir.join(PROXY)).unwrap(),
            b"MZ..VILAUNCHER-PAD-BRIDGE/1.."
        );
        fs::remove_file(dir.join(PROXY)).unwrap();
        fs::write(dir.join(CORE), b"another tool's").unwrap();
        assert_eq!(
            state(&dir, &store, &[], 0).blocker,
            Some(Blocker::OtherVise)
        );
    }

    #[test]
    fn a_replaced_folder_gets_vise_back_before_play() {
        let root = temp("follow");
        let (dir, store) = (root.join("bin"), root.join("store"));
        fs::create_dir_all(&dir).unwrap();
        let zip = write_zip(&root, "b.zip", &bundle("0.3.1", b"core"));
        install(&dir, &store, &zip, "0.3.1", "b.zip", false, 0).unwrap();
        // Known to be current: no network here.
        {
            let mut k = known().lock().unwrap();
            k.checked = u64::MAX / 2;
        }
        fs::remove_dir_all(&dir).unwrap();
        fs::create_dir_all(&dir).unwrap();
        let lines = before_play(&dir, &store, false, 10);
        assert!(lines[0].contains("put VISE 0.3.1 back"), "{lines:?}");
        assert!(dir.join(CORE).is_file() && dir.join(PROXY).is_file());
    }
}
