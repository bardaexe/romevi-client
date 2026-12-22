// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

mod confirm;
use crate::core::notify::Ctx;
use serde::Deserialize;
use std::fs;
use std::io::Read;
#[cfg(windows)]
use std::io::Write;
#[cfg(target_os = "macos")]
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

use crate::core::brand::RELEASE_ASSET as ASSET;

/// The launcher's own update.
pub(crate) const UPDATE_HTTP: crate::net::http::Http = crate::net::http::Http::total(30);

/// The portal's Downloads page, where every system's launcher is published (Linux updates there).
pub const RELEASES: &str = "https://portal.romevi.net/downloads";
/// The system the portal files a launcher under: `windows`, `macos` or `linux`.
const PLATFORM: &str = std::env::consts::OS;
/// Whether this system's launcher updates itself: romevi.exe on Windows, the `.app` on
/// macOS. Linux (AppImage or .deb) is told of a new release the same way, and its Update opens
/// the release's page instead of downloading.
pub const SELF_UPDATE: bool = cfg!(any(windows, target_os = "macos"));

/// Whether this launcher installs a newer release over itself. Not a development build
/// (`pnpm tauri dev`, or cargo without Tauri's `custom-protocol` feature: Tauri's `dev` cfg):
/// that one would be replaced by the published launcher. It still checks and tells of a new
/// release; its Update opens the release's page, as on Linux. `pnpm tauri build` (CI) is not
/// a development build.
pub const INSTALLS_UPDATES: bool = SELF_UPDATE && !cfg!(dev);
/// The largest answer from the portal read.
const MAX_ANSWER: u64 = 1024 * 1024;
/// The largest download accepted: the portable exe on Windows, the app bundle's tarball on
/// macOS. Only a guard against a nonsense size, since the portal's size and SHA-256 are checked
/// after: 2.0's exe (87 MB, with the GTA VI art) went past the old 64 MB bound and every
/// Windows launcher refused it (#223), so it leaves room for years of growth.
const MAX_BYTES: u64 = 1024 * 1024 * 1024;
/// A launcher version's parts: major, minor and patch.
const VERSION_PARTS: usize = 3;
/// HTTP's "Too Many Requests": the portal asks this network to wait.
const TOO_MANY_REQUESTS: u16 = 429;
/// How long to wait after a 429 without a `Retry-After`, in seconds.
const RETRY_DEFAULT_SECS: u64 = 60;
/// The longest wait a `Retry-After` is followed for, in seconds.
const RETRY_MAX_SECS: u64 = 3600;
/// Seconds in a minute.
const SECS_PER_MINUTE: u64 = 60;
/// A SHA-256 in hex is this many characters.
const SHA256_HEX_LEN: usize = 64;
/// The window hears of a download's progress this many times (about every 1%).
const PROGRESS_STEPS: u64 = 100;
/// How much of the download is read at a time, in bytes.
const READ_CHUNK: usize = 64 * 1024;

/// The newest launcher on the portal's release channel for this system.
#[derive(Clone)]
pub struct Release {
    /// Its version, as the window shows it.
    pub tag_name: String,
    /// The portal's id for it, which gives its download link.
    id: String,
    size: u64,
    /// 64 hex digits.
    sha256: String,
}

// Linux never downloads an update (see `SELF_UPDATE`), so it never reads the checks.
#[cfg_attr(all(unix, not(target_os = "macos")), allow(dead_code))]
pub struct DownloadedUpdate {
    pub path: PathBuf,
    size: u64,
    digest: String,
}

#[derive(Default)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Release),
    Downloading,
    Downloaded(DownloadedUpdate),
    Failed(String),
    /// The portal asks this network to wait until this time (Unix seconds).
    Limited(u64),
}

#[derive(Default)]
pub struct Updater {
    pub state: State,
    pub restart_requested: bool,
    pub restart_error: Option<String>,
    /// The newer release the last check found, kept while it downloads, once it is ready and
    /// after a failed download: the window names it in each of those, and Update tries it again.
    pub release: Option<Release>,
    /// Bytes of the download received so far, and its size, for the update screen's bar.
    pub progress: Arc<Progress>,
    result: Option<Receiver<Result<State, String>>>,
}

