//! Vice Mods VI (vicemods6.com, github.com/figa-0/vicemods6-app): the mod loader the Mods page
//! hands mods to. Its `.vmod` packages (`vicemod.json`, schema 3, github.com/figa-0/vm6-mod)
//! are installed, deployed into the game folder and started by that app; the launcher never
//! deploys or changes them (the app keeps a journal of the files it owns).
//!
//! - Detection ([`detect`]): Windows only, as the app is. Its NSIS setup installs per user into
//!   `%LOCALAPPDATA%\Vice Mods VI` and writes the uninstall key
//!   `Software\Microsoft\Windows\CurrentVersion\Uninstall\Vice Mods VI` (DisplayVersion,
//!   InstallLocation, MainBinaryName, DisplayIcon), and the `vicemods://` scheme under
//!   `Software\Classes\vicemods\shell\open\command`.
//! - The offer ([`install`]): the newest stable Windows setup from the app's public release list
//!   (`api.vicemods6.com/v1/app/releases`, with its size and SHA-256), downloaded from Vice Mods'
//!   own host only, checked, and started once the player agreed in the window. Without an
//!   answer the window opens the download page instead. Nothing of it is hosted by the launcher.
//! - Links ([`link`]): `vicemods://mod/{owner}/{slug}` and
//!   `vicemods://install/{owner}/{slug}[@version]`, built only from parts that pass the app's
//!   own grammar, so a link the app would refuse is never sent. The app asks the player before
//!   it installs anything.
//! - The catalog ([`extend_catalog`]): the app's public catalog (`/v1/mods`, no sign-in), each
//!   mod's latest version read for the mod loaders it needs, shown on the Mods page with the
//!   builds that load it. Read in the background, at most every hour, kept on disk for offline.
//!
//! Adapted from figa-0/vicemods6-app `app/src-tauri/src/deeplink.rs` and
//! `app/src-tauri/src/backend/util.rs` (the link grammar), with the owner's permission.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::mod_catalog::{Author, CatalogView, ModCard, RuntimeCard};

/// The website and its download page (the fallback when the release list gives no setup).
const SITE: &str = "https://vicemods6.com";
pub(crate) const DOWNLOAD_PAGE: &str = "https://vicemods6.com/download";
/// The app's public API: its release list and its catalog.
const API: &str = "https://api.vicemods6.com";
/// The hosts a setup is downloaded from: Vice Mods' own.
const INSTALLER_HOSTS: &[&str] = &["cdn.vicemods6.com", "dl.vicemods6.com"];
/// The largest setup taken (0.2.10's is 14 MB).
const INSTALLER_LIMIT: u64 = 300 * 1024 * 1024;
/// Where the app's pictures are (the window's img-src allows this path only).
const MEDIA: &str = "https://api.vicemods6.com/media/";
/// The product name, which names its folder and its uninstall key.
const PRODUCT: &str = "Vice Mods VI";
/// The program the setup installs in the product's folder.
const PROGRAM: &str = "vm-app.exe";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Vice Mods VI";
const SCHEME_KEY: &str = r"Software\Classes\vicemods\shell\open\command";
/// The release list and the catalog are asked for again at most this often on their own.
const REFRESH: Duration = Duration::from_secs(3600);
/// After a request that got no answer, it is asked for again this much later.
const RETRY: Duration = Duration::from_secs(5 * 60);
/// The largest answer read from the API.
const ANSWER_LIMIT: u64 = 4_000_000;
/// The catalog's pages read at most, and its mods kept at most.
const MAX_PAGES: usize = 10;
const MAX_MODS: usize = 300;

// --- Links ----------------------------------------------------------------------------------

/// `^[a-z0-9][a-z0-9-]{min-1,max-1}$`, the app's handle and slug grammar.
fn is_slugish(s: &str, min: usize, max: usize) -> bool {
    let b = s.as_bytes();
    (min..=max).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// An owner (a user's or an organisation's handle): 2 to 39 characters.
pub(crate) fn is_handle(s: &str) -> bool {
    is_slugish(s, 2, 39)
}

/// A mod's slug: 2 to 63 characters.
pub(crate) fn is_slug(s: &str) -> bool {
    is_slugish(s, 2, 63)
}

/// A semantic version as the app's links take it (`1.2.3`, `1.2.3-beta.1`, `1.2.3+build`):
/// numbers without leading zeros, dot-separated pre-release and build identifiers.
fn is_semver(v: &str) -> bool {
    if v.len() > 64 {
        return false;
    }
    let (rest, build) = match v.split_once('+') {
        Some((rest, build)) => (rest, Some(build)),
        None => (v, None),
    };
    let (core, pre) = match rest.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (rest, None),
    };
    let number = |n: &str| {
        !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && (n == "0" || !n.starts_with('0'))
    };
    let ident =
        |i: &str| !i.is_empty() && i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| number(p))
        && pre.is_none_or(|pre| {
            pre.split('.')
                .all(|i| ident(i) && (!i.bytes().all(|b| b.is_ascii_digit()) || number(i)))
        })
        && build.is_none_or(|build| build.split('.').all(ident))
}

/// `owner/slug`, checked against the app's grammar.
fn reference(r: &str) -> Option<(&str, &str)> {
    let (owner, slug) = r.split_once('/')?;
    (is_handle(owner) && is_slug(slug)).then_some((owner, slug))
}

/// The `vicemods://` link for a mod: `kind` "mod" (its page in the app) or "install" (the app's
/// install dialog, of `version` or the latest). Err for anything the app would refuse.
pub(crate) fn link(kind: &str, mod_ref: &str, version: Option<&str>) -> Result<String, String> {
    let Some((owner, slug)) = reference(mod_ref) else {
        return Err(msg!("{mod_ref} is not a Vice Mods mod."));
    };
    match (kind, version) {
        ("mod", None) => Ok(format!("vicemods://mod/{owner}/{slug}")),
        ("install", None) => Ok(format!("vicemods://install/{owner}/{slug}")),
        ("install", Some(v)) if is_semver(v) => {
            Ok(format!("vicemods://install/{owner}/{slug}@{v}"))
        }
        _ => Err(msg!("{mod_ref} is not a Vice Mods mod.")),
    }
}

