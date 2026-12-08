//! Mods for VISE (vise.rs), per build, from any GitHub repository the player adds.
//!
//! - The source: a GitHub repository (`owner/repo` or its page's address). It is a small enum,
//!   so a mod catalog site can be another source later.
//! - What is taken: the newest release's asset that fits a VISE mod (a `.zip` with `plugins/`,
//!   `scripts/` or `mods/` in it, a bare `.asi` or a `.luau`); with several, the player picks one
//!   once and its name, with the version left open, is kept as a pattern for updates. Without a
//!   fitting release: the newest pre-release, then the default branch's archive, pinned by its
//!   commit. The tag is the version; an archive is compared by its commit.
//! - What goes in: only `plugins/`, `scripts/` and `mods/` (VISE's loose files), or a bare
//!   `.asi` into `plugins/` and a `.luau` into `scripts/`. Everything else in the download is left
//!   out and named to the player, as is a file that is already there and not this mod's. A path
//!   that would leave the folder refuses the whole download.
//! - Every file written is in the build's record (`mods.json` in the store, beside VISE's), with
//!   the download kept for putting the mod back after an update replaced the program folder.
//! - Off moves a plugin or script into `plugins/.disabled/` or `scripts/.disabled/` (VISE's
//!   loaders don't look in subfolders), and loose files out of `mods/` into the store. An update
//!   keeps a mod that is off, off.
//! - `mods.json` (VISE's `vise.mod_package.v1`) gives the name, and its `vise_abi` must have the
//!   installed VISE's major ABI version.
//!
//! Adapted from Ignition (zro-zro-zro-zro/Ignition, MIT), `Mods.cs` and `MODS.md`: a mod's
//! `github` repository and `asset` pattern, its newest release's tag as the version, pre-releases
//! only when there is nothing else, `.luau` into `scripts` and the rest into `plugins`, a record
//! of every file written, an update that keeps a mod that is off, off.

use crate::vise::{self, GhAsset, GhRelease};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const RECORD: &str = "mods.json";
/// In the store: each mod's download, and the loose files of a mod that is off.
const DOWNLOADS: &str = "mods";
const OFF: &str = "off";

const MAX_ANSWER: u64 = 4 << 20;
const MAX_DOWNLOAD: u64 = 1 << 30;
const MAX_FILES: u64 = 2 << 30;
const MAX_ENTRIES: usize = 20_000;
/// The left-out files named to the player, at most.
const NAMED: usize = 6;

/// Where a mod comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Source {
    Github { repo: String },
}

impl Source {
    /// `owner/repo`.
    pub(crate) fn label(&self) -> &str {
        match self {
            Source::Github { repo } => repo,
        }
    }

    pub(crate) fn page(&self) -> String {
        match self {
            Source::Github { repo } => format!("https://github.com/{repo}"),
        }
    }
}

/// What a mod's files were taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Origin {
    Release,
    Prerelease,
    Archive,
}

/// An installed mod, in the build's record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ModRecord {
    pub id: String,
    pub name: String,
    pub source: Source,
    pub origin: Origin,
    /// The release's tag (without `v`), or the archive's short commit.
    pub version: String,
    #[serde(default)]
    pub commit: Option<String>,
    /// The asset's name with its version left open, when the player chose among several.
    #[serde(default)]
    pub pattern: Option<String>,
    /// The download's name, kept in the store.
    pub file: String,
    /// The files written, by their place when on, `/` between parts.
    pub files: Vec<String>,
    pub on: bool,
    /// A newer version found by the last check.
    #[serde(default)]
    pub latest: Option<String>,
}

pub(crate) fn read(store: &Path) -> Vec<ModRecord> {
    fs::read(store.join(RECORD))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write(store: &Path, mods: &[ModRecord]) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(mods).map_err(|error| error.to_string())?;
    vise::write_atomic(&store.join(RECORD), &bytes)
}

// ------------------------------------------------------------------ the repository

fn is_owner(s: &str) -> bool {
    (1..=39).contains(&s.len())
        && !s.starts_with('-')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn is_repo_name(s: &str) -> bool {
    (1..=100).contains(&s.len())
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// `owner/repo` from what the player typed: `owner/repo`, or a github.com address (with or
/// without `https://`, `.git` or a page inside the repository).
pub(crate) fn parse_repo(input: &str) -> Option<String> {
    let text = input.trim();
    let site = |path: &'_ str| -> Option<String> {
        path.strip_prefix("www.github.com/")
            .or_else(|| path.strip_prefix("github.com/"))
            .map(str::to_owned)
    };
    let path = match text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
    {
        Some(rest) => site(rest)?,
        None => site(text).unwrap_or_else(|| text.to_owned()),
    };
    let path = path.split(['?', '#']).next()?;
    let mut parts = path.split('/').filter(|p| !p.is_empty());
    let owner = parts.next()?;
    let repo = parts.next()?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    (is_owner(owner) && is_repo_name(repo)).then(|| format!("{owner}/{repo}"))
}

/// A mod's id in the build's record: its repository, `owner-repo` in lowercase.
pub(crate) fn id_of(repo: &str) -> String {
    repo.to_ascii_lowercase().replace('/', "-")
}

// ------------------------------------------------------------------ choosing what to take

/// A release asset that can be a VISE mod.
fn fits(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [".zip", ".asi", ".luau"].iter().any(|e| name.ends_with(e))
}

/// An asset's name with its version left open: `Mod-1.2.0-larp.zip` matches `Mod-1.3-larp.zip`.
pub(crate) fn pattern_for(name: &str) -> String {
    let mut pattern = String::from("^");
    let chars: Vec<char> = name.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || (chars[i] == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)))
            {
                i += 1;
            }
            pattern.push_str(r"\d+(?:\.\d+)*");
        } else {
            pattern.push_str(&regex::escape(&chars[i].to_string()));
            i += 1;
        }
    }
    pattern.push('$');
    pattern
}