/// A download's progress, written by its thread and read by the window's snapshot.
#[derive(Default)]
pub struct Progress {
    pub got: AtomicU64,
    pub total: AtomicU64,
}

impl Progress {
    /// Bytes received so far and the download's size (0 until the size is known).
    pub fn read(&self) -> (u64, u64) {
        (
            self.got.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }
}

impl Updater {
    pub fn poll(&mut self) {
        let Some(result) = &self.result else { return };
        self.state = match result.try_recv() {
            Ok(Ok(state)) => state,
            Ok(Err(error)) => State::Failed(error),
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                State::Failed(msg_str!("Update task stopped unexpectedly.").into())
            }
        };
        self.result = None;
        self.keep_release();
    }

    /// Keeps the release a check found; forgets it when the check says this version is current.
    fn keep_release(&mut self) {
        match &self.state {
            State::Available(release) => self.release = Some(release.clone()),
            State::Current => self.release = None,
            _ => {}
        }
    }

    pub fn check(&mut self, ctx: &Ctx) {
        self.restart_requested = false;
        self.restart_error = None;
        self.start(ctx, State::Checking, check_release);
    }

    /// Downloads the release found: from "available", or again after a failed download.
    /// Anything else (a download already running, one ready) is left as it is.
    pub fn download(&mut self, ctx: &Ctx) {
        if !SELF_UPDATE {
            return;
        }
        let release = match (&self.state, &self.release) {
            (State::Available(release), _) => release.clone(),
            (State::Failed(_) | State::Limited(_), Some(release)) => release.clone(),
            _ => return,
        };
        self.restart_requested = true;
        self.restart_error = None;
        let progress = Arc::new(Progress::default());
        self.progress = progress.clone();
        let repaint = ctx.clone();
        self.start(ctx, State::Downloading, move || {
            download_release(&release, &progress, &repaint)
        });
    }

    fn start(
        &mut self,
        ctx: &Ctx,
        state: State,
        task: impl FnOnce() -> Result<State, String> + Send + 'static,
    ) {
        self.state = state;
        let (send, receive) = mpsc::channel();
        self.result = Some(receive);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(task());
            ctx.request_repaint();
        });
    }
}

fn agent() -> ureq::Agent {
    UPDATE_HTTP.agent()
}

fn version(tag: &str) -> Option<[u32; VERSION_PARTS]> {
    let mut parts = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let mut version = [0; VERSION_PARTS];
    for number in &mut version {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *number = part.parse().ok()?;
    }
    parts.next().is_none().then_some(version)
}

fn check_release() -> Result<State, String> {
    let url = format!("{}/api/v1/downloads", crate::core::brand::portal_url());
    let bytes = match get(&url)? {
        Fetched::Bytes(bytes) => bytes,
        Fetched::Limited(until) => return Ok(State::Limited(until)),
    };
    let Some(release) = pick_release(&bytes, PLATFORM)? else {
        return Ok(State::Current);
    };
    let available = version(&release.tag_name)
        .ok_or(msg_str!("The release tag is not a supported version."))?;
    let current =
        version(env!("CARGO_PKG_VERSION")).ok_or(msg_str!("The installed version is invalid."))?;
    if available > current {
        Ok(State::Available(release))
    } else {
        Ok(State::Current)
    }
}

/// What the portal answered.
enum Fetched {
    Bytes(Vec<u8>),
    /// Too many requests from this network: wait until this time (Unix seconds).
    Limited(u64),
}

/// A GET to the portal (or the storage link it gave), read up to [`MAX_ANSWER`].
fn get(url: &str) -> Result<Fetched, String> {
    match agent().get(url).call() {
        Ok(response) => {
            let mut bytes = Vec::new();
            response
                .into_reader()
                .take(MAX_ANSWER)
                .read_to_end(&mut bytes)
                .map_err(|error| error.to_string())?;
            Ok(Fetched::Bytes(bytes))
        }
        Err(ureq::Error::Status(TOO_MANY_REQUESTS, response)) => {
            Ok(Fetched::Limited(retry_at(response.header("retry-after"))))
        }
        Err(ureq::Error::Status(status, _)) => Err(msg!(
            "The portal answered the update check with an error (HTTP {status})."
        )),
        Err(error) => Err(error.to_string()),
    }
}