// --- Detection ------------------------------------------------------------------------------

/// What the registry says about the app, as read (`detect` fills it on Windows).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Registry {
    pub display_version: Option<String>,
    pub install_location: Option<String>,
    pub main_binary: Option<String>,
    pub display_icon: Option<String>,
    /// The `vicemods://` scheme's open command.
    pub scheme_command: Option<String>,
}

/// The app on this PC.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Detected {
    pub installed: bool,
    pub version: Option<String>,
    pub program: Option<PathBuf>,
    /// The `vicemods://` scheme is registered (links reach the app).
    pub scheme: bool,
}

/// A registry path value without its quotes.
fn unquote(s: &str) -> &str {
    let s = s.trim();
    s.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(s)
}

/// The program of a command line (`"C:\…\Vice Mods VI.exe" "%1"`): its first argument.
fn command_program(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let program = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => command.split(' ').next()?,
    };
    (!program.is_empty()).then(|| PathBuf::from(program))
}

/// The program of a DisplayIcon value (`"C:\…\x.exe"` or `C:\…\x.exe,0`).
fn icon_program(icon: &str) -> Option<PathBuf> {
    let icon = unquote(icon);
    let icon = match icon.rsplit_once(',') {
        Some((path, index)) if index.trim().parse::<i32>().is_ok() => unquote(path),
        _ => icon,
    };
    (!icon.is_empty()).then(|| PathBuf::from(icon))
}

/// A version as shown: digits, letters, dots and dashes, at most 32 characters.
fn clean_version(v: &str) -> Option<String> {
    let v = v.trim();
    (!v.is_empty()
        && v.len() <= 32
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c)))
    .then(|| v.to_owned())
}

/// The app from what the registry says: its program is the uninstall key's (its folder and
/// binary name, else its icon), else the default folder's, else the scheme's; installed when
/// that program is there.
pub(crate) fn from_registry(
    r: &Registry,
    exists: impl Fn(&Path) -> bool,
    local_app_data: Option<&Path>,
) -> Detected {
    let from_key = r
        .install_location
        .as_deref()
        .map(unquote)
        .filter(|dir| !dir.is_empty())
        .zip(r.main_binary.as_deref().map(unquote))
        .filter(|(_, exe)| !exe.is_empty() && !exe.contains(['\\', '/']))
        .map(|(dir, exe)| Path::new(dir).join(exe));
    let candidates = [
        from_key,
        r.display_icon.as_deref().and_then(icon_program),
        // The setup installs `vm-app.exe` (its Cargo binary name) into the product's folder.
        local_app_data.map(|dir| dir.join(PRODUCT).join(PROGRAM)),
        r.scheme_command.as_deref().and_then(command_program),
    ];
    let program = candidates
        .into_iter()
        .flatten()
        .filter(|p| p.is_absolute() || cfg!(not(windows)))
        .find(|p| exists(p));
    Detected {
        installed: program.is_some(),
        version: program
            .as_ref()
            .and(r.display_version.as_deref())
            .and_then(clean_version),
        scheme: r
            .scheme_command
            .as_deref()
            .and_then(command_program)
            .is_some_and(|p| exists(&p)),
        program,
    }
}

/// The app on this PC. Nothing elsewhere: it runs on Windows only. Tests never look.
pub(crate) fn detect() -> Detected {
    if cfg!(test) || !cfg!(windows) {
        return Detected::default();
    }
    let read = |value: Option<&str>| {
        crate::platform::registry_string(false, UNINSTALL_KEY, value)
            .or_else(|| crate::platform::registry_string(true, UNINSTALL_KEY, value))
    };
    let registry = Registry {
        display_version: read(Some("DisplayVersion")),
        install_location: read(Some("InstallLocation")),
        main_binary: read(Some("MainBinaryName")),
        display_icon: read(Some("DisplayIcon")),
        scheme_command: crate::platform::registry_string(false, SCHEME_KEY, None)
            .or_else(|| crate::platform::registry_string(true, SCHEME_KEY, None)),
    };
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    from_registry(&registry, |p| p.is_file(), local.as_deref())
}

// --- The offer ------------------------------------------------------------------------------

/// The setup offered: the newest stable Windows one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Offer {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Deserialize)]
struct ReleaseWire {
    version: String,
    #[serde(default)]
    channel: String,
    #[serde(default)]
    artifacts: Vec<ArtifactWire>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArtifactWire {
    #[serde(default)]
    target: String,
    #[serde(default)]
    arch: String,
    #[serde(default)]
    bundle: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    size_bytes: u64,
    #[serde(default)]
    sha256: String,
}

/// An https link on one of Vice Mods' download hosts.
fn installer_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    INSTALLER_HOSTS.contains(&host)
        && url.len() <= 1024
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn version_key(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

/// The offer from the app's release list (`/v1/app/releases`): the highest stable version with
/// an NSIS setup for 64-bit Windows on Vice Mods' own host, with a size and a SHA-256.
pub(crate) fn parse_releases(bytes: &[u8]) -> Option<Offer> {
    let releases: Vec<Value> = serde_json::from_slice(bytes).ok()?;
    releases
        .into_iter()
        .filter_map(|v| serde_json::from_value::<ReleaseWire>(v).ok())
        .filter(|r| r.channel == "stable" && is_semver(&r.version))
        .filter_map(|r| {
            let a = r.artifacts.into_iter().find(|a| {
                a.target == "windows"
                    && a.arch == "x86_64"
                    && a.bundle == "nsis"
                    && installer_url(&a.url)
                    && a.size_bytes > 0
                    && a.size_bytes <= INSTALLER_LIMIT
                    && a.sha256.len() == 64
                    && a.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            })?;
            Some(Offer {
                version: r.version,
                url: a.url,
                size: a.size_bytes,
                sha256: a.sha256.to_ascii_lowercase(),
            })
        })
        .max_by_key(|o| version_key(&o.version))
}

/// The setup's state, for the window.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Install {
    Idle,
    Downloading {
        got: u64,
        total: u64,
    },
    /// The setup was started: the player finishes it in its own window.
    Started,
    Failed {
        error: String,
    },
}

#[derive(Default)]
struct OfferStore {
    offer: Option<Offer>,
    checked: u64,
    fetching: bool,
}

fn offer_store() -> &'static Mutex<OfferStore> {
    static STORE: OnceLock<Mutex<OfferStore>> = OnceLock::new();
    STORE.get_or_init(Default::default)
}

