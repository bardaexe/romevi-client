// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! Vice Mods VI (vicemods6.com, github.com/figa-0/vicemods6-app): the mod manager the Mods tab
//! chooses presets in (vicemods_bridge.rs). Its `.vmod` packages (`vicemod.json`, schema 3, github.com/figa-0/vm6-mod)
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

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Seconds to connect to Vice Mods' API.
const CONNECT_SECS: u64 = 20;
/// Seconds each read from Vice Mods' API may take.
const READ_SECS: u64 = 60;
/// Vice Mods' API.
pub(crate) const VICE_MODS_HTTP: crate::net::http::Http =
    crate::net::http::Http::split(CONNECT_SECS, READ_SECS);

/// The website's download page (the fallback when the release list gives no setup).
pub(crate) const DOWNLOAD_PAGE: &str = "https://vicemods6.com/download";
/// The app's public API: its release list.
const API: &str = "https://api.vicemods6.com";
/// The hosts a setup is downloaded from: Vice Mods' own.
const INSTALLER_HOSTS: &[&str] = &["cdn.vicemods6.com", "dl.vicemods6.com"];
/// The largest setup taken (0.2.10's is 14 MB).
const INSTALLER_LIMIT: u64 = 300 * 1024 * 1024;
/// The product name, which names its folder and its uninstall key.
const PRODUCT: &str = "Vice Mods VI";
/// The program the setup installs in the product's folder.
const PROGRAM: &str = "vm-app.exe";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Vice Mods VI";
const SCHEME_KEY: &str = r"Software\Classes\vicemods\shell\open\command";
/// The release list is asked for again at most this often on its own.
const REFRESH: Duration = Duration::from_secs(3600);
/// After a request that got no answer, it is asked for again this much later.
const RETRY: Duration = Duration::from_secs(5 * 60);
/// The largest answer read from the API.
const ANSWER_LIMIT: u64 = 4_000_000;
/// The longest version string taken from the release list.
const SEMVER_MAX_CHARS: usize = 64;
/// The numbers in a version's core (`major.minor.patch`).
const SEMVER_NUMBERS: usize = 3;
/// The longest version shown or put in the setup's file name.
const VERSION_MAX_CHARS: usize = 32;
/// The longest setup link taken.
const URL_MAX_CHARS: usize = 1024;
/// Characters in a SHA-256 written as hexadecimal.
const SHA256_HEX_CHARS: usize = 64;
/// Bytes read from the download at a time (64 KiB).
const DOWNLOAD_BUFFER_BYTES: usize = 1 << 16;
/// Bytes downloaded between two progress updates in the window (512 KiB).
const PROGRESS_STEP_BYTES: u64 = 512 * 1024;

/// A semantic version as the app's release list gives it (`1.2.3`, `1.2.3-beta.1`, `1.2.3+build`):
/// numbers without leading zeros, dot-separated pre-release and build identifiers.
fn is_semver(version: &str) -> bool {
    if version.len() > SEMVER_MAX_CHARS {
        return false;
    }
    let (rest, build) = match version.split_once('+') {
        Some((rest, build)) => (rest, Some(build)),
        None => (version, None),
    };
    let (core, pre) = match rest.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (rest, None),
    };
    let number = |part: &str| {
        !part.is_empty()
            && part.bytes().all(|byte| byte.is_ascii_digit())
            && (part == "0" || !part.starts_with('0'))
    };
    let ident = |identifier: &str| {
        !identifier.is_empty()
            && identifier
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    };
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == SEMVER_NUMBERS
        && parts.iter().all(|part| number(part))
        && pre.is_none_or(|pre| {
            pre.split('.').all(|identifier| {
                ident(identifier)
                    && (!identifier.bytes().all(|byte| byte.is_ascii_digit()) || number(identifier))
            })
        })
        && build.is_none_or(|build| build.split('.').all(ident))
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
fn unquote(text: &str) -> &str {
    let text = text.trim();
    text.strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'))
        .unwrap_or(text)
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
fn clean_version(version: &str) -> Option<String> {
    let version = version.trim();
    (!version.is_empty()
        && version.len() <= VERSION_MAX_CHARS
        && version
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || ".-+".contains(character)))
    .then(|| version.to_owned())
}