/// What a repository's releases offer.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Pick {
    Asset {
        origin: Origin,
        tag: String,
        asset: GhAsset,
        sums: Option<GhAsset>,
    },
    /// Several assets fit: the player picks one.
    Choose {
        origin: Origin,
        tag: String,
        names: Vec<String>,
    },
    /// No release has one: the default branch's archive.
    Archive,
}

/// The newest release's fitting asset (matching `pattern`, or named `chosen`), then the newest
/// pre-release's, then the archive. GitHub lists releases newest first.
pub(crate) fn pick(releases: &[GhRelease], pattern: Option<&str>, chosen: Option<&str>) -> Pick {
    let pattern = pattern.and_then(|p| regex::Regex::new(p).ok());
    for origin in [Origin::Release, Origin::Prerelease] {
        let Some(release) = releases
            .iter()
            .find(|r| !r.draft && r.prerelease == (origin == Origin::Prerelease))
        else {
            continue;
        };
        let fitting: Vec<&GhAsset> = release
            .assets
            .iter()
            .filter(|a| fits(&a.name))
            .filter(|a| pattern.as_ref().is_none_or(|p| p.is_match(&a.name)))
            .filter(|a| chosen.is_none_or(|c| a.name == c))
            .collect();
        let tag = vise::bare(&release.tag_name).to_owned();
        match fitting.as_slice() {
            [] => continue,
            [one] => {
                let sums = release
                    .assets
                    .iter()
                    .find(|a| {
                        let n = a.name.to_ascii_lowercase();
                        n == "sha256sums.txt" || n == "sha256sums"
                    })
                    .cloned();
                return Pick::Asset {
                    origin,
                    tag,
                    asset: (*one).clone(),
                    sums,
                };
            }
            many => {
                return Pick::Choose {
                    origin,
                    tag,
                    names: many.iter().map(|a| a.name.clone()).collect(),
                }
            }
        }
    }
    Pick::Archive
}

#[derive(Deserialize)]
struct RepoWire {
    default_branch: String,
}

#[derive(Deserialize)]
struct BranchWire {
    commit: CommitWire,
}

#[derive(Deserialize)]
struct CommitWire {
    sha: String,
}

pub(crate) fn parse_default_branch(bytes: &[u8]) -> Option<String> {
    let repo: RepoWire = serde_json::from_slice(bytes).ok()?;
    crate::build_zip::valid_component(&repo.default_branch).then_some(repo.default_branch)
}

pub(crate) fn parse_branch_commit(bytes: &[u8]) -> Option<String> {
    let branch: BranchWire = serde_json::from_slice(bytes).ok()?;
    let sha = branch.commit.sha.to_ascii_lowercase();
    (sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit())).then_some(sha)
}

fn short(commit: &str) -> String {
    commit.chars().take(7).collect()
}

/// What to install for a repository now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Found {
    File {
        origin: Origin,
        version: String,
        asset: GhAsset,
        sums: Option<GhAsset>,
    },
    Choose {
        version: String,
        names: Vec<String>,
    },
    Archive {
        commit: String,
    },
}

impl Found {
    fn label(&self) -> String {
        match self {
            Found::File { version, .. } | Found::Choose { version, .. } => version.clone(),
            Found::Archive { commit } => short(commit),
        }
    }
}

/// The version a check found, when it is newer than the installed one. An archive is compared
/// by its commit; a release that came after an archive install is an update.
pub(crate) fn update_of(installed: &ModRecord, found: &Found) -> Option<String> {
    match (installed.origin, found) {
        (Origin::Archive, Found::Archive { commit }) => {
            (installed.commit.as_deref() != Some(commit.as_str())).then(|| short(commit))
        }
        (_, Found::Archive { .. }) => None,
        (Origin::Archive, Found::File { version, .. }) => Some(version.clone()),
        (_, Found::File { version, .. }) => {
            vise::is_newer(version, &installed.version).then(|| version.clone())
        }
        (_, Found::Choose { .. }) => None,
    }
}

fn api(path: &str) -> Result<Vec<u8>, String> {
    crate::github::get(&format!("https://api.github.com/repos/{path}"), MAX_ANSWER)
        .map_err(vise::api_error)
}

/// Asks GitHub what to install for `repo` (see [`pick`]).
pub(crate) fn find(
    repo: &str,
    pattern: Option<&str>,
    chosen: Option<&str>,
) -> Result<Found, String> {
    let bytes = api(&format!("{repo}/releases?per_page=30"))?;
    let releases: Vec<GhRelease> = serde_json::from_slice(&bytes)
        .map_err(|_| msg_str!("GitHub's answer could not be read.").to_owned())?;
    Ok(match pick(&releases, pattern, chosen) {
        Pick::Asset {
            origin,
            tag,
            asset,
            sums,
        } => Found::File {
            origin,
            version: tag,
            asset,
            sums,
        },
        Pick::Choose { tag, names, .. } => Found::Choose {
            version: tag,
            names,
        },
        Pick::Archive => {
            let branch = parse_default_branch(&api(repo)?)
                .ok_or_else(|| msg_str!("GitHub's answer could not be read.").to_owned())?;
            let commit = parse_branch_commit(&api(&format!("{repo}/branches/{branch}"))?)
                .ok_or_else(|| msg_str!("GitHub's answer could not be read.").to_owned())?;
            Found::Archive { commit }
        }
    })
}

