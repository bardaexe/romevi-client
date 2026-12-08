//! The mod catalog (github.com/dazacode/ViL-mods): every mod the Mods page lists, with the
//! builds that load it.
//!
//! The catalog's CI checks each `mods/<id>/mod.json` against its schema, downloads every file to
//! check its size and SHA-256, and publishes one `index.json` on GitHub Pages
//! (`brand::MOD_CATALOG`): the entries, the kinds of mod, and `runtimes.json` (which builds load
//! which kind, matched by repo). The launcher reads that file the way it reads the community
//! benchmark's aggregate: in the background, at most every hour unless the player asks again,
//! with `If-None-Match`, kept on disk so the page has something offline.
//!
//! Its mods are followed by those of the GTA VI mod catalog's feed (`brand::MOD_FEED`), read
//! the same way: the mods only, as builds are on the Builds page.
//!
//! Only descriptions are read here. The files stay on their authors' pages; nothing is
//! downloaded or installed from this module.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The index format this launcher reads.
const SCHEMA: u32 = 1;
/// The index is asked for again at most this often on its own.
const REFRESH: Duration = Duration::from_secs(3600);
/// After a request that got no index, it is asked for again this much later.
const RETRY: Duration = Duration::from_secs(5 * 60);
/// The largest index read (each entry's README is at most 32 KiB).
const INDEX_LIMIT: u64 = 8_000_000;