/// The app from what the registry says: its program is the uninstall key's (its folder and
/// binary name, else its icon), else the default folder's, else the scheme's; installed when
/// that program is there.
pub(crate) fn from_registry(
    registry: &Registry,
    exists: impl Fn(&Path) -> bool,
    local_app_data: Option<&Path>,
) -> Detected {
    let from_key = registry
        .install_location
        .as_deref()
        .map(unquote)
        .filter(|dir| !dir.is_empty())
        .zip(registry.main_binary.as_deref().map(unquote))
        .filter(|(_, exe)| !exe.is_empty() && !exe.contains(['\\', '/']))
        .map(|(dir, exe)| Path::new(dir).join(exe));
    let candidates = [
        from_key,
        registry.display_icon.as_deref().and_then(icon_program),
        // The setup installs `vm-app.exe` (its Cargo binary name) into the product's folder.
        local_app_data.map(|dir| dir.join(PRODUCT).join(PROGRAM)),
        registry.scheme_command.as_deref().and_then(command_program),
    ];
    let program = candidates
        .into_iter()
        .flatten()
        .filter(|path| path.is_absolute() || cfg!(not(windows)))
        .find(|path| exists(path));
    Detected {
        installed: program.is_some(),
        version: program
            .as_ref()
            .and(registry.display_version.as_deref())
            .and_then(clean_version),
        scheme: registry
            .scheme_command
            .as_deref()
            .and_then(command_program)
            .is_some_and(|path| exists(&path)),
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
    from_registry(&registry, |path| path.is_file(), local.as_deref())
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
        && url.len() <= URL_MAX_CHARS
        && !url
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
}

fn version_key(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|part| part.parse::<u64>().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

/// The offer from the app's release list (`/v1/app/releases`): the highest stable version with
/// an NSIS setup for 64-bit Windows on Vice Mods' own host, with a size and a SHA-256.
pub(crate) fn parse_releases(bytes: &[u8]) -> Option<Offer> {
    let releases: Vec<Value> = serde_json::from_slice(bytes).ok()?;
    releases
        .into_iter()
        .filter_map(|value| serde_json::from_value::<ReleaseWire>(value).ok())
        .filter(|release| release.channel == "stable" && is_semver(&release.version))
        .filter_map(|release| {
            let artifact = release.artifacts.into_iter().find(|artifact| {
                artifact.target == "windows"
                    && artifact.arch == "x86_64"
                    && artifact.bundle == "nsis"
                    && installer_url(&artifact.url)
                    && artifact.size_bytes > 0
                    && artifact.size_bytes <= INSTALLER_LIMIT
                    && artifact.sha256.len() == SHA256_HEX_CHARS
                    && artifact
                        .sha256
                        .bytes()
                        .all(|digit| digit.is_ascii_hexdigit())
            })?;
            Some(Offer {
                version: release.version,
                url: artifact.url,
                size: artifact.size_bytes,
                sha256: artifact.sha256.to_ascii_lowercase(),
            })
        })
        .max_by_key(|offer| version_key(&offer.version))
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
        .map(|since_epoch| since_epoch.as_secs())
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
    VICE_MODS_HTTP.agent()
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
/// hour (or with `refresh`). Also while the app is installed: an older app is updated with the
/// same setup (Update Vice Mods VI on the Mods tab). Windows only.
fn offer(refresh: bool, changed: impl Fn() + Send + 'static) -> Option<Offer> {
    let mut store = offer_store().lock().unwrap();
    let stale = now().saturating_sub(store.checked) >= REFRESH.as_secs();
    if (stale || refresh) && !store.fetching && cfg!(windows) && !cfg!(test) {
        store.fetching = true;
        std::thread::spawn(move || {
            let offer = get("/v1/app/releases").and_then(|bytes| parse_releases(&bytes));
            let mut store = offer_store().lock().unwrap();
            store.fetching = false;
            store.checked = checked_at(offer.is_some(), now());
            if offer.is_some() {
                store.offer = offer;
            }
            drop(store);
            changed();
        });
    }
    store.offer.clone()
}

/// A file name for the setup: `Vice-Mods-VI-<version>-setup.exe`.
fn setup_name(version: &str) -> String {
    let version: String = version
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || ".-".contains(*character))
        .take(VERSION_MAX_CHARS)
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
    std::fs::create_dir_all(dir).map_err(|error| failed(error.to_string()))?;
    let path = dir.join(setup_name(&offer.version));
    let part = path.with_extension("part");
    let response = agent()
        .get(&offer.url)
        .call()
        .map_err(|error| failed(error.to_string()))?;
    let mut reader = response.into_reader().take(offer.size + 1);
    let mut file = std::fs::File::create(&part).map_err(|error| failed(error.to_string()))?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; DOWNLOAD_BUFFER_BYTES];
    let mut got = 0u64;
    let mut shown = 0u64;
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) => {
                let _ = std::fs::remove_file(&part);
                return Err(failed(error.to_string()));
            }
        };
        digest.update(&buffer[..read]);
        if let Err(error) = file.write_all(&buffer[..read]) {
            let _ = std::fs::remove_file(&part);
            return Err(failed(error.to_string()));
        }
        got += read as u64;
        if got - shown >= PROGRESS_STEP_BYTES {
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
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if got != offer.size || hex != offer.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(msg_str!(
            "The downloaded Vice Mods VI setup does not match its published SHA-256 checksum, so it was not started."
        )
        .into());
    }
    let _ = std::fs::remove_file(&path);
    std::fs::rename(&part, &path).map_err(|error| failed(error.to_string()))?;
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