fn install_state() -> &'static Mutex<Install> {
    static STATE: OnceLock<Mutex<Install>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(Install::Idle))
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

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent(crate::brand::USER_AGENT)
        .build()
}

/// A GET on the API, its body at most `ANSWER_LIMIT` long. Ureq takes the proxy from the
/// environment (proxy.rs), like the project list.
fn get(path: &str) -> Option<Vec<u8>> {
    let response = agent().get(&format!("{API}{path}")).call().ok()?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(ANSWER_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= ANSWER_LIMIT).then_some(bytes)
}

/// The offer known now; asks for the release list in the background when it is older than an
/// hour (or with `refresh`) and the app is not installed. Windows only.
fn offer(refresh: bool, installed: bool, changed: impl Fn() + Send + 'static) -> Option<Offer> {
    let mut s = offer_store().lock().unwrap();
    let stale = now().saturating_sub(s.checked) >= REFRESH.as_secs();
    if (stale || refresh) && !installed && !s.fetching && cfg!(windows) && !cfg!(test) {
        s.fetching = true;
        std::thread::spawn(move || {
            let offer = get("/v1/app/releases").and_then(|bytes| parse_releases(&bytes));
            let mut s = offer_store().lock().unwrap();
            s.fetching = false;
            s.checked = checked_at(offer.is_some(), now());
            if offer.is_some() {
                s.offer = offer;
            }
            drop(s);
            changed();
        });
    }
    s.offer.clone()
}

/// A file name for the setup: `Vice-Mods-VI-<version>-setup.exe`.
fn setup_name(version: &str) -> String {
    let version: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || ".-".contains(*c))
        .take(32)
        .collect();
    format!("Vice-Mods-VI-{version}-setup.exe")
}

/// Downloads the offered setup into `dir`, checks its size and SHA-256, and starts it. In the
/// background: the window follows `Install` through the view. The player agreed first in the
/// window. Windows only.
pub(crate) fn install(dir: &Path, changed: impl Fn() + Send + 'static) -> Result<(), String> {
    if !cfg!(windows) {
        return Err(msg_str!("Vice Mods VI runs on Windows only.").into());
    }
    let offer = offer_store().lock().unwrap().offer.clone().ok_or(msg_str!(
        "The Vice Mods VI setup is not known yet. Open its download page instead."
    ))?;
    {
        let mut state = install_state().lock().unwrap();
        if matches!(*state, Install::Downloading { .. }) {
            return Ok(());
        }
        *state = Install::Downloading {
            got: 0,
            total: offer.size,
        };
    }
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        let result = download(&offer, &dir, &changed).and_then(|setup| start(&setup));
        *install_state().lock().unwrap() = match result {
            Ok(()) => Install::Started,
            Err(error) => Install::Failed { error },
        };
        changed();
    });
    Ok(())
}

/// The setup in `dir`, downloaded now and checked: its size and SHA-256 are the release list's.
fn download(offer: &Offer, dir: &Path, changed: &dyn Fn()) -> Result<PathBuf, String> {
    let failed = |error: String| msg!("Could not download the Vice Mods VI setup: {error}");
    std::fs::create_dir_all(dir).map_err(|e| failed(e.to_string()))?;
    let path = dir.join(setup_name(&offer.version));
    let part = path.with_extension("part");
    let response = agent()
        .get(&offer.url)
        .call()
        .map_err(|e| failed(e.to_string()))?;
    let mut reader = response.into_reader().take(offer.size + 1);
    let mut file = std::fs::File::create(&part).map_err(|e| failed(e.to_string()))?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 16];
    let mut got = 0u64;
    let mut shown = 0u64;
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                return Err(failed(e.to_string()));
            }
        };
        digest.update(&buffer[..read]);
        if let Err(e) = file.write_all(&buffer[..read]) {
            let _ = std::fs::remove_file(&part);
            return Err(failed(e.to_string()));
        }
        got += read as u64;
        if got - shown >= 512 * 1024 {
            shown = got;
            *install_state().lock().unwrap() = Install::Downloading {
                got,
                total: offer.size,
            };
            changed();
        }
    }
    drop(file);
    let hex: String = digest
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if got != offer.size || hex != offer.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(msg_str!(
            "The downloaded Vice Mods VI setup does not match its published SHA-256 checksum, so it was not started."
        )
        .into());
    }
    let _ = std::fs::remove_file(&path);
    std::fs::rename(&part, &path).map_err(|e| failed(e.to_string()))?;
    Ok(path)
}

/// Starts a program apart from the launcher; one that asks for administrator rights through
/// the shell, which asks the player.
fn start(program: &Path) -> Result<(), String> {
    match std::process::Command::new(program).spawn() {
        Ok(_) => Ok(()),
        Err(error) if crate::platform::needs_elevation(&error) => {
            crate::platform::open_url(&program.display().to_string())
        }
        Err(error) => {
            let program = program.display();
            Err(msg!("Could not start {program}: {error}"))
        }
    }
}

/// Opens the app.
pub(crate) fn open_app() -> Result<(), String> {
    match detect().program {
        Some(program) => start(&program),
        None => Err(msg_str!("Vice Mods VI is not installed on this PC.").into()),
    }
}

/// Opens a mod's page or install dialog in the app (see [`link`]).
pub(crate) fn open_link(kind: &str, mod_ref: &str, version: Option<&str>) -> Result<(), String> {
    let link = link(kind, mod_ref, version)?;
    if !detect().scheme {
        return Err(msg_str!("Vice Mods VI is not installed on this PC.").into());
    }
    crate::platform::open_url(&link)
}

// --- The Mods page's row --------------------------------------------------------------------