// ------------------------------------------------------------------ what goes where

/// Where a file of a download goes in the program folder, or none when it is left out.
pub(crate) fn place(parts: &[String]) -> Option<String> {
    let first = parts.first()?.to_ascii_lowercase();
    let relative = if matches!(first.as_str(), "plugins" | "scripts" | "mods") {
        let rest = &parts[1..];
        if rest.is_empty() || rest[0].eq_ignore_ascii_case(".disabled") {
            return None;
        }
        format!("{first}/{}", rest.join("/"))
    } else if parts.len() == 1 {
        let name = &parts[0];
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".asi") {
            format!("plugins/{name}")
        } else if lower.ends_with(".luau") {
            format!("scripts/{name}")
        } else {
            return None;
        }
    } else {
        return None;
    };
    // VISE's own settings are the player's: never a mod's.
    let lower = relative.to_ascii_lowercase();
    (!["plugins/vise-menu-settings.json", "plugins/vise-mnk.ini"].contains(&lower.as_str()))
        .then_some(relative)
}

/// The paths of a ZIP's files without the one folder they all sit in, unless that folder is
/// one of VISE's.
fn strip_top(paths: &mut [Vec<String>]) {
    let top = paths
        .first()
        .and_then(|p| p.first())
        .map(|t| t.to_ascii_lowercase());
    if !top.is_some_and(|t| matches!(t.as_str(), "plugins" | "scripts" | "mods")) {
        vise::strip_top(paths);
    }
}

/// A download's files: where each goes (none: left out), and its bytes when read.
pub(crate) struct Planned {
    pub files: Vec<(String, Vec<u8>)>,
    pub left_out: Vec<String>,
    pub manifest: Option<Manifest>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct Manifest {
    pub name: String,
    pub vise_abi: String,
}

fn unsafe_download() -> String {
    msg_str!("The download has a file whose path leaves its folder: nothing was installed.")
        .to_owned()
}

fn too_large() -> String {
    msg_str!("The download is larger than it should be: nothing was kept.").to_owned()
}

/// Reads a download: a ZIP's files sorted into VISE's folders, or a bare `.asi` or `.luau`.
pub(crate) fn plan(download: &Path) -> Result<Planned, String> {
    let name = download
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !name.to_ascii_lowercase().ends_with(".zip") {
        let bytes = fs::read(download).map_err(vise::failed)?;
        return Ok(match place(std::slice::from_ref(&name)) {
            Some(relative) => Planned {
                files: vec![(relative, bytes)],
                left_out: Vec::new(),
                manifest: None,
            },
            None => Planned {
                files: Vec::new(),
                left_out: vec![name],
                manifest: None,
            },
        });
    }
    let broken = |error: zip::result::ZipError| {
        msg!("{name} could not be read: {error}. Nothing was installed.")
    };
    let mut archive =
        zip::ZipArchive::new(fs::File::open(download).map_err(vise::failed)?).map_err(broken)?;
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
            return Err(unsafe_download());
        }
        let raw = entry.name().map_err(broken)?.into_owned();
        let parts = crate::build_zip::entry_parts(&raw).ok_or_else(unsafe_download)?;
        if parts.is_empty() {
            continue;
        }
        total = total.saturating_add(entry.size());
        entries.push((
            index,
            parts.into_iter().map(str::to_owned).collect::<Vec<_>>(),
        ));
    }
    if total > MAX_FILES {
        return Err(too_large());
    }
    let mut paths: Vec<Vec<String>> = entries.iter().map(|(_, p)| p.clone()).collect();
    strip_top(&mut paths);
    let mut planned = Planned {
        files: Vec::new(),
        left_out: Vec::new(),
        manifest: None,
    };
    let mut taken = 0u64;
    for ((index, _), parts) in entries.iter().zip(&paths) {
        let is_manifest = parts.len() == 1 && parts[0].eq_ignore_ascii_case("mods.json");
        let to = place(parts);
        if to.is_none() && !is_manifest {
            planned.left_out.push(parts.join("/"));
            continue;
        }
        let entry = archive.by_index(*index).map_err(broken)?;
        let mut bytes = Vec::new();
        entry
            .take(MAX_FILES + 1 - taken)
            .read_to_end(&mut bytes)
            .map_err(vise::failed)?;
        taken += bytes.len() as u64;
        if taken > MAX_FILES {
            return Err(too_large());
        }
        match to {
            Some(relative) => planned.files.push((relative, bytes)),
            None => planned.manifest = serde_json::from_slice(&bytes).ok(),
        }
    }
    Ok(planned)
}

/// The place a mod's file is in while it is off.
fn off_place(dir: &Path, store: &Path, id: &str, relative: &str) -> PathBuf {
    match vise::disabled(relative) {
        Some(off) => vise::under(dir, &off),
        None => vise::under(&store.join(OFF).join(id), relative),
    }
}

/// The major part of an ABI version (`1.1` gives `1`).
fn abi_major(abi: &str) -> Option<&str> {
    abi.trim().split('.').next().filter(|m| !m.is_empty())
}