/// When to ask again after a 429: its `Retry-After` seconds, else a minute.
fn retry_at(header: Option<&str>) -> u64 {
    let wait = header
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(RETRY_DEFAULT_SECS)
        .clamp(1, RETRY_MAX_SECS);
    crate::net::github::now() + wait
}

#[derive(Deserialize)]
struct Listed {
    id: String,
    product: String,
    channel: String,
    platform: String,
    version: String,
    file_name: String,
    size: u64,
    sha256: String,
}

/// The newest launcher in the portal's download list (`GET /api/v1/downloads`) for `platform`
/// on the release channel, published as this system's file; `None` when there is none.
fn pick_release(bytes: &[u8], platform: &str) -> Result<Option<Release>, String> {
    let listed: Vec<Listed> = serde_json::from_slice(bytes)
        .map_err(|_| msg_str!("The portal’s download list could not be read."))?;
    Ok(listed
        .into_iter()
        .filter(|listed| {
            listed.product == "launcher"
                && listed.channel == "release"
                && listed.platform == platform
                && listed.file_name == ASSET
                && listed.sha256.len() == SHA256_HEX_LEN
                && listed.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .filter_map(|listed| Some((version(&listed.version)?, listed)))
        .max_by_key(|(version, _)| *version)
        .map(|(_, listed)| Release {
            tag_name: listed.version,
            id: listed.id,
            size: listed.size,
            sha256: listed.sha256,
        }))
}

/// What the window says while the portal asks this network to wait: the minutes left,
/// counted each time the window asks, so it stays true.
pub fn limit_message(until: u64, now: u64) -> String {
    if until <= now {
        return msg_str!("The portal was limiting requests from your network. Try again now, or download the update from the portal.").into();
    }
    let minutes = (until - now).div_ceil(SECS_PER_MINUTE);
    msg!("The portal is limiting requests from your network right now. Try again in {minutes} min, or download the update from the portal.")
}

#[derive(Deserialize)]
struct Link {
    url: String,
}

/// Downloads the release's file for this system: `Downloaded`, or `Limited` while the portal
/// asks this network to wait.
fn download_release(release: &Release, progress: &Progress, ctx: &Ctx) -> Result<State, String> {
    if !size_accepted(release.size) {
        return Err(msg_str!("The download size is outside the supported limit.").into());
    }
    let portal = crate::core::brand::portal_url();
    // A short-lived link to the file in storage (or, on a development portal, a path on it).
    let link = match get(&format!("{portal}/api/v1/downloads/{}", release.id))? {
        Fetched::Bytes(bytes) => {
            serde_json::from_slice::<Link>(&bytes)
                .map_err(|_| msg_str!("The portal’s download link could not be read."))?
                .url
        }
        Fetched::Limited(until) => return Ok(State::Limited(until)),
    };
    let url = if link.starts_with('/') {
        format!("{portal}{link}")
    } else {
        link
    };
    let response = match agent().get(&url).call() {
        Ok(response) => response,
        Err(ureq::Error::Status(TOO_MANY_REQUESTS, response)) => {
            return Ok(State::Limited(retry_at(response.header("retry-after"))))
        }
        Err(error) => return Err(error.to_string()),
    };
    progress.total.store(release.size, Ordering::Relaxed);
    let reader = response.into_reader().take(release.size + 1);
    let mut told = 0u64;
    let step = (release.size / PROGRESS_STEPS).max(1);
    let bytes = read_counting(reader, release.size, |got| {
        progress.got.store(got, Ordering::Relaxed);
        // The window hears of it about every 1%, not for every chunk.
        if got - told >= step {
            told = got;
            ctx.request_repaint();
        }
    })
    .map_err(|error| error.to_string())?;
    if !matches_asset(&bytes, release.size, &release.sha256) {
        return Err(
            msg_str!("The download did not match the portal’s size and SHA-256 checksum.").into(),
        );
    }
    confirm::confirm(release)?;
    let folder = crate::core::dirs::default_workspace()
        .join("updates")
        .join(&release.tag_name);
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let temporary = folder.join(format!("{ASSET}.{}.tmp", std::process::id()));
    let executable = folder.join(ASSET);
    fs::write(&temporary, bytes).map_err(|error| error.to_string())?;
    if let Err(error) = fs::rename(&temporary, &executable) {
        let _ = fs::remove_file(temporary);
        return Err(error.to_string());
    }
    Ok(State::Downloaded(DownloadedUpdate {
        path: executable,
        size: release.size,
        digest: release.sha256.clone(),
    }))
}

/// Whether a release file of `size` bytes is downloaded at all: not empty, not past `MAX_BYTES`.
fn size_accepted(size: u64) -> bool {
    size > 0 && size <= MAX_BYTES
}

/// Reads `reader` to its end, telling `got` the bytes so far after each chunk. An
/// interrupted read is tried again, as `read_to_end` does.
fn read_counting(
    mut reader: impl Read,
    size: u64,
    mut got: impl FnMut(u64),
) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(size as usize);
    let mut chunk = vec![0u8; READ_CHUNK];
    loop {
        let read = match reader.read(&mut chunk) {
            Ok(0) => return Ok(bytes),
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        bytes.extend_from_slice(&chunk[..read]);
        got(bytes.len() as u64);
    }
}

/// Where an update keeps the launcher it replaced (`romevi.romevi-previous.exe`), so a failed
/// swap can put it back.
#[cfg(windows)]
fn previous_path(executable: &std::path::Path) -> PathBuf {
    executable.with_extension("romevi-previous.exe")
}

/// Deletes the launcher an update replaced. Windows cannot delete a running program, so the
/// swap only renames it; the new launcher removes it once the old one has exited (it may take
/// a few seconds to close after starting this one).
#[cfg(windows)]
pub fn remove_previous() {
    /// How many times deleting the previous launcher's file is tried.
    const REMOVE_TRIES: u32 = 120;
    /// How long between two tries to delete it (a minute in all).
    const REMOVE_WAIT: std::time::Duration = std::time::Duration::from_millis(500);
    let Ok(executable) = std::env::current_exe() else {
        return;
    };
    let previous = previous_path(&executable);
    if !previous.exists() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..REMOVE_TRIES {
            match fs::remove_file(&previous) {
                Ok(()) => return,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) => std::thread::sleep(REMOVE_WAIT),
            }
        }
    });
}