/// The Vice Mods row at the top of the Mods page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct View {
    /// The app runs on this system (Windows).
    pub available: bool,
    pub installed: bool,
    pub version: Option<String>,
    /// The setup offered, when the release list answered: its version and size.
    pub offer: Option<OfferView>,
    pub install: Install,
    pub download_page: &'static str,
    /// Where the player stands with the app (the status file, vicemods_bridge.rs); a build's
    /// own step (Not linked) is in `builds`.
    pub state: crate::vicemods_bridge::Step,
    /// The installed builds, with their presets.
    pub builds: Vec<crate::vicemods_bridge::BuildView>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct OfferView {
    pub version: String,
    pub size: u64,
}

/// One project of the Builds page, for the loaders' "works with" and the larp builds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Build {
    pub name: String,
    /// `owner/name`.
    pub repo: String,
    /// Its program, when installed.
    pub program: Option<PathBuf>,
}

/// The row. Asks for the release list in the background (see [`offer`]).
pub(crate) fn view(
    refresh: bool,
    builds: Vec<crate::vicemods_bridge::BuildView>,
    status: Option<&crate::vicemods_status::Status>,
    changed: impl Fn() + Send + 'static,
) -> View {
    use crate::vicemods_bridge::Step;
    let detected = detect();
    let state = match (detected.installed, status) {
        (false, _) => Step::Missing,
        (true, None) => Step::Unknown,
        (true, Some(s)) if !s.signed_in() || !s.tester => Step::SignedOut,
        _ => Step::Ready,
    };
    let offer = offer(refresh, detected.installed, changed);
    let install = install_state().lock().unwrap().clone();
    View {
        available: cfg!(windows),
        installed: detected.installed,
        version: detected.version,
        offer: offer.map(|o| OfferView {
            version: o.version,
            size: o.size,
        }),
        install,
        download_page: DOWNLOAD_PAGE,
        state,
        builds,
    }
}

// --- The catalog ----------------------------------------------------------------------------

/// A mod loader in the app's catalog, and the builds it starts.
struct Loader {
    /// Its runtime id on the Mods page.
    id: &'static str,
    name: &'static str,
    /// What it provides (`launcher:<capability>`); every one also provides `vm6-native-v1`.
    capability: &'static str,
    /// The programs it starts, without `.exe` (its `launch.program.fileNames`).
    programs: &'static [&'static str],
    /// A word in the repo's name of a build of it.
    repo_word: &'static str,
}

/// The loaders of vm6-mod's `mod-loaders/` the launcher's builds can use.
const LOADERS: &[Loader] = &[
    Loader {
        id: "vicemods-larp",
        name: "larp",
        capability: "cnf-larp",
        programs: &["larp", "larp-nerr"],
        repo_word: "larp",
    },
    Loader {
        id: "vicemods-darner",
        name: "Darner",
        capability: "darner",
        programs: &["darner"],
        repo_word: "darner",
    },
    Loader {
        id: "vicemods-revictory",
        name: "ReVIctory",
        capability: "revictory",
        programs: &[],
        repo_word: "revictory",
    },
];

/// What any of the loaders provides.
const NATIVE: &str = "vm6-native-v1";

fn stem_is(program: &Path, stem: &str) -> bool {
    program
        .file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case(stem))
}

fn loads(loader: &Loader, build: &Build) -> bool {
    let by_program = build
        .program
        .as_deref()
        .is_some_and(|p| loader.programs.iter().any(|stem| stem_is(p, stem)));
    let name = build
        .repo
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    by_program || name.contains(loader.repo_word)
}

/// One mod of the app's catalog, as kept on disk.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct VmMod {
    /// `owner/slug`: the package's id, which the links take.
    pub id: String,
    /// `owner/slug` of its page on the website.
    pub page: String,
    pub name: String,
    pub summary: String,
    pub kind: String,
    pub categories: Vec<String>,
    pub tags: Vec<String>,
    pub author: String,
    pub version: String,
    pub size: u64,
    pub thumbnail: Option<String>,
    /// The loaders' capabilities it needs (`vm6-native-v1`, `cnf-larp`, …).
    pub loaders: Vec<String>,
    /// Other mods it needs, `owner/slug`.
    pub requires: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Cached {
    schema: u32,
    mods: Vec<VmMod>,
}