/// The installed VISE's ABI (its `vise-bundle.json`).
fn installed_abi(dir: &Path) -> Option<String> {
    let bytes = fs::read(dir.join("vise-bundle.json")).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    value.get("abi")?.as_str().map(str::to_owned)
}

/// The left-out files for the player: the first few names, and how many more.
pub(crate) fn left_out_text(left_out: &[String]) -> Option<String> {
    if left_out.is_empty() {
        return None;
    }
    let mut names: Vec<&str> = left_out.iter().take(NAMED).map(String::as_str).collect();
    let more = left_out.len().saturating_sub(NAMED);
    names.sort_unstable();
    let names = names.join(", ");
    Some(if more > 0 {
        msg!("Not installed: {names} and {more} more. Only plugins, scripts and loose files go in, and a file already there is kept.")
    } else {
        msg!("Not installed: {names}. Only plugins, scripts and loose files go in, and a file already there is kept.")
    })
}

/// Puts a download's files in (a new mod, an update, or putting a mod back) and records them.
/// A file that is there and not this mod's is left alone and named. Gives what was left out.
pub(crate) fn install_files(
    dir: &Path,
    store: &Path,
    record: &mut ModRecord,
    download: &Path,
    others: &[ModRecord],
) -> Result<Vec<String>, String> {
    let planned = plan(download)?;
    if let Some(manifest) = &planned.manifest {
        if !manifest.name.trim().is_empty() {
            record.name = manifest.name.trim().chars().take(80).collect();
        }
        let theirs = abi_major(&manifest.vise_abi);
        let ours = installed_abi(dir);
        if let (Some(theirs), Some(ours)) = (theirs, ours.as_deref().and_then(abi_major)) {
            if theirs != ours {
                let (name, abi) = (&record.name, &manifest.vise_abi);
                return Err(msg!(
                    "{name} is made for VISE ABI {abi}, which the VISE installed here does not load: nothing was installed."
                ));
            }
        }
    }
    let mut left_out = planned.left_out;
    let taken: std::collections::HashSet<String> = others
        .iter()
        .filter(|m| m.id != record.id)
        .flat_map(|m| m.files.iter().map(|f| f.to_ascii_lowercase()))
        .collect();
    let mut wanted = Vec::new();
    for (relative, bytes) in planned.files {
        let own = record
            .files
            .iter()
            .any(|f| f.eq_ignore_ascii_case(&relative));
        let there = vise::under(dir, &relative).exists()
            || off_place(dir, store, &record.id, &relative).exists();
        if taken.contains(&relative.to_ascii_lowercase()) || (there && !own) {
            left_out.push(msg!("{relative} (already there)"));
            continue;
        }
        wanted.push((relative, bytes));
    }
    if wanted.is_empty() {
        let name = &record.name;
        return Err(match left_out_text(&left_out) {
            Some(text) => msg!("{name} has no plugin, script or loose file for VISE: nothing was installed. {text}"),
            None => msg!("{name} has no plugin, script or loose file for VISE: nothing was installed."),
        });
    }
    // An update: the old files go first.
    for relative in std::mem::take(&mut record.files) {
        let _ = fs::remove_file(vise::under(dir, &relative));
        let _ = fs::remove_file(off_place(dir, store, &record.id, &relative));
    }
    for (relative, bytes) in &wanted {
        let path = if record.on {
            vise::under(dir, relative)
        } else {
            off_place(dir, store, &record.id, relative)
        };
        vise::write_atomic(&path, bytes)?;
        record.files.push(relative.clone());
    }
    record.files.sort();
    Ok(left_out)
}

/// Keeps a download in the store for putting the mod back later; gives its path there.
fn keep(store: &Path, id: &str, download: &Path, name: &str) -> Result<PathBuf, String> {
    let folder = store.join(DOWNLOADS).join(id);
    let kept = folder.join(name);
    if download != kept {
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).map_err(vise::failed)?;
        vise::move_file(download, &kept)?;
    }
    Ok(kept)
}

/// Turns a mod on or off (see the module notes).
pub(crate) fn set_on(dir: &Path, store: &Path, id: &str, on: bool) -> Result<(), String> {
    let mut mods = read(store);
    let record = mods
        .iter_mut()
        .find(|m| m.id == id)
        .ok_or_else(|| msg_str!("That mod is not installed for this build.").to_owned())?;
    for relative in &record.files {
        let (on_place, off) = (
            vise::under(dir, relative),
            off_place(dir, store, id, relative),
        );
        let (from, to) = if on { (off, on_place) } else { (on_place, off) };
        if from.exists() && !to.exists() {
            vise::move_file(&from, &to)?;
        }
    }
    record.on = on;
    write(store, &mods)
}

fn delete_files(dir: &Path, store: &Path, record: &ModRecord) {
    for relative in &record.files {
        let _ = fs::remove_file(vise::under(dir, relative));
        let _ = fs::remove_file(off_place(dir, store, &record.id, relative));
    }
    let _ = fs::remove_dir_all(store.join(DOWNLOADS).join(&record.id));
    let _ = fs::remove_dir_all(store.join(OFF).join(&record.id));
    for folder in ["plugins/.disabled", "scripts/.disabled", "mods/stream"] {
        if let Ok(entries) = fs::read_dir(vise::under(dir, folder)) {
            for entry in entries.flatten() {
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    vise::remove_empty(&entry.path());
                }
            }
        }
    }
    for relative in &record.files {
        // The folders a mod brought, when it leaves them empty.
        let mut path = vise::under(dir, relative);
        while path.pop()
            && path != dir
            && !["plugins", "scripts", "mods"]
                .iter()
                .any(|f| path == dir.join(f))
        {
            if fs::remove_dir(&path).is_err() {
                break;
            }
        }
    }
}