#[cfg(not(windows))]
pub fn remove_previous() {}

/// Replaces the running launcher and starts the new one. Windows: the
/// portable exe beside it. macOS: the whole `.app` bundle.
#[cfg(windows)]
pub fn restart_with(update: &DownloadedUpdate) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let staged = executable.with_extension(format!("romevi-{}.tmp", std::process::id()));
    let backup = previous_path(&executable);
    let source = fs::File::open(&update.path)
        .map_err(|error| msg!("Could not open the downloaded update: {error}"))?;
    let mut bytes = Vec::new();
    source
        .take(update.size + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if !matches_asset(&bytes, update.size, &update.digest) {
        return Err(msg_str!(
            "The downloaded update changed on disk. Check for updates and download it again."
        )
        .into());
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staged)
        .map_err(|error| msg!("Could not stage the update beside ROME VI: {error}"))?;
    let write_result = file.write_all(&bytes).and_then(|_| file.sync_all());
    drop(file);
    let result = (|| -> Result<(), String> {
        write_result.map_err(|error| msg!("Could not save the staged update: {error}"))?;
        match fs::remove_file(&backup) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(msg!("Could not remove the previous update backup: {error}")),
        }
        fs::rename(&executable, &backup)
            .map_err(|error| msg!("Could not move the running launcher aside: {error}"))?;
        let restore = |message: String| match fs::rename(&backup, &executable) {
            Ok(()) => message,
            Err(error) => msg!(
                "{message} Could not restore the previous version: {error}. Backup: {path}",
                path = backup.display()
            ),
        };
        fs::rename(&staged, &executable)
            .map_err(|error| restore(msg!("Could not put the update in place: {error}")))?;
        // `--updated`: started by the update, so it does not play on open (#313).
        if let Err(error) = std::process::Command::new(&executable)
            .arg("--updated")
            .spawn()
        {
            return Err(restore(msg!("Could not start the new version: {error}")));
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result
}

/// Copies an `.app` bundle (or a folder) with `ditto`: it keeps symlinks,
/// permission bits, extended attributes and the code signature intact, which
/// `fs::copy` per file does not.
#[cfg(target_os = "macos")]
fn copy_bundle(from: &PathBuf, to: &Path) -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/ditto")
        .arg(from)
        .arg(to)
        .status()
        .map_err(|error| format!("ditto did not run: {error}"))?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| "ditto could not copy the new app bundle".to_string())
}