// --- The Mods tab --------------------------------------------------------------------------

/// The Mods tab: the app, where the player stands with it, and the installed builds.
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
    pub state: crate::mods::vicemods_bridge::Step,
    /// The installed builds, with their presets.
    pub builds: Vec<crate::mods::vicemods_bridge::BuildView>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct OfferView {
    pub version: String,
    pub size: u64,
}

/// The row. Asks for the release list in the background (see [`offer`]).
pub(crate) fn view(
    refresh: bool,
    builds: Vec<crate::mods::vicemods_bridge::BuildView>,
    status: Option<&crate::mods::vicemods_status::Status>,
    changed: impl Fn() + Send + 'static,
) -> View {
    use crate::mods::vicemods_bridge::Step;
    let detected = detect();
    let state = match (detected.installed, status) {
        (false, _) => Step::Missing,
        (true, None) => Step::Unknown,
        // Signed in is enough; the tester role no longer matters (see `vicemods_bridge::Step`).
        (true, Some(known)) if !known.signed_in() => Step::SignedOut,
        _ => Step::Ready,
    };
    let offer = offer(refresh, changed);
    let install = install_state().lock().unwrap().clone();
    View {
        available: cfg!(windows),
        installed: detected.installed,
        version: detected.version,
        offer: offer.map(|offer| OfferView {
            version: offer.version,
            size: offer.size,
        }),
        install,
        download_page: DOWNLOAD_PAGE,
        state,
        builds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn finds_the_app_from_the_registry() {
        let exe = |path: &Path| {
            path == Path::new(r"C:\Users\p\AppData\Local\Vice Mods VI\Vice Mods VI.exe")
        };
        let local = PathBuf::from(r"C:\Users\p\AppData\Local");
        // The setup's own key: folder (quoted) and binary name.
        let key = Registry {
            display_version: Some("0.2.10".into()),
            install_location: Some(r#""C:\Users\path\AppData\Local\Vice Mods VI""#.into()),
            main_binary: Some("Vice Mods VI.exe".into()),
            display_icon: Some(
                r#""C:\Users\path\AppData\Local\Vice Mods VI\Vice Mods VI.exe""#.into(),
            ),
            scheme_command: Some(
                r#""C:\Users\path\AppData\Local\Vice Mods VI\Vice Mods VI.exe" "%1""#.into(),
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
            let vm_app = |path: &Path| {
                path == Path::new(r"C:\Users\p\AppData\Local\Vice Mods VI\vm-app.exe")
            };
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

    #[test]
    fn the_row_says_where_the_player_stands() {
        use crate::mods::vicemods_bridge::Step;
        let row = view(false, Vec::new(), None, || {});
        assert_eq!(row.available, cfg!(windows));
        assert!(!row.installed);
        assert_eq!(row.install, Install::Idle);
        // Tests never find the app: Missing, whatever the status file says.
        assert_eq!(row.state, Step::Missing);
        assert!(row.builds.is_empty());
    }
}