/// Takes a mod's files out, and its download from the store.
pub(crate) fn remove(dir: &Path, store: &Path, id: &str) -> Result<(), String> {
    let mut mods = read(store);
    if let Some(at) = mods.iter().position(|m| m.id == id) {
        let record = mods.remove(at);
        delete_files(dir, store, &record);
    }
    write(store, &mods)
}

/// Takes every mod out (VISE's Remove).
pub(crate) fn remove_all(dir: &Path, store: &Path) -> Result<(), String> {
    for record in read(store) {
        delete_files(dir, store, &record);
    }
    let _ = fs::remove_file(store.join(RECORD));
    Ok(())
}

/// After an update replaced the program folder: puts each mod back from its kept download.
/// Lines for the Play log.
pub(crate) fn put_back(dir: &Path, store: &Path) -> Vec<String> {
    let mut mods = read(store);
    let others = mods.clone();
    let mut lines = Vec::new();
    for record in mods.iter_mut() {
        let missing = record.files.iter().any(|relative| {
            !vise::under(dir, relative).exists()
                && !off_place(dir, store, &record.id, relative).exists()
        });
        if !missing {
            continue;
        }
        let kept = store.join(DOWNLOADS).join(&record.id).join(&record.file);
        // The files are gone: none of them is there to keep.
        let mut fresh = record.clone();
        fresh.files.clear();
        lines.push(
            match install_files(dir, store, &mut fresh, &kept, &others) {
                Ok(_) => {
                    *record = fresh;
                    format!(
                        "VISE: put the mod {} back from the launcher's copy.",
                        record.name
                    )
                }
                Err(error) => format!("VISE: could not put the mod {} back: {error}", record.name),
            },
        );
    }
    let _ = write(store, &mods);
    lines
}

// ------------------------------------------------------------------ adding and updating

/// What adding a mod did.
#[derive(Debug, PartialEq)]
pub(crate) enum Added {
    Installed {
        name: String,
        left_out: Option<String>,
    },
    /// Several files fit: the player picks one.
    Choose { version: String, names: Vec<String> },
}

/// A safe file name for a download.
fn download_name(name: &str, fallback: &str) -> String {
    if crate::build_zip::valid_component(name) && name.len() <= 120 {
        name.to_owned()
    } else {
        fallback.to_owned()
    }
}

/// Downloads what `found` names into the store's download folder, checked against the asset's
/// digest and the release's `SHA256SUMS.txt` when they are given. Gives its path and file name.
fn fetch(
    store: &Path,
    repo: &str,
    found: &Found,
    progress: &dyn Fn(u64),
) -> Result<(PathBuf, String), String> {
    let folder = store.join("download");
    let _ = fs::remove_dir_all(&folder);
    match found {
        Found::File { asset, sums, .. } => {
            let name = download_name(&asset.name, "mod.zip");
            let path = folder.join(&name);
            let got = vise::fetch_to(&asset.browser_download_url, &path, MAX_DOWNLOAD, progress)?;
            let mut expected = asset.sha256();
            if let Some(sums) = sums {
                let list = folder.join("sums.txt");
                if vise::fetch_to(&sums.browser_download_url, &list, 1 << 20, &|_| {}).is_ok() {
                    let listed = fs::read_to_string(&list)
                        .ok()
                        .and_then(|text| vise::parse_sums(&text))
                        .and_then(|sums| sums.get(&asset.name).cloned());
                    expected = expected.or(listed);
                }
            }
            if expected.is_some_and(|hex| hex != got) {
                let _ = fs::remove_dir_all(&folder);
                return Err(msg_str!(
                    "The download does not match the SHA-256 its release publishes, so nothing was installed."
                )
                .to_owned());
            }
            Ok((path, name))
        }
        Found::Archive { commit } => {
            let name = format!("{}-{}.zip", id_of(repo), short(commit));
            let path = folder.join(&name);
            let url = format!("https://codeload.github.com/{repo}/zip/{commit}");
            vise::fetch_to(&url, &path, MAX_DOWNLOAD, progress)?;
            Ok((path, name))
        }
        Found::Choose { .. } => Err(msg_str!("Choose which file to install.").to_owned()),
    }
}

/// Adds a mod from `repo` (VISE installed): finds what to take, downloads it, puts it in.
pub(crate) fn add(
    dir: &Path,
    store: &Path,
    repo: &str,
    chosen: Option<&str>,
    progress: &dyn Fn(u64),
) -> Result<Added, String> {
    let id = id_of(repo);
    let mods = read(store);
    if mods.iter().any(|m| m.id == id) {
        return Err(msg_str!("That mod is already added for this build.").to_owned());
    }
    let found = find(repo, None, chosen)?;
    let (origin, commit) = match &found {
        Found::Choose { version, names } => {
            return Ok(Added::Choose {
                version: version.clone(),
                names: names.clone(),
            })
        }
        Found::File { origin, .. } => (*origin, None),
        Found::Archive { commit } => (Origin::Archive, Some(commit.clone())),
    };
    let (download, file) = fetch(store, repo, &found, progress)?;
    let mut record = ModRecord {
        id: id.clone(),
        name: repo.rsplit('/').next().unwrap_or(repo).to_owned(),
        source: Source::Github {
            repo: repo.to_owned(),
        },
        origin,
        version: found.label(),
        commit,
        pattern: chosen.map(pattern_for),
        file: file.clone(),
        files: Vec::new(),
        on: true,
        latest: None,
    };
    let result = install_files(dir, store, &mut record, &download, &mods);
    let kept = result
        .as_ref()
        .ok()
        .map(|_| keep(store, &id, &download, &file));
    let _ = fs::remove_dir_all(store.join("download"));
    let left_out = result?;
    kept.transpose()?;
    let mut mods = mods;
    mods.push(record.clone());
    write(store, &mods)?;
    Ok(Added::Installed {
        name: record.name,
        left_out: left_out_text(&left_out),
    })
}