/// Drops Gatekeeper's quarantine flag so the replaced app starts without a
/// prompt. Best effort: a copy made by `ditto` from a local file may carry none.
#[cfg(target_os = "macos")]
fn clear_quarantine(path: &Path) {
    let _ = std::process::Command::new("/usr/bin/xattr")
        .args(["-dr", "com.apple.quarantine"])
        .arg(path)
        .status();
}

/// Replaces the running `.app` bundle with the downloaded one and starts it.
///
/// The archive's SHA-256 is checked again, it is unpacked into a staging
/// folder on the same volume, its program is checked, and only then is the
/// old bundle moved aside. Any failure puts the old bundle back; a bundle on
/// a read-only volume (a mounted DMG, `/Applications` for another user) is
/// replaced through `osascript` with an administrator prompt instead.
#[cfg(target_os = "macos")]
pub fn restart_with(update: &DownloadedUpdate) -> Result<(), String> {
    fn quoted(path: &std::path::Path) -> String {
        format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
    }

    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let bundle = exe
        .ancestors()
        .find(|part| part.extension().is_some_and(|ext| ext == "app"))
        .ok_or("The launcher is not running from an .app bundle, so it cannot replace itself.")?
        .to_path_buf();
    let parent = bundle
        .parent()
        .ok_or("The app bundle has no folder.")?
        .to_path_buf();
    let name = bundle
        .file_name()
        .ok_or("The app bundle has no name.")?
        .to_owned();
    let stem = name.to_string_lossy().trim_end_matches(".app").to_owned();
    let backup = parent.join(format!(".{stem}.previous"));
    let source = fs::File::open(&update.path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    source
        .take(update.size + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if !matches_asset(&bytes, update.size, &update.digest) {
        return Err(
            "The downloaded update changed on disk. Check for updates and download it again."
                .into(),
        );
    }
    // A fresh staging folder next to the bundle, so the last steps are renames.
    let staging = update
        .path
        .with_file_name(format!("staged-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|error| error.to_string())?;
    let unpack = std::process::Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(&update.path)
        .arg("-C")
        .arg(&staging)
        .status()
        .map_err(|error| format!("Could not unpack the update: {error}"))?;
    if !unpack.success() {
        return Err("The downloaded update could not be unpacked.".into());
    }
    let staged_app = fs::read_dir(&staging)
        .map_err(|error| error.to_string())?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "app") && path.is_dir())
        .ok_or("The update archive holds no .app bundle.")?;
    let program = staged_app.join("Contents").join("MacOS");
    let ok = fs::read_dir(&program)
        .ok()
        .map(|mut entries| entries.any(|e| e.is_ok_and(|e| e.path().is_file())))
        .unwrap_or(false);
    if !ok {
        return Err("The update's app bundle holds no program.".into());
    }

    // Into place beside the bundle under its own hidden name (never the bundle's own path,
    // which `ditto` would merge into and a failed swap would then delete), then swap with
    // renames.
    let target = parent.join(format!(".{stem}.incoming.app"));
    if parent_is_read_only(&parent) {
        // A bundle owned by another user: ask for an administrator to do the same steps.
        let script = format!(
            "rm -rf {target} && /usr/bin/ditto {staged} {target} && rm -rf {bundle} && mv {target} {bundle}",
            target = quoted(&target),
            staged = quoted(&staged_app),
            bundle = quoted(&bundle),
        );
        let script = script.replace('\\', "\\\\").replace('"', "\\\"");
        let status = std::process::Command::new("/usr/bin/osascript")
            .args([
                "-e",
                &format!("do shell script \"{script}\" with administrator privileges"),
            ])
            .status()
            .map_err(|error| {
                format!("{error} (the update is ready in {})", staged_app.display())
            })?;
        if !status.success() {
            return Err(format!(
                "macOS did not allow replacing the app. Move it to a folder you own, or install the update from {} yourself.",
                staged_app.display()
            ));
        }
    } else {
        let _ = fs::remove_dir_all(&target);
        if let Err(error) = copy_bundle(&staged_app, &target) {
            let _ = fs::remove_dir_all(&target);
            return Err(format!("Could not put the update in place: {error}"));
        }
        clear_quarantine(&target);
        let _ = fs::remove_dir_all(&backup);
        if let Err(error) = fs::rename(&bundle, &backup) {
            let _ = fs::remove_dir_all(&target);
            return Err(format!(
                "Could not move the running launcher aside: {error}"
            ));
        }
        if let Err(error) = fs::rename(&target, &bundle) {
            let _ = fs::rename(&backup, &bundle);
            let _ = fs::remove_dir_all(&target);
            return Err(format!("Could not put the update in place: {error}"));
        }
    }
    // `--updated`: started by the update, so it does not play on open (#313).
    let started = std::process::Command::new("/usr/bin/open")
        .args(["-n"])
        .arg(&bundle)
        .args(["--args", "--updated"])
        .spawn();
    let _ = fs::remove_dir_all(&staging);
    match started {
        Ok(_) => Ok(()),
        Err(error) => Err(format!(
            "The update is in place but could not be started: {error}. Open ROME VI from Applications."
        )),
    }
}

/// Whether the folder refuses a new entry (a mounted DMG, another user's
/// folder). Probed, because permission bits alone mislead on ACLs.
#[cfg(target_os = "macos")]
fn parent_is_read_only(parent: &std::path::Path) -> bool {
    let probe = parent.join(format!(".romevi-write-{}", std::process::id()));
    match fs::write(&probe, b"probe") {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
            false
        }
        Err(_) => true,
    }
}

/// Linux updates from the Releases page: `check_release` never offers an
/// update here, so there is nothing to put in place.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn restart_with(_update: &DownloadedUpdate) -> Result<(), String> {
    Err(format!("Download the new version from {RELEASES}."))
}