// --- The index, as the catalog's scripts/build-index.mjs writes it ------------------------
// Every field the page does not need is left out, and unknown ones are ignored, so a newer
// catalog with more fields still reads.

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct Index {
    #[serde(default)]
    pub schema: u32,
    #[serde(default)]
    pub generated: Option<String>,
    #[serde(default)]
    pub runtimes: Vec<Runtime>,
    /// Kept as JSON until read one by one: one entry the launcher can't read does not hide
    /// the others.
    #[serde(default)]
    pub mods: Vec<Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct Runtime {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// `owner/name` of each build of this runtime.
    #[serde(default)]
    pub repos: Vec<String>,
    /// Each kind it loads, with where and how (not needed here).
    #[serde(default)]
    pub kinds: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub(crate) struct Author {
    pub name: String,
    #[serde(default)]
    pub github: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct Entry {
    id: String,
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    authors: Vec<Author>,
    #[serde(default)]
    license: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    kind: String,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    runtimes: Option<Vec<String>>,
    #[serde(default)]
    requires: Vec<Require>,
    #[serde(default)]
    files: Vec<File>,
    #[serde(default)]
    build_from_source: Option<Value>,
    #[serde(default)]
    images: Option<Images>,
    #[serde(default)]
    translations: BTreeMap<String, Translation>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct Require {
    id: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct File {
    url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct Images {
    #[serde(default)]
    icon: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub(crate) struct Translation {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
}

// --- What the window gets ----------------------------------------------------------------

/// One build family that loads mods, for the page's "works with" line.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct RuntimeCard {
    pub id: String,
    pub name: String,
    pub repos: Vec<String>,
}

/// One mod on the Mods page.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct ModCard {
    pub id: String,
    pub name: String,
    pub version: String,
    pub summary: String,
    pub authors: Vec<Author>,
    pub license: Option<String>,
    /// The mod's own page (https only), where its files are.
    pub source: Option<String>,
    pub tags: Vec<String>,
    pub kind: String,
    pub language: Option<String>,
    /// Ids of the runtimes that load it: its own list, else every runtime that loads its kind.
    pub runtimes: Vec<String>,
    /// Other catalog mods it needs.
    pub requires: Vec<String>,
    /// "files": downloads listed with their hashes; "source": the player builds it.
    pub delivery: &'static str,
    /// The downloads' total size in bytes (0 for "source").
    pub size: u64,
    /// The icon on the catalog's site, when the entry has one.
    pub icon: Option<String>,
    /// Name and summary in the launcher's other languages, by language tag.
    pub translations: BTreeMap<String, Translation>,
    /// A DLL of this mod is in VIctory-NVIDIA's mods folder (src/mods.rs), matched by file name.
    pub installed: bool,
    /// Where it is listed: "vil" (ViL-mods), "vicemods" (Vice Mods VI's catalog, vice_mods.rs)
    /// or "feed" (the GTA VI mod catalog's feed).
    pub catalog: &'static str,
    /// The feed's grade, A to D: how well it can be checked (a live repo, published hashes, a
    /// licence), not whether it is safe. None for ViL-mods.
    pub grade: Option<String>,
    /// A picture for the card's cover (the feed's `thumbnail`), on a GitHub image host, or the
    /// Vice Mods catalog's on its own.
    pub thumbnail: Option<String>,
    /// `owner/slug` of a mod in the Vice Mods catalog (vice_mods.rs), for its app links.
    pub vicemods: Option<String>,
}

/// The Mods page.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct CatalogView {
    /// "ready": an index (maybe an older one, see `failed`); "loading": none yet, asking;
    /// "offline": none, and the last request got none; "newer": the index needs a newer launcher.
    pub status: &'static str,
    pub fetching: bool,
    /// The last request got no index (offline, an error).
    pub failed: bool,
    pub generated: Option<String>,
    /// The catalog's repo and its "Adding a mod" page.
    pub repo: &'static str,
    pub contribute: &'static str,
    pub runtimes: Vec<RuntimeCard>,
    pub mods: Vec<ModCard>,
}

fn https(url: Option<String>) -> Option<String> {
    url.filter(|u| u.starts_with("https://") && !u.contains(char::is_whitespace))
}

/// The folder the index is published in (`…/ViL-mods/`), for the mods' icons.
fn site() -> &'static str {
    let url = crate::brand::MOD_CATALOG;
    &url[..url.rfind('/').map_or(url.len(), |i| i + 1)]
}

/// A downloaded file's name: its own `name`, else the URL's last part.
fn file_name(file: &File) -> String {
    file.name.clone().unwrap_or_else(|| {
        let path = file.url.split(['?', '#']).next().unwrap_or("");
        path.rsplit('/').next().unwrap_or("").to_string()
    })
}

fn card(entry: Entry, runtimes: &[Runtime], installed: &[String]) -> ModCard {
    let loads: Vec<String> = match &entry.runtimes {
        Some(ids) => ids
            .iter()
            .filter(|id| runtimes.iter().any(|r| &r.id == *id))
            .cloned()
            .collect(),
        None => runtimes
            .iter()
            .filter(|r| r.kinds.contains_key(&entry.kind))
            .map(|r| r.id.clone())
            .collect(),
    };
    // Only a DLL the runtime loads by name is found in its mods folder.
    let is_installed = entry.kind == "victory-dll"
        && entry.files.iter().any(|f| {
            let name = file_name(f).to_ascii_lowercase();
            name.ends_with(".dll") && installed.iter().any(|i| i.eq_ignore_ascii_case(&name))
        });
    let icon = entry
        .images
        .as_ref()
        .and_then(|i| i.icon.as_deref())
        .filter(|icon| *icon == "icon.png")
        .filter(|_| {
            entry
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        })
        .map(|icon| format!("{}mods/{}/{icon}", site(), entry.id));
    let delivery = if entry.files.is_empty() && entry.build_from_source.is_some() {
        "source"
    } else {
        "files"
    };
    ModCard {
        size: entry.files.iter().map(|f| f.size).sum(),
        id: entry.id,
        name: entry.name,
        version: entry.version,
        summary: entry.summary,
        authors: entry.authors,
        license: entry.license,
        source: https(entry.source),
        tags: entry.tags,
        kind: entry.kind,
        language: entry.language,
        runtimes: loads,
        requires: entry.requires.into_iter().map(|r| r.id).collect(),
        delivery,
        icon,
        translations: entry.translations,
        installed: is_installed,
        catalog: "vil",
        grade: None,
        thumbnail: None,
        vicemods: None,
    }
}

/// The index's runtimes and mods as the page shows them. `installed` is the DLL names in
/// VIctory-NVIDIA's mods folder. Entries the launcher can't read are left out, by name.
pub(crate) fn cards(index: &Index, installed: &[String]) -> (Vec<RuntimeCard>, Vec<ModCard>) {
    let runtimes = index
        .runtimes
        .iter()
        .map(|r| RuntimeCard {
            id: r.id.clone(),
            name: if r.name.is_empty() {
                r.id.clone()
            } else {
                r.name.clone()
            },
            repos: r.repos.clone(),
        })
        .collect();
    let mut mods: Vec<ModCard> = index
        .mods
        .iter()
        .filter_map(|v| serde_json::from_value::<Entry>(v.clone()).ok())
        .filter(|e| !e.id.is_empty() && !e.name.trim().is_empty())
        .map(|e| card(e, &index.runtimes, installed))
        .collect();
    mods.sort_by_key(|m| m.name.to_lowercase());
    (runtimes, mods)
}

// --- The GTA VI mod catalog's launcher feed (brand::MOD_FEED) ------------------------------
// Entries checked against their upstream and graded A–F on how checkable they are. Only its mods
// are shown: builds and their launchers are on the Builds page, and an entry only for a console
// does not run here.

/// The feed format this launcher reads; another one is left unread.
const FEED_SCHEMA: u32 = 1;
/// The feed's kinds that are not mods: builds and their launchers, and research notes.
const NOT_MODS: &[&str] = &["port", "launcher", "research", "guide"];

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct Feed {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub generated_at: Option<String>,
    /// Kept as JSON until read one by one, as the index's mods are.
    #[serde(default)]
    pub entries: Vec<Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct FeedEntry {
    id: String,
    name: String,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    targets: Vec<String>,
    #[serde(default)]
    status: String,
    #[serde(default)]
    license: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    repo: Option<String>,
    /// Set while GitHub does not serve `repo`: the code is on this copy.
    #[serde(default)]
    mirror: Option<String>,
    #[serde(default)]
    trust: Option<String>,
    /// The repo's social preview or first README picture.
    #[serde(default)]
    thumbnail: Option<String>,
    #[serde(default)]
    artifacts: Vec<FeedArtifact>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct FeedArtifact {
    #[serde(default)]
    size: Option<u64>,
}

/// `owner/name`, lowercase, of a GitHub link or of an `owner/name`; None for anything else.
fn github_key(link: &str) -> Option<String> {
    let path = link.trim().trim_end_matches('/').trim_end_matches(".git");
    let path = path.strip_prefix("https://github.com/").unwrap_or(path);
    let mut parts = path.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    (parts.next().is_none() && !owner.is_empty() && !name.is_empty() && !owner.contains(':'))
        .then(|| format!("{owner}/{name}").to_lowercase())
}

/// The hosts a feed picture may come from: GitHub's own (the window's img-src allows them).
const PICTURE_HOSTS: &[&str] = &[
    "raw.githubusercontent.com",
    "repository-images.githubusercontent.com",
    "user-images.githubusercontent.com",
];

/// A feed picture the window may load: https on one of `PICTURE_HOSTS`.
fn picture(url: Option<String>) -> Option<String> {
    let url = https(url)?;
    let host = url["https://".len()..].split(['/', '?', '#']).next()?;
    (PICTURE_HOSTS.contains(&host) && !url.contains(['"', '\'', '<', '>'])).then_some(url)
}

fn feed_card(entry: FeedEntry) -> ModCard {
    let owner = entry
        .repo
        .as_deref()
        .and_then(|repo| repo.strip_prefix("https://github.com/"))
        .and_then(|path| path.split('/').next())
        .filter(|owner| {
            !owner.is_empty()
                && owner
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        .map(str::to_owned);
    ModCard {
        // The page opens the copy while GitHub does not serve the repo.
        source: https(entry.mirror).or_else(|| https(entry.repo)),
        // The first file is the one to take (archives and programs lead).
        size: entry.artifacts.first().and_then(|a| a.size).unwrap_or(0),
        delivery: if entry.artifacts.is_empty() {
            "source"
        } else {
            "files"
        },
        id: entry.id,
        name: entry.name,
        version: entry.version.unwrap_or_default(),
        summary: entry.summary.unwrap_or_default(),
        authors: owner
            .clone()
            .map(|name| {
                vec![Author {
                    github: Some(name.clone()),
                    name,
                }]
            })
            .unwrap_or_default(),
        license: entry.license,
        tags: Some(entry.category)
            .filter(|c| !c.is_empty())
            .into_iter()
            .collect(),
        kind: entry.kind,
        language: None,
        runtimes: Vec::new(),
        requires: Vec::new(),
        // The author's GitHub picture, as the Builds page shows a project's.
        icon: owner
            .as_ref()
            .map(|owner| format!("https://github.com/{owner}.png?size=80")),
        thumbnail: picture(entry.thumbnail),
        translations: BTreeMap::new(),
        installed: false,
        catalog: "feed",
        grade: entry.trust,
        vicemods: None,
    }
}

/// The feed's mods the page shows: verified, graded A to D, for a PC, not a build (`builds`:
/// the projects' and the runtimes' `owner/name`, lowercase) and not already listed from ViL-mods
/// (`listed`). Best grade first, then by name.
pub(crate) fn feed_cards(feed: &Feed, builds: &[String], listed: &[ModCard]) -> Vec<ModCard> {
    let taken: Vec<String> = listed
        .iter()
        .filter_map(|m| m.source.as_deref().and_then(github_key))
        .collect();
    let mut mods: Vec<ModCard> = feed
        .entries
        .iter()
        .filter_map(|v| serde_json::from_value::<FeedEntry>(v.clone()).ok())
        .filter(|e| !e.id.is_empty() && !e.name.trim().is_empty() && e.status == "verified")
        .filter(|e| matches!(e.trust.as_deref(), Some("A" | "B" | "C" | "D")))
        .filter(|e| e.targets.iter().any(|t| t == "pc" || t == "pc-port"))
        .filter(|e| !NOT_MODS.contains(&e.kind.as_str()))
        .filter(|e| {
            !e.repo
                .as_deref()
                .and_then(github_key)
                .is_some_and(|key| builds.contains(&key) || taken.contains(&key))
        })
        .map(feed_card)
        .collect();
    mods.sort_by(|a, b| {
        a.grade
            .cmp(&b.grade)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    mods
}

fn parse_feed(bytes: &[u8]) -> Option<Feed> {
    let feed: Feed = serde_json::from_slice(bytes).ok()?;
    (feed.schema_version == FEED_SCHEMA).then_some(feed)
}

/// An index this launcher reads, or Err(true) for one that needs a newer launcher, Err(false)
/// for something that is not an index.
fn parse(bytes: &[u8]) -> Result<Index, bool> {
    let index: Index = serde_json::from_slice(bytes).map_err(|_| false)?;
    match index.schema {
        SCHEMA => Ok(index),
        n if n > SCHEMA => Err(true),
        _ => Err(false),
    }
}

// --- Fetching and the cache --------------------------------------------------------------

struct Store {
    loaded: bool,
    index: Option<Arc<Index>>,
    etag: Option<String>,
    /// Seconds since 1970 of the last answer (new or unchanged), or of a failed request moved
    /// back so the next comes `RETRY` later.
    checked: u64,
    fetching: bool,
    failed: bool,
    newer: bool,
}

/// The feed's copy and requests, beside the index's.
#[derive(Default)]
struct FeedStore {
    loaded: bool,
    feed: Option<Arc<Feed>>,
    etag: Option<String>,
    checked: u64,
    fetching: bool,
    failed: bool,
}

fn feed_store() -> &'static Mutex<FeedStore> {
    static STORE: OnceLock<Mutex<FeedStore>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(FeedStore::default()))
}

fn store() -> &'static Mutex<Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE.get_or_init(|| {
        Mutex::new(Store {
            loaded: false,
            index: None,
            etag: None,
            checked: 0,
            fetching: false,
            failed: false,
            newer: false,
        })
    })
}

#[derive(Default, Serialize, Deserialize)]
struct CacheMeta {
    etag: Option<String>,
    checked: u64,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn checked_at(answered: bool, now: u64) -> u64 {
    if answered {
        now
    } else {
        now.saturating_sub(REFRESH.as_secs() - RETRY.as_secs())
    }
}

/// The view's state from what the store has.
fn status(has_index: bool, fetching: bool, failed: bool, newer: bool) -> &'static str {
    match (has_index, newer, fetching, failed) {
        (true, _, _, _) => "ready",
        (false, true, _, _) => "newer",
        (false, false, true, _) => "loading",
        (false, false, false, true) => "offline",
        (false, false, false, false) => "loading",
    }
}

/// The Mods page. Reads the cached index and feed from `dir` the first time; asks for newer ones
/// in the background when they are older than an hour, or at once with `refresh`, and calls
/// `changed` when one came. Never blocks and never fails: offline, the cached copies (or none)
/// are what there is. `builds` is the repos of the projects on the Builds page, left out of the
/// feed's mods.
pub(crate) fn view(
    dir: &Path,
    refresh: bool,
    installed: &[String],
    builds: &[String],
    changed: impl Fn() + Send + Clone + 'static,
) -> CatalogView {
    let mut s = store().lock().unwrap();
    if !s.loaded {
        s.loaded = true;
        if let Ok(bytes) = std::fs::read(dir.join("index.json")) {
            s.index = parse(&bytes).ok().map(Arc::new);
        }
        if let Some(meta) = std::fs::read(dir.join("index.meta.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<CacheMeta>(&b).ok())
        {
            if s.index.is_some() {
                s.etag = meta.etag;
            }
            s.checked = meta.checked;
        }
    }
    let stale = now().saturating_sub(s.checked) >= REFRESH.as_secs();
    // Tests never reach the network.
    if (stale || refresh) && !s.fetching && !cfg!(test) {
        s.fetching = true;
        let etag = if s.index.is_some() {
            s.etag.clone()
        } else {
            None
        };
        let (dir, changed) = (dir.to_path_buf(), changed.clone());
        std::thread::spawn(move || fetch_into(&dir, etag, changed));
    }
    let mut f = feed_store().lock().unwrap();
    if !f.loaded {
        f.loaded = true;
        if let Ok(bytes) = std::fs::read(dir.join("feed.json")) {
            f.feed = parse_feed(&bytes).map(Arc::new);
        }
        if let Some(meta) = std::fs::read(dir.join("feed.meta.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<CacheMeta>(&b).ok())
        {
            if f.feed.is_some() {
                f.etag = meta.etag;
            }
            f.checked = meta.checked;
        }
    }
    let feed_stale = now().saturating_sub(f.checked) >= REFRESH.as_secs();
    if (feed_stale || refresh) && !f.fetching && !cfg!(test) {
        f.fetching = true;
        let etag = if f.feed.is_some() {
            f.etag.clone()
        } else {
            None
        };
        let dir = dir.to_path_buf();
        std::thread::spawn(move || fetch_feed_into(&dir, etag, changed));
    }
    let (runtimes, mut mods) = s
        .index
        .as_deref()
        .map(|index| cards(index, installed))
        .unwrap_or_default();
    if let Some(feed) = f.feed.as_deref() {
        // A build is never a mod: the projects, and every build a runtime names.
        let builds: Vec<String> = builds
            .iter()
            .chain(runtimes.iter().flat_map(|r| r.repos.iter()))
            .filter_map(|repo| github_key(repo))
            .collect();
        let more = feed_cards(feed, &builds, &mods);
        mods.extend(more);
    }
    let has = s.index.is_some() || f.feed.is_some();
    CatalogView {
        status: status(has, s.fetching || f.fetching, s.failed && f.failed, s.newer),
        fetching: s.fetching || f.fetching,
        failed: s.failed || f.failed,
        generated: s
            .index
            .as_ref()
            .and_then(|i| i.generated.clone())
            .or_else(|| f.feed.as_ref().and_then(|feed| feed.generated_at.clone())),
        repo: crate::brand::MOD_CATALOG_REPO,
        contribute: crate::brand::MOD_CATALOG_CONTRIBUTE,
        runtimes,
        mods,
    }
}

fn fetch_feed_into(dir: &PathBuf, etag: Option<String>, changed: impl Fn()) {
    let result = fetch(crate::brand::MOD_FEED, etag.as_deref());
    let mut f = feed_store().lock().unwrap();
    f.fetching = false;
    let answered = match result {
        Fetched::New(bytes, etag) => match parse_feed(&bytes) {
            Some(feed) => {
                let _ = std::fs::create_dir_all(dir);
                let _ = std::fs::write(dir.join("feed.json"), &bytes);
                f.feed = Some(Arc::new(feed));
                f.etag = etag;
                true
            }
            None => false,
        },
        Fetched::Same => true,
        Fetched::Failed => false,
    };
    f.failed = !answered;
    f.checked = checked_at(answered, now());
    let meta = CacheMeta {
        etag: f.etag.clone(),
        checked: f.checked,
    };
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(
        dir.join("feed.meta.json"),
        serde_json::to_vec(&meta).unwrap_or_default(),
    );
    drop(f);
    changed();
}

fn fetch_into(dir: &PathBuf, etag: Option<String>, changed: impl Fn()) {
    let result = fetch(crate::brand::MOD_CATALOG, etag.as_deref());
    let mut s = store().lock().unwrap();
    s.fetching = false;
    let answered = match result {
        Fetched::New(bytes, etag) => match parse(&bytes) {
            Ok(index) => {
                let _ = std::fs::create_dir_all(dir);
                let _ = std::fs::write(dir.join("index.json"), &bytes);
                s.index = Some(Arc::new(index));
                s.etag = etag;
                s.newer = false;
                true
            }
            Err(newer) => {
                s.newer = newer;
                false
            }
        },
        Fetched::Same => true,
        Fetched::Failed => false,
    };
    s.failed = !answered;
    s.checked = checked_at(answered, now());
    let meta = CacheMeta {
        etag: s.etag.clone(),
        checked: s.checked,
    };
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(
        dir.join("index.meta.json"),
        serde_json::to_vec(&meta).unwrap_or_default(),
    );
    drop(s);
    // The page asks again while `fetching`; this wakes the window for the snapshot too.
    changed();
}

enum Fetched {
    New(Vec<u8>, Option<String>),
    Same,
    Failed,
}

/// Asks for `url` (the index or the feed) through ureq, which takes the proxy from the
/// environment (proxy.rs), like the project list.
fn fetch(url: &str, etag: Option<&str>) -> Fetched {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .user_agent(crate::brand::USER_AGENT)
        .build();
    let mut request = agent.get(url);
    if let Some(etag) = etag {
        request = request.set("If-None-Match", etag);
    }
    match request.call() {
        Ok(response) if response.status() == 304 => Fetched::Same,
        Ok(response) => {
            let etag = response.header("ETag").map(str::to_string);
            let mut bytes = Vec::new();
            if response
                .into_reader()
                .take(INDEX_LIMIT + 1)
                .read_to_end(&mut bytes)
                .is_err()
                || bytes.len() as u64 > INDEX_LIMIT
            {
                return Fetched::Failed;
            }
            Fetched::New(bytes, etag)
        }
        Err(ureq::Error::Status(304, _)) => Fetched::Same,
        Err(_) => Fetched::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn index(mods: Vec<Value>) -> Index {
        let bytes = serde_json::to_vec(&json!({
            "schema": 1,
            "generated": "2026-11-30T04:35:33.745Z",
            "commit": "7e604a8",
            "something_new": { "a": 1 },
            "kinds": { "victory-dll": "A DLL." },
            "runtimes": [
                {
                    "id": "victory-nvidia",
                    "name": "VIctory-NVIDIA",
                    "repos": ["trustno1-coder/VIctory-NVIDIA"],
                    "kinds": { "victory-dll": { "dir": "{victory_home}/mods" }, "loose-files": { "dir": "{game_dir}/mods/{id}" } }
                },
                {
                    "id": "victory-hydra",
                    "name": "VIctory-Hydra",
                    "repos": ["ToLIManl/VIctory-Hydra"],
                    "kinds": { "loose-files": { "dir": "{store}/_files" }, "shvi-plugin": { "dir": "{store}" } }
                }
            ],
            "mods": mods,
        }))
        .unwrap();
        parse(&bytes).unwrap()
    }

    fn entry(id: &str, name: &str, kind: &str) -> Value {
        json!({
            "schema": 1,
            "id": id,
            "name": name,
            "version": "1.0.0",
            "summary": "One line that says what the mod does.",
            "authors": [{ "name": "Someone", "github": "someone" }],
            "license": "MIT",
            "source": "https://github.com/someone/mod",
            "kind": kind,
            "game": { "builds": [{ "version": "1.0.2.1", "pe_timestamp": 1794606036 }] },
            "files": [{ "url": "https://github.com/someone/mod/releases/download/v1/Fast_Cam.dll?x=1", "sha256": "0".repeat(64), "size": 1000 }],
            "images": { "icon": "icon.png" },
            "a_future_field": true,
            "readme": "# Hi"
        })
    }

    #[test]
    fn the_published_empty_catalog_reads() {
        let (runtimes, mods) = cards(&index(vec![]), &[]);
        assert_eq!(runtimes.len(), 2);
        assert_eq!(runtimes[0].name, "VIctory-NVIDIA");
        assert!(mods.is_empty());
    }

    #[test]
    fn a_mod_works_with_every_runtime_that_loads_its_kind() {
        let (_, mods) = cards(&index(vec![entry("a.loose", "Loose", "loose-files")]), &[]);
        assert_eq!(mods[0].runtimes, ["victory-nvidia", "victory-hydra"]);
        assert_eq!(mods[0].delivery, "files");
        assert_eq!(mods[0].size, 1000);
        assert_eq!(
            mods[0].icon.as_deref(),
            Some("https://dazacode.github.io/ViL-mods/mods/a.loose/icon.png")
        );
    }

    #[test]
    fn its_own_runtime_list_narrows_that() {
        let mut e = entry("a.loose", "Loose", "loose-files");
        e["runtimes"] = json!(["victory-hydra", "gone"]);
        let (_, mods) = cards(&index(vec![e]), &[]);
        assert_eq!(mods[0].runtimes, ["victory-hydra"]);
    }

    #[test]
    fn an_entry_that_does_not_read_hides_only_itself() {
        let broken = json!({ "id": "x.y", "kind": 3 });
        let (_, mods) = cards(
            &index(vec![
                entry("b.second", "beta", "victory-dll"),
                broken,
                entry("a.first", "Alpha", "victory-dll"),
            ]),
            &[],
        );
        let names: Vec<_> = mods.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "beta"]);
    }

    #[test]
    fn a_victory_dll_in_the_mods_folder_is_installed() {
        let (_, mods) = cards(
            &index(vec![
                entry("a.cam", "Cam", "victory-dll"),
                entry("a.files", "Files", "loose-files"),
            ]),
            &["fast_cam.dll".to_string()],
        );
        assert!(mods.iter().find(|m| m.id == "a.cam").unwrap().installed);
        assert!(!mods.iter().find(|m| m.id == "a.files").unwrap().installed);
    }

    #[test]
    fn only_https_pages_are_linked() {
        let mut e = entry("a.cam", "Cam", "victory-dll");
        e["source"] = json!("javascript:alert(1)");
        let (_, mods) = cards(&index(vec![e]), &[]);
        assert_eq!(mods[0].source, None);
    }

    #[test]
    fn a_mod_built_from_source_says_so() {
        let mut e = entry("a.src", "Src", "victory-dll");
        e.as_object_mut().unwrap().remove("files");
        e["build_from_source"] = json!({ "repo": "https://github.com/a/b", "commit": "0".repeat(40), "steps": ["cargo build"] });
        let (_, mods) = cards(&index(vec![e]), &[]);
        assert_eq!(mods[0].delivery, "source");
        assert_eq!(mods[0].size, 0);
    }

    #[test]
    fn a_newer_index_asks_for_a_newer_launcher() {
        assert_eq!(parse(br#"{"schema":2,"mods":[]}"#).err(), Some(true));
        assert_eq!(parse(b"<html>").err(), Some(false));
        assert!(parse(br#"{"schema":1}"#).is_ok());
    }

    #[test]
    fn the_status_follows_the_store() {
        assert_eq!(status(true, true, true, false), "ready");
        assert_eq!(status(false, true, false, false), "loading");
        assert_eq!(status(false, false, true, false), "offline");
        assert_eq!(status(false, false, true, true), "newer");
    }

    fn feed(entries: Vec<Value>) -> Feed {
        let bytes = serde_json::to_vec(&json!({
            "schema_version": 1,
            "generated_at": "2026-12-03T00:00:00Z",
            "note": "Slim launcher feed.",
            "entries": entries,
        }))
        .unwrap();
        parse_feed(&bytes).unwrap()
    }

    fn feed_entry(repo: &str, kind: &str, targets: &[&str], trust: &str) -> Value {
        let name = repo.rsplit('/').next().unwrap();
        json!({
            "id": format!("mod-{}", repo.to_lowercase().replace('/', "-")),
            "name": name,
            "summary": "What it does.",
            "kind": kind,
            "category": "tools",
            "targets": targets,
            "status": "verified",
            "license": "MIT",
            "version": "v1.0.0",
            "repo": format!("https://github.com/{repo}"),
            "mirror": null,
            "trust": trust,
            "risk": 10,
            "install": "download-asset",
            "artifacts": [
                { "url": "https://github.com/a/b/releases/download/v1/b.zip", "kind": "archive", "size": 2048, "sha256": null },
                { "url": "https://github.com/a/b/releases/download/v1/b.md", "kind": "document", "size": 10, "sha256": null }
            ],
            "updated": null
        })
    }

    #[test]
    fn the_feed_lists_pc_mods_and_leaves_out_builds_and_consoles() {
        let f = feed(vec![
            feed_entry("someone/Rpf-Tool", "tool", &["pc"], "B"),
            feed_entry("someone/Free-Cam", "menu", &["xbox", "pc-port"], "A"),
            feed_entry("someone/A-Port", "port", &["pc-port"], "A"),
            feed_entry("someone/Its-Launcher", "launcher", &["pc"], "A"),
            feed_entry("someone/Notes", "research", &["pc"], "A"),
            feed_entry("someone/Ps5-Patch", "patch", &["ps5-jailbreak"], "A"),
            feed_entry("someone/Graded-E", "tool", &["pc"], "E"),
            feed_entry("owner/On-The-Builds-Page", "tool", &["pc"], "A"),
        ]);
        let builds = vec!["owner/on-the-builds-page".to_string()];
        let mods = feed_cards(&f, &builds, &[]);
        let names: Vec<_> = mods.iter().map(|m| m.name.as_str()).collect();
        // Best grade first.
        assert_eq!(names, ["Free-Cam", "Rpf-Tool"]);
        let cam = &mods[0];
        assert_eq!(cam.catalog, "feed");
        assert_eq!(cam.grade.as_deref(), Some("A"));
        assert_eq!(
            cam.source.as_deref(),
            Some("https://github.com/someone/Free-Cam")
        );
        assert_eq!(cam.authors[0].name, "someone");
        assert_eq!(cam.delivery, "files");
        assert_eq!(cam.size, 2048);
        assert_eq!(cam.version, "v1.0.0");
        assert_eq!(
            cam.icon.as_deref(),
            Some("https://github.com/someone.png?size=80")
        );
        assert_eq!(cam.thumbnail, None);
    }

    #[test]
    fn only_pictures_on_github_image_hosts_are_shown() {
        let shot = "https://raw.githubusercontent.com/someone/mod/main/docs/shot.png";
        assert_eq!(picture(Some(shot.into())).as_deref(), Some(shot));
        let preview = "https://repository-images.githubusercontent.com/1/abc";
        assert_eq!(picture(Some(preview.into())).as_deref(), Some(preview));
        assert_eq!(picture(Some("https://example.com/a.png".into())), None);
        assert_eq!(
            picture(Some("http://raw.githubusercontent.com/a.png".into())),
            None
        );
        assert_eq!(
            picture(Some(
                "https://raw.githubusercontent.com.evil.example/a.png".into()
            )),
            None
        );
        let mut e = feed_entry("someone/mod", "tool", &["pc"], "A");
        e["thumbnail"] = json!(shot);
        let mods = feed_cards(&feed(vec![e]), &[], &[]);
        assert_eq!(mods[0].thumbnail.as_deref(), Some(shot));
    }

    #[test]
    fn a_feed_mod_on_a_mirror_opens_the_mirror_and_one_in_vil_mods_is_not_listed_twice() {
        let mut mirrored = feed_entry("gone/Tool", "tool", &["pc"], "C");
        mirrored["mirror"] = json!("https://git.example.org/github/gone--Tool");
        mirrored["artifacts"] = json!([]);
        let f = feed(vec![
            mirrored,
            feed_entry("someone/mod", "tool", &["pc"], "A"),
        ]);
        let (_, listed) = cards(&index(vec![entry("a.cam", "Cam", "victory-dll")]), &[]);
        let mods = feed_cards(&f, &[], &listed);
        assert_eq!(mods.len(), 1);
        assert_eq!(
            mods[0].source.as_deref(),
            Some("https://git.example.org/github/gone--Tool")
        );
        assert_eq!(mods[0].delivery, "source");
    }

    #[test]
    fn github_links_and_repo_ids_match() {
        assert_eq!(
            github_key("https://github.com/Owner/Name/").as_deref(),
            Some("owner/name")
        );
        assert_eq!(github_key("Owner/Name").as_deref(), Some("owner/name"));
        assert_eq!(github_key("https://codeberg.org/o/p"), None);
        assert!(parse_feed(br#"{"schema_version":2,"entries":[]}"#).is_none());
    }

    #[test]
    fn a_failed_request_is_retried_sooner() {
        let at = 10_000_000;
        assert_eq!(checked_at(true, at), at);
        assert_eq!(
            at - checked_at(false, at) + RETRY.as_secs(),
            REFRESH.as_secs()
        );
    }
}