/// Updates a mod to what its source offers now; a mod that is off stays off.
pub(crate) fn update(
    dir: &Path,
    store: &Path,
    id: &str,
    progress: &dyn Fn(u64),
) -> Result<Option<String>, String> {
    let mut mods = read(store);
    let at = mods
        .iter()
        .position(|m| m.id == id)
        .ok_or_else(|| msg_str!("That mod is not installed for this build.").to_owned())?;
    let Source::Github { repo } = mods[at].source.clone();
    let found = find(&repo, mods[at].pattern.as_deref(), None)?;
    if update_of(&mods[at], &found).is_none() {
        mods[at].latest = None;
        write(store, &mods)?;
        return Ok(None);
    }
    let (download, file) = fetch(store, &repo, &found, progress)?;
    let mut record = mods[at].clone();
    let others = mods.clone();
    let result = install_files(dir, store, &mut record, &download, &others);
    if result.is_err() {
        let _ = fs::remove_dir_all(store.join("download"));
    }
    let left_out = result?;
    keep(store, id, &download, &file)?;
    let _ = fs::remove_dir_all(store.join("download"));
    match &found {
        Found::File { origin, .. } => {
            record.origin = *origin;
            record.commit = None;
        }
        Found::Archive { commit } => {
            record.origin = Origin::Archive;
            record.commit = Some(commit.clone());
        }
        Found::Choose { .. } => {}
    }
    record.version = found.label();
    record.file = file;
    record.latest = None;
    mods[at] = record;
    write(store, &mods)?;
    Ok(left_out_text(&left_out))
}