fn matches_asset(bytes: &[u8], size: u64, sha256: &str) -> bool {
    let actual = ring::digest::digest(&ring::digest::SHA256, bytes);
    let actual: String = actual
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    bytes.len() as u64 == size && actual.eq_ignore_ascii_case(sha256)
}

#[cfg(test)]
#[test]
fn release_links_follow_the_brand() {
    assert_eq!(
        RELEASES,
        format!("{}/downloads", crate::core::brand::PORTAL_URL)
    );
}

#[cfg(test)]
fn release_fixture(tag: &str) -> Release {
    Release {
        tag_name: tag.into(),
        id: "id".into(),
        size: 1,
        sha256: "ab".repeat(32),
    }
}

#[cfg(test)]
#[test]
fn the_release_found_is_kept_through_its_download_and_a_failure() {
    let mut updater = Updater {
        state: State::Available(release_fixture("v9.0.0")),
        ..Updater::default()
    };
    updater.keep_release();
    // A download that fails keeps the release, so the window still names it.
    updater.state = State::Failed("offline".into());
    updater.keep_release();
    assert_eq!(
        updater.release.as_ref().map(|r| r.tag_name.as_str()),
        Some("v9.0.0")
    );
    // A later check that finds this version current forgets it.
    updater.state = State::Current;
    updater.keep_release();
    assert!(updater.release.is_none());
}

#[cfg(test)]
#[test]
fn compares_stable_versions_numerically() {
    assert!(version("v0.10.0") > version("0.2.0"));
    assert_eq!(version("v0.2.0"), version("0.2.0"));
    assert!(version("v0.3.0-rc").is_none());
    assert!(version("v0.3.0/other").is_none());
}