#[derive(Deserialize)]
struct PageWire {
    #[serde(default)]
    items: Vec<Value>,
    #[serde(default, rename = "nextCursor")]
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
struct RefWire {
    owner: String,
    slug: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemWire {
    #[serde(rename = "ref")]
    reference: RefWire,
    #[serde(default)]
    page: Option<RefWire>,
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    thumbnail: Option<PictureWire>,
    #[serde(default)]
    author: Option<AuthorWire>,
    #[serde(default)]
    latest_version: Option<VersionWire>,
    #[serde(default)]
    nsfw: bool,
}

#[derive(Deserialize)]
struct PictureWire {
    url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthorWire {
    #[serde(default)]
    handle: String,
    #[serde(default)]
    display_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionWire {
    id: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    size_bytes: u64,
}

#[derive(Deserialize)]
struct VersionDetailWire {
    #[serde(default)]
    dependencies: Vec<DependencyWire>,
}

#[derive(Deserialize)]
struct DependencyWire {
    #[serde(rename = "ref")]
    reference: String,
    #[serde(default)]
    relation: String,
}

/// One page of the catalog: its mods with their latest version's id, and the next page's cursor.
type Page = (Vec<(VmMod, String)>, Option<String>);

/// The catalog's mods of one page, with the id of each one's latest version. Loaders and their
/// support package are left out: the app sets those up itself for the build the player picks.
pub(crate) fn parse_page(bytes: &[u8]) -> Option<Page> {
    let page: PageWire = serde_json::from_slice(bytes).ok()?;
    let mods = page
        .items
        .into_iter()
        .filter_map(|v| serde_json::from_value::<ItemWire>(v).ok())
        .filter(|i| !i.nsfw && i.kind != "launcher" && !i.tags.iter().any(|t| t == "mod-loader"))
        .filter(|i| is_handle(&i.reference.owner) && is_slug(&i.reference.slug))
        .filter(|i| !i.name.trim().is_empty())
        .filter_map(|i| {
            let latest = i.latest_version?;
            let id = format!("{}/{}", i.reference.owner, i.reference.slug);
            let page = i
                .page
                .filter(|p| is_handle(&p.owner) && is_slug(&p.slug))
                .map_or_else(|| id.clone(), |p| format!("{}/{}", p.owner, p.slug));
            let author = i
                .author
                .map(|a| {
                    a.display_name
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or(a.handle)
                })
                .unwrap_or_default();
            Some((
                VmMod {
                    id,
                    page,
                    name: i.name,
                    summary: i.summary,
                    kind: i.kind,
                    categories: i.categories,
                    tags: i.tags,
                    author,
                    version: if is_semver(&latest.version) {
                        latest.version
                    } else {
                        String::new()
                    },
                    size: latest.size_bytes,
                    thumbnail: i.thumbnail.map(|t| t.url).filter(|u| {
                        u.starts_with(MEDIA) && !u.contains(['"', '\'', '<', '>', ' '])
                    }),
                    loaders: Vec::new(),
                    requires: Vec::new(),
                },
                latest.id,
            ))
        })
        .collect();
    Some((mods, page.next_cursor.filter(|c| !c.is_empty())))
}

/// A version's needs: the loaders' capabilities (`launcher:<capability>`) and the other mods
/// it requires (`owner/slug`).
pub(crate) fn parse_version(bytes: &[u8]) -> Option<(Vec<String>, Vec<String>)> {
    let detail: VersionDetailWire = serde_json::from_slice(bytes).ok()?;
    let mut loaders = Vec::new();
    let mut requires = Vec::new();
    for d in detail.dependencies {
        if !d.relation.is_empty() && d.relation != "required" {
            continue;
        }
        if let Some(capability) = d.reference.strip_prefix("launcher:") {
            loaders.push(capability.to_owned());
        } else if reference(&d.reference).is_some() {
            requires.push(d.reference);
        }
    }
    Some((loaders, requires))
}

/// An id the API takes in a path: letters and digits.
fn is_id(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Reads the whole catalog: its pages, then each mod's latest version. None when the first
/// page did not come.
fn fetch_catalog() -> Option<Vec<VmMod>> {
    let mut found: Vec<(VmMod, String)> = Vec::new();
    let mut path = "/v1/mods?page=1".to_owned();
    for _ in 0..MAX_PAGES {
        let (mods, next) = parse_page(&get(&path)?)?;
        found.extend(mods);
        match next {
            Some(cursor) if found.len() < MAX_MODS => {
                let cursor: String =
                    url::form_urlencoded::byte_serialize(cursor.as_bytes()).collect();
                path = format!("/v1/mods?cursor={cursor}");
            }
            _ => break,
        }
    }
    found.truncate(MAX_MODS);
    Some(
        found
            .into_iter()
            .map(|(mut m, version)| {
                if let Some((loaders, requires)) = is_id(&version)
                    .then(|| get(&format!("/v1/versions/{version}")))
                    .flatten()
                    .and_then(|bytes| parse_version(&bytes))
                {
                    m.loaders = loaders;
                    m.requires = requires;
                }
                m
            })
            .collect(),
    )
}

#[derive(Default)]
struct CatalogStore {
    loaded: bool,
    mods: Option<Arc<Vec<VmMod>>>,
    checked: u64,
    fetching: bool,
    failed: bool,
}

fn catalog_store() -> &'static Mutex<CatalogStore> {
    static STORE: OnceLock<Mutex<CatalogStore>> = OnceLock::new();
    STORE.get_or_init(Default::default)
}

const CACHE: &str = "vicemods.json";
const CACHE_SCHEMA: u32 = 1;

#[derive(Default, Serialize, Deserialize)]
struct CacheMeta {
    checked: u64,
}

/// A card's kind from the mod's first category, in the Mods page's own kinds.
fn kind_of(m: &VmMod) -> String {
    let kind = m.categories.iter().find_map(|c| match c.as_str() {
        "vehicles" => Some("vehicle"),
        "weapons" => Some("weapon"),
        "characters" => Some("character"),
        "visuals" => Some("graphics"),
        "audio" => Some("audio"),
        "world" | "environment" => Some("map"),
        "gameplay" => Some("menu"),
        "scripts" => Some("framework"),
        "ui" | "tools" => Some("utility"),
        _ => None,
    });
    kind.unwrap_or("utility").to_owned()
}

/// The card of one of the app's mods.
pub(crate) fn card(m: &VmMod) -> ModCard {
    let runtimes = LOADERS
        .iter()
        .filter(|l| m.loaders.iter().any(|c| c == NATIVE || c == l.capability))
        .map(|l| l.id.to_owned())
        .collect();
    ModCard {
        id: format!("vicemods:{}", m.id),
        name: m.name.clone(),
        version: m.version.clone(),
        summary: m.summary.clone(),
        authors: (!m.author.is_empty())
            .then(|| Author {
                name: m.author.clone(),
                github: None,
            })
            .into_iter()
            .collect(),
        license: None,
        source: Some(format!("{SITE}/mods/{}", m.page)),
        tags: m.tags.clone(),
        kind: kind_of(m),
        language: None,
        runtimes,
        requires: m.requires.iter().map(|r| format!("vicemods:{r}")).collect(),
        delivery: "files",
        size: m.size,
        icon: None,
        translations: Default::default(),
        installed: false,
        catalog: "vicemods",
        grade: None,
        thumbnail: m.thumbnail.clone(),
        vicemods: Some(m.id.clone()),
    }
}

/// The loaders as the page's runtimes, with the builds of each among `builds`.
pub(crate) fn runtimes(builds: &[Build]) -> Vec<RuntimeCard> {
    LOADERS
        .iter()
        .map(|l| RuntimeCard {
            id: l.id.to_owned(),
            name: l.name.to_owned(),
            repos: builds
                .iter()
                .filter(|b| loads(l, b))
                .map(|b| b.repo.clone())
                .collect(),
        })
        .collect()
}

/// Adds the app's catalog to the Mods page: its loaders to the runtimes, its mods after
/// ViL-mods' and before the feed's. Reads the cached copy from `dir` the first time; asks for a
/// newer one in the background when it is older than an hour, or at once with `refresh`, and
/// calls `changed` when it came.
pub(crate) fn extend_catalog(
    view: &mut CatalogView,
    dir: &Path,
    refresh: bool,
    builds: &[Build],
    changed: impl Fn() + Send + 'static,
) {
    let mut s = catalog_store().lock().unwrap();
    if !s.loaded {
        s.loaded = true;
        s.mods = std::fs::read(dir.join(CACHE))
            .ok()
            .and_then(|b| serde_json::from_slice::<Cached>(&b).ok())
            .filter(|c| c.schema == CACHE_SCHEMA)
            .map(|c| Arc::new(c.mods));
        if let Some(meta) = std::fs::read(dir.join("vicemods.meta.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<CacheMeta>(&b).ok())
        {
            s.checked = meta.checked;
        }
    }
    let stale = now().saturating_sub(s.checked) >= REFRESH.as_secs();
    if (stale || refresh) && !s.fetching && !cfg!(test) {
        s.fetching = true;
        let dir = dir.to_path_buf();
        std::thread::spawn(move || {
            let mods = fetch_catalog();
            let mut s = catalog_store().lock().unwrap();
            s.fetching = false;
            s.failed = mods.is_none();
            s.checked = checked_at(mods.is_some(), now());
            let _ = std::fs::create_dir_all(&dir);
            if let Some(mods) = mods {
                let cached = Cached {
                    schema: CACHE_SCHEMA,
                    mods,
                };
                let _ = std::fs::write(
                    dir.join(CACHE),
                    serde_json::to_vec(&cached).unwrap_or_default(),
                );
                s.mods = Some(Arc::new(cached.mods));
            }
            let meta = CacheMeta { checked: s.checked };
            let _ = std::fs::write(
                dir.join("vicemods.meta.json"),
                serde_json::to_vec(&meta).unwrap_or_default(),
            );
            drop(s);
            changed();
        });
    }
    merge(
        view,
        s.mods.as_deref().map(Vec::as_slice),
        s.fetching,
        s.failed,
        builds,
    );
}

/// Puts the app's mods (`mods`, None when there is no copy yet) into `view`.
fn merge(
    view: &mut CatalogView,
    mods: Option<&[VmMod]>,
    fetching: bool,
    failed: bool,
    builds: &[Build],
) {
    view.runtimes.extend(runtimes(builds));
    view.fetching |= fetching;
    if let Some(mods) = mods {
        let mut cards: Vec<ModCard> = mods.iter().map(card).collect();
        cards.sort_by_key(|c| c.name.to_lowercase());
        let at = view
            .mods
            .iter()
            .position(|m| m.catalog == "feed")
            .unwrap_or(view.mods.len());
        view.mods.splice(at..at, cards);
        if view.status != "ready" && !mods.is_empty() {
            view.status = "ready";
        }
    } else if view.status == "offline" && fetching {
        view.status = "loading";
    }
    view.failed |= failed && mods.is_none();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn links_follow_the_apps_grammar() {
        assert_eq!(
            link("mod", "vicemods/speedometer", None).unwrap(),
            "vicemods://mod/vicemods/speedometer"
        );
        assert_eq!(
            link("install", "vicemods/speedometer", None).unwrap(),
            "vicemods://install/vicemods/speedometer"
        );
        assert_eq!(
            link("install", "garage-vi/expanded-vehicle-pack", Some("1.8.0")).unwrap(),
            "vicemods://install/garage-vi/expanded-vehicle-pack@1.8.0"
        );
        assert_eq!(
            link("install", "ab/cd", Some("1.2.0-beta.1+build.5")).unwrap(),
            "vicemods://install/ab/cd@1.2.0-beta.1+build.5"
        );
        // Every link the app would refuse is refused here.
        for (kind, r, v) in [
            ("mod", "Vicemods/speedometer", None),
            ("mod", "a/speedometer", None),
            ("mod", "vicemods/-x", None),
            ("mod", "vicemods/speed_o", None),
            ("mod", "vicemods/speed/o", None),
            ("mod", "vicemods", None),
            ("mod", "vicemods/x?src=web", None),
            ("mod", "../x/y", None),
            ("mod", "ab/cd", Some("1.0.0")),
            ("install", "ab/cd", Some("1.0")),
            ("install", "ab/cd", Some("01.0.0")),
            ("install", "ab/cd", Some("1.0.0-01")),
            ("install", "ab/cd", Some("1.0.0 x")),
            ("install", "ab/cd", Some("1.0.0&x=1")),
            ("studio", "ab/cd", None),
        ] {
            assert!(link(kind, r, v).is_err(), "{kind} {r} {v:?}");
        }
        assert!(link("mod", &format!("ab/{}", "c".repeat(63)), None).is_ok());
        assert!(link("mod", &format!("ab/{}", "c".repeat(64)), None).is_err());
        assert!(link("mod", &format!("{}/cd", "a".repeat(40)), None).is_err());
    }

    #[test]
    fn finds_the_app_from_the_registry() {
        let exe =
            |p: &Path| p == Path::new(r"C:\Users\p\AppData\Local\Vice Mods VI\Vice Mods VI.exe");
        let local = PathBuf::from(r"C:\Users\p\AppData\Local");
        // The setup's own key: folder (quoted) and binary name.
        let key = Registry {
            display_version: Some("0.2.10".into()),
            install_location: Some(r#""C:\Users\p\AppData\Local\Vice Mods VI""#.into()),
            main_binary: Some("Vice Mods VI.exe".into()),
            display_icon: Some(
                r#""C:\Users\p\AppData\Local\Vice Mods VI\Vice Mods VI.exe""#.into(),
            ),
            scheme_command: Some(
                r#""C:\Users\p\AppData\Local\Vice Mods VI\Vice Mods VI.exe" "%1""#.into(),
            ),
        };
        if cfg!(windows) {
            let found = from_registry(&key, exe, None);
            assert!(found.installed && found.scheme);
            assert_eq!(found.version.as_deref(), Some("0.2.10"));
            assert_eq!(
                found.program.as_deref(),
                Some(Path::new(
                    r"C:\Users\p\AppData\Local\Vice Mods VI\Vice Mods VI.exe"
                ))
            );
            // Only the icon, with an index.
            let icon = Registry {
                display_icon: Some(
                    r"C:\Users\p\AppData\Local\Vice Mods VI\Vice Mods VI.exe,0".into(),
                ),
                ..Default::default()
            };
            assert!(from_registry(&icon, exe, None).installed);
            // No key at all: the default folder's vm-app.exe.
            let vm_app =
                |p: &Path| p == Path::new(r"C:\Users\p\AppData\Local\Vice Mods VI\vm-app.exe");
            let found = from_registry(&Registry::default(), vm_app, Some(&local));
            assert!(found.installed && !found.scheme && found.version.is_none());
            assert!(!from_registry(&Registry::default(), exe, Some(&local)).installed);
        }
        // A key whose program is gone: not installed, and no version shown.
        let gone = from_registry(&key, |_| false, Some(&local));
        assert_eq!(gone, Detected::default());
        // Nothing: not installed.
        assert_eq!(
            from_registry(&Registry::default(), |_| false, None),
            Detected::default()
        );
    }

    #[test]
    fn reads_commands_and_icons() {
        assert_eq!(
            command_program(r#""C:\A B\x.exe" "%1""#),
            Some(PathBuf::from(r"C:\A B\x.exe"))
        );
        assert_eq!(
            command_program(r#"C:\x.exe "%1""#),
            Some(PathBuf::from(r"C:\x.exe"))
        );
        assert_eq!(command_program("  "), None);
        assert_eq!(
            icon_program(r#""C:\A B\x.exe",0"#),
            Some(PathBuf::from(r"C:\A B\x.exe"))
        );
        assert_eq!(
            icon_program(r"C:\A, B\x.exe"),
            Some(PathBuf::from(r"C:\A, B\x.exe"))
        );
        assert_eq!(clean_version(" 0.2.10 "), Some("0.2.10".into()));
        assert_eq!(clean_version("0.2.10 <b>"), None);
    }

    #[test]
    fn offers_the_newest_stable_windows_setup() {
        let artifact = |url: &str, sha: &str| json!({ "target": "windows", "arch": "x86_64", "bundle": "nsis", "url": url, "sizeBytes": 14059896, "sha256": sha });
        let sha = "c2a614782d035123e35cac91a4889860d42114b988f59a21e3b52bd4532618bb";
        let bytes = serde_json::to_vec(&json!([
            { "version": "0.2.9", "channel": "stable", "artifacts": [artifact("https://cdn.vicemods6.com/app/stable/0.2.9/s.exe", sha)] },
            { "version": "0.2.10", "channel": "stable", "notesMd": "x", "artifacts": [
                { "target": "macos", "arch": "aarch64", "bundle": "dmg", "url": "https://cdn.vicemods6.com/a.dmg", "sizeBytes": 1, "sha256": sha },
                artifact("https://cdn.vicemods6.com/app/stable/0.2.10/Vice%20Mods%20VI_0.2.10_x64-setup.exe", &sha.to_uppercase())
            ] },
            { "version": "0.3.0", "channel": "beta", "artifacts": [artifact("https://cdn.vicemods6.com/b.exe", sha)] },
            { "version": "0.4.0", "channel": "stable", "artifacts": [artifact("https://example.com/evil.exe", sha)] },
            { "version": "0.5.0", "channel": "stable", "artifacts": [artifact("https://cdn.vicemods6.com/short.exe", "abc")] },
            { "version": "x", "channel": "stable" }
        ]))
        .unwrap();
        let offer = parse_releases(&bytes).unwrap();
        assert_eq!(offer.version, "0.2.10");
        assert_eq!(offer.size, 14059896);
        assert_eq!(offer.sha256, sha);
        assert!(offer.url.ends_with("0.2.10_x64-setup.exe"));
        assert_eq!(parse_releases(b"{}"), None);
        assert_eq!(parse_releases(b"[]"), None);
        assert!(!installer_url("https://cdn.vicemods6.com.evil.com/x.exe"));
        assert!(!installer_url("http://cdn.vicemods6.com/x.exe"));
        assert!(installer_url("https://dl.vicemods6.com/app/x.exe"));
        assert_eq!(setup_name("0.2.10"), "Vice-Mods-VI-0.2.10-setup.exe");
        assert_eq!(setup_name(r"..\..\x"), "Vice-Mods-VI-....x-setup.exe");
    }

    fn page() -> Vec<u8> {
        serde_json::to_vec(&json!({
            "items": [
                { "ref": { "owner": "vicemods", "slug": "cnf-larp" }, "name": "LARP Mod Loader by CNF", "kind": "launcher", "tags": ["mod-loader"], "latestVersion": { "id": "01A", "version": "3.1.1" } },
                { "ref": { "owner": "vicemods", "slug": "vm6-loader-support" }, "name": "VM6 Loader Support", "kind": "plugin", "tags": ["mod-loader", "native"], "latestVersion": { "id": "01B", "version": "2.2.0" } },
                { "ref": { "owner": "vicemods", "slug": "speedometer" }, "page": { "owner": "maksim-mods", "slug": "speedometer" },
                  "name": "Speedometer", "summary": "A round dial.", "kind": "plugin", "categories": ["ui", "vehicles"], "tags": ["hud"],
                  "thumbnail": { "url": "https://api.vicemods6.com/media/media/01M/01N.png" },
                  "author": { "handle": "maksim-mods", "displayName": "Mikhail" },
                  "latestVersion": { "id": "01M94A21M4K28FA2X02M1Q0CCD", "version": "0.1.0", "sizeBytes": 262219 }, "nsfw": false },
                { "ref": { "owner": "vicemods", "slug": "larp-fpv" }, "name": "LARP FPV", "kind": "plugin", "categories": ["gameplay"],
                  "thumbnail": { "url": "https://evil.example/x.png" }, "author": { "handle": "pilot", "displayName": null },
                  "latestVersion": { "id": "01C", "version": "0.1.0" } },
                { "ref": { "owner": "x", "slug": "bad" }, "name": "Bad owner", "kind": "plugin", "latestVersion": { "id": "01D", "version": "1.0.0" } },
                { "ref": { "owner": "ab", "slug": "nsfw" }, "name": "Hidden", "kind": "plugin", "nsfw": true, "latestVersion": { "id": "01E", "version": "1.0.0" } },
                { "ref": { "owner": "ab", "slug": "no-version" }, "name": "No version", "kind": "plugin" },
                { "unexpected": true }
            ],
            "nextCursor": null, "total": 8, "facets": {}
        }))
        .unwrap()
    }

    #[test]
    fn reads_the_catalog_and_its_needs() {
        let (mods, next) = parse_page(&page()).unwrap();
        assert_eq!(next, None);
        let ids: Vec<_> = mods
            .iter()
            .map(|(m, v)| (m.id.as_str(), v.as_str()))
            .collect();
        assert_eq!(
            ids,
            [
                ("vicemods/speedometer", "01M94A21M4K28FA2X02M1Q0CCD"),
                ("vicemods/larp-fpv", "01C")
            ]
        );
        let speed = &mods[0].0;
        assert_eq!(speed.page, "maksim-mods/speedometer");
        assert_eq!(speed.author, "Mikhail");
        assert_eq!(speed.size, 262219);
        assert_eq!(
            speed.thumbnail.as_deref(),
            Some("https://api.vicemods6.com/media/media/01M/01N.png")
        );
        assert_eq!(mods[1].0.author, "pilot");
        assert_eq!(mods[1].0.thumbnail, None);

        let version = serde_json::to_vec(&json!({
            "dependencies": [
                { "ref": "launcher:vm6-native-v1", "range": "*", "relation": "required" },
                { "ref": "vicemods/mod-menu", "range": "^0.4.0", "relation": "required" },
                { "ref": "vicemods/optional-thing", "relation": "optional" },
                { "ref": "not a ref", "relation": "required" }
            ]
        }))
        .unwrap();
        let (loaders, requires) = parse_version(&version).unwrap();
        assert_eq!(loaders, ["vm6-native-v1"]);
        assert_eq!(requires, ["vicemods/mod-menu"]);
        assert!(is_id("01M94A21M4K28FA2X02M1Q0CCD"));
        assert!(!is_id("../me"));
    }

    fn builds() -> Vec<Build> {
        vec![
            Build {
                name: "CNF".into(),
                repo: "larpcity/larp".into(),
                program: Some(PathBuf::from("/w/target/x/release/larp.exe")),
            },
            Build {
                name: "Renamed".into(),
                repo: "someone/cnf-build".into(),
                program: Some(PathBuf::from("/w/target/y/larp.exe")),
            },
            Build {
                name: "Darner".into(),
                repo: "AutumnSoftwares/darner".into(),
                program: None,
            },
            Build {
                name: "VIctory".into(),
                repo: "trustno1-coder/VIctory-NVIDIA".into(),
                program: Some(PathBuf::from("/w/victory.exe")),
            },
        ]
    }

    #[test]
    fn cards_name_the_builds_whose_loader_loads_them() {
        let runtimes = runtimes(&builds());
        assert_eq!(runtimes[0].id, "vicemods-larp");
        assert_eq!(runtimes[0].repos, ["larpcity/larp", "someone/cnf-build"]);
        assert_eq!(runtimes[1].repos, ["AutumnSoftwares/darner"]);
        assert!(runtimes[2].repos.is_empty());

        let native = VmMod {
            id: "vicemods/speedometer".into(),
            page: "maksim-mods/speedometer".into(),
            name: "Speedometer".into(),
            categories: vec!["ui".into()],
            loaders: vec!["vm6-native-v1".into()],
            requires: vec!["vicemods/mod-menu".into()],
            ..Default::default()
        };
        let c = card(&native);
        assert_eq!(c.id, "vicemods:vicemods/speedometer");
        assert_eq!(c.catalog, "vicemods");
        assert_eq!(c.vicemods.as_deref(), Some("vicemods/speedometer"));
        assert_eq!(
            c.source.as_deref(),
            Some("https://vicemods6.com/mods/maksim-mods/speedometer")
        );
        assert_eq!(
            c.runtimes,
            ["vicemods-larp", "vicemods-darner", "vicemods-revictory"]
        );
        assert_eq!(c.requires, ["vicemods:vicemods/mod-menu"]);
        assert_eq!(c.kind, "utility");
        let larp_only = VmMod {
            loaders: vec!["cnf-larp".into()],
            categories: vec!["vehicles".into()],
            ..native.clone()
        };
        let c = card(&larp_only);
        assert_eq!(c.runtimes, ["vicemods-larp"]);
        assert_eq!(c.kind, "vehicle");
    }

    #[test]
    fn the_app_s_mods_go_before_the_feed_s() {
        let feed = |id: &str| ModCard {
            catalog: "feed",
            ..card(&VmMod {
                id: id.into(),
                ..Default::default()
            })
        };
        let mut view = CatalogView {
            status: "offline",
            fetching: false,
            failed: true,
            generated: None,
            repo: "",
            contribute: "",
            runtimes: vec![],
            mods: vec![feed("ab/feed")],
        };
        let mods = [
            VmMod {
                id: "ab/zeta".into(),
                name: "Zeta".into(),
                ..Default::default()
            },
            VmMod {
                id: "ab/alpha".into(),
                name: "alpha".into(),
                ..Default::default()
            },
        ];
        merge(&mut view, Some(&mods), false, false, &builds());
        assert_eq!(view.status, "ready");
        let ids: Vec<_> = view.mods.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            ["vicemods:ab/alpha", "vicemods:ab/zeta", "vicemods:ab/feed"]
        );
        assert_eq!(view.runtimes.len(), 3);
    }

    #[test]
    fn the_row_says_where_the_player_stands() {
        use crate::vicemods_bridge::Step;
        let v = view(false, Vec::new(), None, || {});
        assert_eq!(v.available, cfg!(windows));
        assert!(!v.installed);
        assert_eq!(v.install, Install::Idle);
        // Tests never find the app: Missing, whatever the status file says.
        assert_eq!(v.state, Step::Missing);
        assert!(v.builds.is_empty());
    }
}