/// Asks each mod's source for a newer version and keeps what it found. Errors are left out: a
/// mod that could not be checked shows no update.
pub(crate) fn check(store: &Path) {
    let mut mods = read(store);
    if mods.is_empty() {
        return;
    }
    for record in mods.iter_mut() {
        let Source::Github { repo } = record.source.clone();
        if let Ok(found) = find(&repo, record.pattern.as_deref(), None) {
            record.latest = update_of(record, &found);
        }
    }
    let _ = write(store, &mods);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vise::tests::{listing, temp, zip_of};

    fn asset(name: &str) -> GhAsset {
        GhAsset {
            name: name.into(),
            browser_download_url: format!("https://github.com/o/r/releases/download/t/{name}"),
            size: 1,
            digest: None,
        }
    }

    fn record(id: &str) -> ModRecord {
        ModRecord {
            id: id.into(),
            name: id.into(),
            source: Source::Github {
                repo: format!("o/{id}"),
            },
            origin: Origin::Release,
            version: "1.0".into(),
            commit: None,
            pattern: None,
            file: "mod.zip".into(),
            files: Vec::new(),
            on: true,
            latest: None,
        }
    }

    #[test]
    fn a_repository_is_read_from_what_the_player_types() {
        for input in [
            "someone/better-sky",
            " https://github.com/someone/better-sky ",
            "github.com/someone/better-sky.git",
            "https://github.com/someone/better-sky/releases/tag/v1",
            "http://www.github.com/someone/better-sky/",
        ] {
            assert_eq!(
                parse_repo(input).as_deref(),
                Some("someone/better-sky"),
                "{input}"
            );
        }
        for input in [
            "",
            "someone",
            "https://gitlab.com/someone/better-sky",
            "https://evil.example/github.com/a/b",
            "-bad/repo",
            "someone/..",
            "some one/repo",
        ] {
            assert_eq!(parse_repo(input), None, "{input}");
        }
    }

    /// In the shape of GitHub's answer to `GET /repos/{repo}/releases`, cut down to the fields read.
    const RELEASES: &str = r#"[
        {"tag_name":"v2.0.0-rc1","draft":false,"prerelease":true,"assets":[{"name":"Mod-2.0.0-rc1.zip","browser_download_url":"https://github.com/o/r/releases/download/v2.0.0-rc1/Mod-2.0.0-rc1.zip","size":9}]},
        {"tag_name":"v1.2.0","draft":false,"prerelease":false,"assets":[
            {"name":"Mod-1.2.0-larp.zip","browser_download_url":"https://github.com/o/r/releases/download/v1.2.0/Mod-1.2.0-larp.zip","size":10,"digest":"sha256:0000000000000000000000000000000000000000000000000000000000000000"},
            {"name":"Mod-1.2.0-darner.zip","browser_download_url":"https://github.com/o/r/releases/download/v1.2.0/Mod-1.2.0-darner.zip","size":10},
            {"name":"notes.pdf","browser_download_url":"https://github.com/o/r/releases/download/v1.2.0/notes.pdf","size":1},
            {"name":"SHA256SUMS.txt","browser_download_url":"https://github.com/o/r/releases/download/v1.2.0/SHA256SUMS.txt","size":1}]},
        {"tag_name":"v1.1.0","draft":false,"prerelease":false,"assets":[{"name":"Mod-1.1.0-larp.zip","browser_download_url":"https://github.com/o/r/releases/download/v1.1.0/Mod-1.1.0-larp.zip","size":10}]}
    ]"#;

    #[test]
    fn the_asset_is_picked_from_the_release_then_the_prerelease_then_the_archive() {
        let releases: Vec<GhRelease> = serde_json::from_str(RELEASES).unwrap();
        // Two fit in the newest release: the player picks.
        match pick(&releases, None, None) {
            Pick::Choose { origin, tag, names } => {
                assert_eq!(origin, Origin::Release);
                assert_eq!(tag, "1.2.0");
                assert_eq!(names, vec!["Mod-1.2.0-larp.zip", "Mod-1.2.0-darner.zip"]);
            }
            other => panic!("{other:?}"),
        }
        // Picked once, the pattern keeps finding it in later releases.
        let pattern = pattern_for("Mod-1.1.0-larp.zip");
        match pick(&releases, Some(&pattern), None) {
            Pick::Asset {
                asset, sums, tag, ..
            } => {
                assert_eq!(asset.name, "Mod-1.2.0-larp.zip");
                assert_eq!(tag, "1.2.0");
                assert_eq!(sums.unwrap().name, "SHA256SUMS.txt");
            }
            other => panic!("{other:?}"),
        }
        match pick(&releases, None, Some("Mod-1.2.0-darner.zip")) {
            Pick::Asset { asset, .. } => assert_eq!(asset.name, "Mod-1.2.0-darner.zip"),
            other => panic!("{other:?}"),
        }
        // Only a pre-release fits: it is taken.
        let pre: Vec<GhRelease> = serde_json::from_str(
            r#"[{"tag_name":"v0.1-beta","prerelease":true,"assets":[{"name":"x.asi","browser_download_url":"https://github.com/o/r/x.asi"}]},
                {"tag_name":"v0.0.9","prerelease":false,"assets":[{"name":"source.tar.gz","browser_download_url":"https://github.com/o/r/s"}]}]"#,
        )
        .unwrap();
        match pick(&pre, None, None) {
            Pick::Asset { origin, asset, .. } => {
                assert_eq!(origin, Origin::Prerelease);
                assert_eq!(asset.name, "x.asi");
            }
            other => panic!("{other:?}"),
        }
        // No releases, or none with a fitting file: the archive.
        assert_eq!(pick(&[], None, None), Pick::Archive);
        let drafts: Vec<GhRelease> = serde_json::from_str(
            r#"[{"tag_name":"v1","draft":true,"assets":[{"name":"m.zip","browser_download_url":"https://github.com/m"}]}]"#,
        )
        .unwrap();
        assert_eq!(pick(&drafts, None, None), Pick::Archive);
        // The archive's commit, from the repository and branch answers.
        assert_eq!(
            parse_default_branch(br#"{"full_name":"o/r","default_branch":"main"}"#).as_deref(),
            Some("main")
        );
        let sha = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            parse_branch_commit(
                format!(r#"{{"name":"main","commit":{{"sha":"{sha}"}}}}"#).as_bytes()
            )
            .as_deref(),
            Some(sha)
        );
        assert_eq!(parse_branch_commit(br#"{"commit":{"sha":"short"}}"#), None);
    }

    #[test]
    fn a_pattern_leaves_the_version_open() {
        let p = regex::Regex::new(&pattern_for("Better.Sky-1.2.0-larp.zip")).unwrap();
        assert!(p.is_match("Better.Sky-1.10-larp.zip"));
        assert!(p.is_match("Better.Sky-2-larp.zip"));
        assert!(!p.is_match("Better.Sky-1.2.0-darner.zip"));
        assert!(!p.is_match("BetterXSky-1.2.0-larp.zip"));
    }

    #[test]
    fn updates_compare_versions_and_commits() {
        let mut r = record("m");
        let file = |v: &str| Found::File {
            origin: Origin::Release,
            version: v.into(),
            asset: asset("m.zip"),
            sums: None,
        };
        assert_eq!(update_of(&r, &file("1.1")).as_deref(), Some("1.1"));
        assert_eq!(update_of(&r, &file("1.0")), None);
        assert_eq!(update_of(&r, &file("0.9")), None);
        assert_eq!(
            update_of(
                &r,
                &Found::Archive {
                    commit: "a".repeat(40)
                }
            ),
            None
        );
        r.origin = Origin::Archive;
        r.commit = Some("a".repeat(40));
        assert_eq!(
            update_of(
                &r,
                &Found::Archive {
                    commit: "a".repeat(40)
                }
            ),
            None
        );
        assert_eq!(
            update_of(
                &r,
                &Found::Archive {
                    commit: "b".repeat(40)
                }
            )
            .as_deref(),
            Some("bbbbbbb")
        );
        // A release after an archive install is an update.
        assert_eq!(update_of(&r, &file("0.1")).as_deref(), Some("0.1"));
    }

    #[test]
    fn only_plugins_scripts_and_loose_files_go_in() {
        let root = temp("mod-plan");
        let zip = root.join("BetterSky-1.0.zip");
        fs::write(
            &zip,
            zip_of(&[
                ("BetterSky/plugins/BetterSky.asi", b"asi"),
                ("BetterSky/plugins/BetterSky/config.ini", b"ini"),
                ("BetterSky/Scripts/sky.luau", b"luau"),
                ("BetterSky/mods/stream/sky.ztd", b"tex"),
                (
                    "BetterSky/mods.json",
                    br#"{"schema":"vise.mod_package.v1","name":"Better Sky","vise_abi":"1.1"}"#,
                ),
                ("BetterSky/README.md", b"read me"),
                ("BetterSky/xinput1_4.dll", b"not ours to take"),
                ("BetterSky/plugins/vise-mnk.ini", b"the player's"),
                ("BetterSky/plugins/.disabled/x.asi", b"off"),
            ]),
        )
        .unwrap();
        let planned = plan(&zip).unwrap();
        let places: Vec<&str> = planned.files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            places,
            vec![
                "plugins/BetterSky.asi",
                "plugins/BetterSky/config.ini",
                "scripts/sky.luau",
                "mods/stream/sky.ztd",
            ]
        );
        assert_eq!(planned.manifest.unwrap().name, "Better Sky");
        assert_eq!(
            planned.left_out,
            vec![
                "README.md",
                "xinput1_4.dll",
                "plugins/vise-mnk.ini",
                "plugins/.disabled/x.asi"
            ]
        );
        // A folder of VISE's at the top is not taken off.
        let flat = root.join("flat.zip");
        fs::write(
            &flat,
            zip_of(&[("plugins/a.asi", b"a"), ("plugins/b.asi", b"b")]),
        )
        .unwrap();
        let places: Vec<String> = plan(&flat)
            .unwrap()
            .files
            .into_iter()
            .map(|f| f.0)
            .collect();
        assert_eq!(places, vec!["plugins/a.asi", "plugins/b.asi"]);
        // Bare files.
        let asi = root.join("Trainer.asi");
        fs::write(&asi, b"asi").unwrap();
        assert_eq!(plan(&asi).unwrap().files[0].0, "plugins/Trainer.asi");
        let luau = root.join("hud.luau");
        fs::write(&luau, b"luau").unwrap();
        assert_eq!(plan(&luau).unwrap().files[0].0, "scripts/hud.luau");
        // A path out of the folder refuses the whole download.
        let evil = root.join("evil.zip");
        fs::write(
            &evil,
            zip_of(&[("plugins/ok.asi", b"a"), ("../../evil.asi", b"x")]),
        )
        .unwrap();
        assert!(plan(&evil).is_err());
        let evil = root.join("evil2.zip");
        fs::write(&evil, zip_of(&[("C:/Windows/evil.asi", b"x")])).unwrap();
        assert!(plan(&evil).is_err());
    }

    #[test]
    fn on_and_off_move_files_to_disabled_and_remove_takes_only_the_mods() {
        let root = temp("mod-onoff");
        let (dir, store) = (root.join("bin"), root.join("store"));
        fs::create_dir_all(dir.join("plugins")).unwrap();
        fs::write(dir.join("plugins/players.asi"), b"mine").unwrap();
        let zip = root.join("m.zip");
        fs::write(
            &zip,
            zip_of(&[
                ("plugins/m.asi", b"m"),
                ("plugins/players.asi", b"would replace the player's"),
                ("scripts/m.luau", b"s"),
                ("mods/common/data/handling.meta", b"h"),
            ]),
        )
        .unwrap();
        let mut r = record("m");
        let left = install_files(&dir, &store, &mut r, &zip, &[]).unwrap();
        assert_eq!(left, vec!["plugins/players.asi (already there)"]);
        assert_eq!(fs::read(dir.join("plugins/players.asi")).unwrap(), b"mine");
        write(&store, std::slice::from_ref(&r)).unwrap();
        set_on(&dir, &store, "m", false).unwrap();
        assert!(dir.join("plugins/.disabled/m.asi").is_file());
        assert!(dir.join("scripts/.disabled/m.luau").is_file());
        assert!(!dir.join("plugins/m.asi").exists() && !dir.join("scripts/m.luau").exists());
        assert!(!dir.join("mods/common/data/handling.meta").exists());
        assert!(store.join("off/m/mods/common/data/handling.meta").is_file());
        // An update keeps it off.
        let mut r = read(&store).remove(0);
        install_files(&dir, &store, &mut r, &zip, &[]).unwrap();
        assert!(!r.on && dir.join("plugins/.disabled/m.asi").is_file());
        assert!(!dir.join("plugins/m.asi").exists());
        set_on(&dir, &store, "m", true).unwrap();
        assert!(dir.join("plugins/m.asi").is_file());
        assert!(dir.join("mods/common/data/handling.meta").is_file());
        remove(&dir, &store, "m").unwrap();
        assert_eq!(listing(&dir), vec!["plugins/players.asi"]);
    }

    #[test]
    fn a_file_another_mod_brought_is_left_alone() {
        let root = temp("mod-clash");
        let (dir, store) = (root.join("bin"), root.join("store"));
        fs::create_dir_all(&dir).unwrap();
        let zip = root.join("a.zip");
        fs::write(&zip, zip_of(&[("plugins/shared.asi", b"a")])).unwrap();
        let mut a = record("a");
        install_files(&dir, &store, &mut a, &zip, &[]).unwrap();
        let mut b = record("b");
        let err = install_files(&dir, &store, &mut b, &zip, std::slice::from_ref(&a)).unwrap_err();
        assert!(err.contains("already there"), "{err}");
        assert_eq!(fs::read(dir.join("plugins/shared.asi")).unwrap(), b"a");
    }
}