#[cfg(test)]
#[test]
fn the_newest_launcher_for_this_system_is_picked_from_the_portal() {
    let digest = "ab".repeat(32);
    let entry = |id: &str,
                 product: &str,
                 channel: &str,
                 platform: &str,
                 version: &str,
                 file: &str,
                 sha: &str| {
        serde_json::json!({ "id": id, "product": product, "channel": channel, "platform": platform,
            "version": version, "file_name": file, "size": 12, "sha256": sha, "notes": "",
            "published_at": "2026-12-11T00:00:00Z" })
    };
    let list = serde_json::json!([
        entry("a", "launcher", "release", PLATFORM, "2.5.1", ASSET, &digest),
        entry("b", "launcher", "release", PLATFORM, "2.5.10", ASSET, &digest),
        // Not this product, channel, system or file; no checksum; not a version.
        entry("c", "server", "release", PLATFORM, "9.0.0", ASSET, &digest),
        entry("d", "launcher", "dev", PLATFORM, "9.0.0", ASSET, &digest),
        entry("e", "launcher", "release", "amiga", "9.0.0", ASSET, &digest),
        entry(
            "f",
            "launcher",
            "release",
            PLATFORM,
            "9.0.0",
            "other.exe",
            &digest
        ),
        entry("g", "launcher", "release", PLATFORM, "9.0.0", ASSET, "not hex"),
        entry("h", "launcher", "release", PLATFORM, "nightly", ASSET, &digest),
    ]);
    let picked = pick_release(list.to_string().as_bytes(), PLATFORM)
        .unwrap()
        .unwrap();
    assert_eq!(
        (picked.id.as_str(), picked.tag_name.as_str()),
        ("b", "2.5.10")
    );
    assert_eq!((picked.size, picked.sha256.as_str()), (12, digest.as_str()));
    assert!(pick_release(b"[]", PLATFORM).unwrap().is_none());
    assert!(pick_release(b"<html>", PLATFORM).is_err());
}

#[cfg(test)]
#[test]
fn a_429_waits_for_its_retry_after() {
    let now = crate::net::github::now();
    assert!((now + 30..=now + 31).contains(&retry_at(Some("30"))));
    assert!((now + RETRY_DEFAULT_SECS..=now + RETRY_DEFAULT_SECS + 1).contains(&retry_at(None)));
    assert!(retry_at(Some("999999")) <= now + RETRY_MAX_SECS + 1);
}

#[cfg(test)]
#[test]
fn rejects_changed_or_truncated_downloads() {
    let known = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert!(matches_asset(b"abc", 3, known));
    assert!(!matches_asset(b"abd", 3, known));
    assert!(!matches_asset(b"abc", 4, known));
}

#[cfg(test)]
#[test]
fn a_download_read_goes_on_after_an_interruption() {
    /// Gives each part in turn to one read: bytes, an interruption, or an error.
    struct Flaky {
        parts: Vec<std::io::Result<Vec<u8>>>,
    }
    impl Read for Flaky {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            if self.parts.is_empty() {
                return Ok(0);
            }
            let part = self.parts.remove(0)?;
            out[..part.len()].copy_from_slice(&part);
            Ok(part.len())
        }
    }
    let interrupted = || Err(std::io::Error::from(std::io::ErrorKind::Interrupted));
    let reader = Flaky {
        parts: vec![
            interrupted(),
            Ok(b"ab".to_vec()),
            interrupted(),
            Ok(b"c".to_vec()),
        ],
    };
    let mut seen = Vec::new();
    let bytes = read_counting(reader, 3, |got| seen.push(got)).unwrap();
    assert_eq!(bytes, b"abc");
    assert_eq!(seen, [2, 3]);

    let broken = Flaky {
        parts: vec![Ok(b"a".to_vec()), Err(std::io::Error::other("reset"))],
    };
    assert!(read_counting(broken, 3, |_| {}).is_err());
}

#[cfg(test)]
#[test]
fn release_files_the_size_of_2_1_are_accepted() {
    // 2.1.0's romevi.exe and macOS tarball (#223: the exe was refused at 64 MB).
    assert!(size_accepted(87_407_104));
    assert!(size_accepted(148_879_395));
    // Room for the files to grow several times over.
    assert!(size_accepted(600 * 1024 * 1024));
    assert!(!size_accepted(0));
    assert!(!size_accepted(MAX_BYTES + 1));
}

#[cfg(test)]
#[test]
fn the_limit_message_counts_the_minutes_left() {
    assert!(limit_message(1_000 + 61, 1_000).contains("Try again in 2 min"));
    assert!(limit_message(1_000 + 5, 1_000).contains("Try again in 1 min"));
    assert!(limit_message(1_000, 1_000).contains("Try again now"));
}
