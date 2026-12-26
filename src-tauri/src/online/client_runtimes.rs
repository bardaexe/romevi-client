// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The third-party runtimes a ROME VI game client package lists in `bin\runtimes.json` (the
//! Direct3D 12 Agility SDK, DLSS, Streamline, FSR, XeSS, SDL3, and the optional DLSS Ray
//! Reconstruction): checked against the SHA-256 the package pins, and installed or repaired from
//! each publisher, as the package's own `get-runtimes.ps1` does. Every one is laid with the build
//! (an install, an update, Fix and verify) and again before a start where one is missing or changed.
//!
//! Every downloaded file is kept in a cache shared by all client builds, by its own SHA-256
//! (`<workspace>\cache\client-runtimes\<sha256>`), so a runtime is downloaded again only when a
//! package pins another file. Laying a runtime copies its files from the cache into the
//! package's `bin\` folder; a file already there with the right hash is left alone.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// A client runtime's download.
pub(crate) const RUNTIME_HTTP: crate::net::http::Http = crate::net::http::Http::split(15, 60);

/// The largest download accepted (the Agility SDK's package is the biggest, far below).
const MAX_DOWNLOAD: u64 = 2 * 1024 * 1024 * 1024;
/// How much of a file is hashed at a time, in bytes.
const HASH_CHUNK: usize = 1 << 20;
/// How much of a download is read at a time, in bytes.
const READ_CHUNK: usize = 256 * 1024;
/// A download's progress is told this many times.
const PROGRESS_STEPS: u64 = 5;
/// A whole, in percent.
const PERCENT: u64 = 100;
/// Shifting bytes right by this many bits gives megabytes (MiB).
const BYTES_TO_MB_SHIFT: u32 = 20;

/// The archive a runtime file is taken out of.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Archive {
    /// The archive's own SHA-256.
    pub sha256: String,
    /// The file's path inside it.
    pub entry: String,
}

/// One file of a runtime (`runtimes.json`): the download itself, or (with `archive`) a file
/// taken out of the archive downloaded. Several files share one component (`name`), and may
/// share one archive.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Runtime {
    /// The component (`DLSS`, `D3D12`, `DLSSRR`, ...).
    pub name: String,
    /// Its display name.
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    /// Whether the package marks it required; the launcher lays optional ones (`DLSSRR`) too.
    #[serde(default = "yes")]
    pub required: bool,
    /// `nvidia` or `any`.
    #[serde(default)]
    pub vendor: Option<String>,
    pub url: String,
    /// The file's SHA-256 as installed at `path`.
    pub sha256: String,
    /// Relative to `bin\`, with `/`.
    pub path: String,
    #[serde(default)]
    pub archive: Option<Archive>,
    /// The publisher who signs the DLL (Authenticode). Not checked by the launcher: the file's
    /// pinned SHA-256 is stricter.
    #[serde(default)]
    pub signer: Option<String>,
}

fn yes() -> bool {
    true
}

impl Runtime {
    pub(crate) fn label(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.name)
    }
}

/// `bin\runtimes.json`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Manifest {
    #[serde(default)]
    pub format: u32,
    pub runtimes: Vec<Runtime>,
}

/// The package's list, or `None` for a package without one (an older build) or one that does
/// not read. A path that leaves `bin\` drops the whole list.
pub(crate) fn read(file: &Path) -> Option<Manifest> {
    let text = std::fs::read_to_string(file).ok()?;
    let manifest: Manifest = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    manifest
        .runtimes
        .iter()
        .all(|runtime| inside(&runtime.path))
        .then_some(manifest)
}

/// A relative path that stays in its folder.
fn inside(path: &str) -> bool {
    let path = Path::new(path);
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
}

/// A file's SHA-256, lower case.
pub(crate) fn file_sha256(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut chunk = vec![0u8; HASH_CHUNK];
    loop {
        let read = match file.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        digest.update(&chunk[..read]);
    }
    Ok(digest
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Fetches a URL to a file. The real one is [`Http`]; tests use local files or servers.
pub(crate) trait Fetch {
    /// Downloads `url` to `to`; `say` hears progress lines for the log.
    fn fetch(&self, url: &str, to: &Path, say: &dyn Fn(String)) -> Result<(), String>;
}

/// Downloads over HTTPS from the publisher.
pub(crate) struct Http {
    /// Tests only: plain HTTP to 127.0.0.1.
    allow_loopback: bool,
}

impl Http {
    pub(crate) fn new() -> Self {
        Self {
            allow_loopback: false,
        }
    }
}

impl Fetch for Http {
    fn fetch(&self, url: &str, to: &Path, say: &dyn Fn(String)) -> Result<(), String> {
        let loopback = self.allow_loopback && url.starts_with("http://127.0.0.1:");
        if !url.starts_with("https://") && !loopback {
            return Err("only HTTPS links are opened".into());
        }
        let agent = RUNTIME_HTTP.agent();
        let response = agent.get(url).call().map_err(|error| match error {
            ureq::Error::Status(status, _) => format!("HTTP {status}"),
            ureq::Error::Transport(transport) => transport.to_string(),
        })?;
        let size: Option<u64> = response
            .header("Content-Length")
            .and_then(|len| len.parse().ok());
        let mut reader = response.into_reader().take(MAX_DOWNLOAD + 1);
        let mut out = std::fs::File::create(to).map_err(|error| error.to_string())?;
        let mut chunk = vec![0u8; READ_CHUNK];
        let (mut got, mut told) = (0u64, 0u64);
        loop {
            let read = match reader.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => read,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error.to_string()),
            };
            out.write_all(&chunk[..read])
                .map_err(|error| error.to_string())?;
            got += read as u64;
            if let Some(size) = size.filter(|size| *size > 0) {
                if got - told >= (size / PROGRESS_STEPS).max(1) {
                    told = got;
                    say(format!(
                        "  {}% of {} MB",
                        got * PERCENT / size,
                        size >> BYTES_TO_MB_SHIFT
                    ));
                }
            }
        }
        if got > MAX_DOWNLOAD {
            return Err("the download is larger than any runtime".into());
        }
        out.flush().map_err(|error| error.to_string())
    }
}

/// What laying the runtimes did.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Laid {
    /// Downloads from the publishers (a shared archive counts once).
    pub downloaded: usize,
    /// Files copied from the cache.
    pub copied: usize,
    /// Files already in place.
    pub kept: usize,
}

/// A file in the cache, by its SHA-256.
fn cached(cache: &Path, sha256: &str) -> PathBuf {
    cache.join(sha256.to_ascii_lowercase())
}

/// Whether `path` is a file with SHA-256 `sha256`.
fn matches(path: &Path, sha256: &str) -> bool {
    path.is_file() && file_sha256(path).is_ok_and(|found| found.eq_ignore_ascii_case(sha256))
}

/// Moves `from` to the cache under `sha256`, after checking it; false (and `from` gone) when it
/// is not that file.
fn keep(from: &Path, cache: &Path, sha256: &str) -> std::io::Result<bool> {
    if !matches(from, sha256) {
        let _ = std::fs::remove_file(from);
        return Ok(false);
    }
    let to = cached(cache, sha256);
    if to.exists() {
        std::fs::remove_file(&to)?;
    }
    std::fs::rename(from, &to)?;
    Ok(true)
}

/// Copies a cached file to `to`, through a temporary beside it.
fn place(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    std::fs::copy(from, &part)?;
    if to.exists() {
        std::fs::remove_file(to)?;
    }
    std::fs::rename(&part, to)
}

/// Removes `file`; one that is not there is fine.
fn take_away(file: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// A name the cache's temporary files get, unique in this process.
fn temporary(cache: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    cache.join(format!(
        "download-{}-{}.part",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ))
}

/// Downloads `url` once and puts each of `entries` (the files the cache lacks that come from
/// it) into the cache, checked: the download itself, or files taken out of it when it is an
/// archive (whose own SHA-256 is checked first).
fn download(
    url: &str,
    entries: &[&Runtime],
    cache: &Path,
    fetcher: &dyn Fetch,
    say: &dyn Fn(String),
) -> Result<(), String> {
    let first = entries[0];
    let name = first.label();
    let file = temporary(cache);
    if let Err(error) = fetcher.fetch(url, &file, say) {
        let _ = std::fs::remove_file(&file);
        return Err(msg!(
            "Could not download {name} from its publisher ({url}): {error}. Check the connection, then try again."
        ));
    }
    let result = (|| {
        let Some(archive) = &first.archive else {
            // The download is the file itself.
            for entry in entries {
                let sha = &entry.sha256;
                let copy = temporary(cache);
                std::fs::copy(&file, &copy).map_err(|error| error.to_string())?;
                if !keep(&copy, cache, sha).map_err(|error| error.to_string())? {
                    return Err(msg!(
                        "{name} from {url} does not match the SHA-256 checksum the game client pins, so it was not used."
                    ));
                }
            }
            return Ok(());
        };
        if !matches(&file, &archive.sha256) {
            return Err(msg!(
                "{name} from {url} does not match the SHA-256 checksum the game client pins, so it was not used."
            ));
        }
        let opened = std::fs::File::open(&file).map_err(|error| error.to_string())?;
        let mut zip = zip::ZipArchive::new(opened).map_err(|error| error.to_string())?;
        for entry in entries {
            let inside = entry.archive.as_ref().map_or(&archive.entry, |a| &a.entry);
            let mut taken = zip.by_name(inside).map_err(|_| {
                msg!("{name} from {url} does not hold {inside}, which the game client needs.")
            })?;
            let part = temporary(cache);
            let mut out = std::fs::File::create(&part).map_err(|error| error.to_string())?;
            std::io::copy(&mut (&mut taken).take(MAX_DOWNLOAD), &mut out)
                .map_err(|error| error.to_string())?;
            drop(out);
            if !keep(&part, cache, &entry.sha256).map_err(|error| error.to_string())? {
                return Err(msg!(
                    "{inside} in {name} does not match the SHA-256 checksum the game client pins, so it was not used."
                ));
            }
        }
        Ok(())
    })();
    let _ = std::fs::remove_file(&file);
    result
}

/// Lays every file of `runtimes` in `bin`: kept when already right, else copied from the cache,
/// else downloaded from the publisher (each address once) into the cache first. Nothing is
/// placed until every file is in the cache, so a failure leaves the installed files as they
/// were. One the package does not require is left out when it cannot be downloaded, or is not the pinned
/// file: another file in its place is taken away, as the game would load it unchecked; the game runs without
/// it, and the next check tries again. `say` hears what is done, for the log; `stage` is told once before the
/// first download.
pub(crate) fn lay(
    bin: &Path,
    runtimes: &[Runtime],
    cache: &Path,
    fetcher: &dyn Fetch,
    say: &dyn Fn(String),
    stage: &dyn Fn(),
) -> Result<Laid, String> {
    std::fs::create_dir_all(cache).map_err(|error| error.to_string())?;
    let mut laid = Laid::default();
    let mut wanted: Vec<&Runtime> = Vec::new();
    for runtime in runtimes {
        if matches(&bin.join(&runtime.path), &runtime.sha256) {
            laid.kept += 1;
        } else {
            wanted.push(runtime);
        }
    }
    // What the cache lacks, by the address it comes from, in the list's order.
    let mut by_url: Vec<(&str, Vec<&Runtime>)> = Vec::new();
    for runtime in &wanted {
        if matches(&cached(cache, &runtime.sha256), &runtime.sha256) {
            continue;
        }
        match by_url.iter_mut().find(|(url, _)| *url == runtime.url) {
            Some((_, entries)) => entries.push(runtime),
            None => by_url.push((&runtime.url, vec![runtime])),
        }
    }
    if !by_url.is_empty() {
        stage();
    }
    let mut left_out: Vec<&Runtime> = Vec::new();
    for (url, entries) in &by_url {
        let name = entries[0].label();
        say(format!("Downloading {name} from {url}"));
        if let Err(error) = download(url, entries, cache, fetcher, say) {
            if entries.iter().any(|runtime| runtime.required) {
                return Err(error);
            }
            say(format!(
                "{name} is left out, the game runs without it: {error}"
            ));
            left_out.extend(entries);
            continue;
        }
        say(format!("Checked {name} against its pinned SHA-256."));
        laid.downloaded += 1;
    }
    for runtime in wanted {
        let name = runtime.label();
        if left_out.contains(&runtime) {
            take_away(&bin.join(&runtime.path))
                .map_err(|error| msg!("Could not remove an unchecked file of {name}: {error}"))?;
            continue;
        }
        place(&cached(cache, &runtime.sha256), &bin.join(&runtime.path))
            .map_err(|error| msg!("Could not place {name}: {error}"))?;
        laid.copied += 1;
    }
    Ok(laid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("romevi-runtimes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sha(bytes: &[u8]) -> String {
        ring::digest::digest(&ring::digest::SHA256, bytes)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        let mut zip = zip::ZipWriter::new(&mut out);
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
        out.into_inner()
    }

    /// Serves URLs from memory, counting each fetch.
    #[derive(Default)]
    struct Files {
        served: BTreeMap<String, Vec<u8>>,
        asked: RefCell<Vec<String>>,
    }

    impl Fetch for Files {
        fn fetch(&self, url: &str, to: &Path, _: &dyn Fn(String)) -> Result<(), String> {
            self.asked.borrow_mut().push(url.to_owned());
            let bytes = self.served.get(url).ok_or("HTTP 404")?;
            std::fs::write(to, bytes).map_err(|e| e.to_string())
        }
    }

    fn entry(
        name: &str,
        url: &str,
        bytes: &[u8],
        path: &str,
        archive: Option<(&[u8], &str)>,
    ) -> Runtime {
        Runtime {
            name: name.into(),
            label: Some(format!("{name} 1.0")),
            version: Some("1.0".into()),
            required: true,
            vendor: None,
            url: url.into(),
            sha256: sha(bytes),
            path: path.into(),
            archive: archive.map(|(zip, entry)| Archive {
                sha256: sha(zip),
                entry: entry.into(),
            }),
            signer: None,
        }
    }

    /// DLSS as a file of its own; Streamline's two files from one archive.
    fn pinned(dll: &[u8], interposer: &[u8]) -> (Vec<Runtime>, Files) {
        let archive = zip_of(&[
            ("bin/x64/sl.interposer.dll", interposer),
            ("bin/x64/sl.common.dll", b"common"),
            ("readme.txt", b"r"),
        ]);
        let runtimes = vec![
            entry(
                "DLSS",
                "https://example.com/nvngx_dlss.dll",
                dll,
                "dlss/nvngx_dlss.dll",
                None,
            ),
            entry(
                "Streamline",
                "https://example.com/sl.zip",
                interposer,
                "streamline/sl.interposer.dll",
                Some((&archive, "bin/x64/sl.interposer.dll")),
            ),
            entry(
                "Streamline",
                "https://example.com/sl.zip",
                b"common",
                "streamline/sl.common.dll",
                Some((&archive, "bin/x64/sl.common.dll")),
            ),
        ];
        let mut files = Files::default();
        files.served.insert(runtimes[0].url.clone(), dll.to_vec());
        files.served.insert(runtimes[1].url.clone(), archive);
        (runtimes, files)
    }

    fn laid(downloaded: usize, copied: usize, kept: usize) -> Laid {
        Laid {
            downloaded,
            copied,
            kept,
        }
    }

    #[test]
    fn a_runtime_the_package_does_not_require_never_stops_the_others() {
        let (mut runtimes, mut files) = pinned(b"dlss", b"interposer");
        runtimes[0].required = false;
        files.served.remove(&runtimes[0].url);
        let root = temp("optional");
        let (bin, cache) = (root.join("bin"), root.join("cache"));
        let said = RefCell::new(Vec::new());
        let say = |line: String| said.borrow_mut().push(line);
        let done = lay(&bin, &runtimes, &cache, &files, &say, &|| {}).unwrap();
        assert_eq!(done, laid(1, 2, 0));
        assert!(!bin.join("dlss/nvngx_dlss.dll").exists());
        assert!(said.borrow().iter().any(|line| line.contains("left out")));
        // The same one, required: nothing is placed.
        runtimes[0].required = true;
        assert!(lay(&root.join("other"), &runtimes, &cache, &files, &say, &|| {}).is_err());
        assert!(!root.join("other").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_file_that_is_not_the_pinned_one_does_not_stay_when_its_runtime_is_left_out() {
        let (mut runtimes, mut files) = pinned(b"dlss", b"interposer");
        runtimes[0].required = false;
        let url = runtimes[0].url.clone();
        let root = temp("unchecked");
        let (bin, cache) = (root.join("bin"), root.join("cache"));
        let dll = bin.join("dlss/nvngx_dlss.dll");
        let lay_with = |files: &Files| lay(&bin, &runtimes, &cache, files, &|_| {}, &|| {});
        std::fs::create_dir_all(dll.parent().unwrap()).unwrap();
        // The publisher does not answer, or gives another file than the pinned one.
        files.served.remove(&url);
        std::fs::write(&dll, b"unchecked").unwrap();
        assert_eq!(lay_with(&files).unwrap(), laid(1, 2, 0));
        assert!(!dll.exists());
        files.served.insert(url.clone(), b"another".to_vec());
        std::fs::write(&dll, b"unchecked").unwrap();
        assert_eq!(lay_with(&files).unwrap(), laid(0, 0, 2));
        assert!(!dll.exists());
        // The pinned one stays without any download, and comes back once it can be had.
        files.served.insert(url.clone(), b"dlss".to_vec());
        assert_eq!(lay_with(&files).unwrap(), laid(1, 1, 2));
        files.served.remove(&url);
        assert_eq!(lay_with(&files).unwrap(), laid(0, 0, 3));
        assert_eq!(std::fs::read(&dll).unwrap(), b"dlss");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_required_file_is_laid_when_another_of_its_download_is_left_out() {
        let (mut runtimes, mut files) = pinned(b"dlss", b"interposer");
        let root = temp("shared");
        let (bin, cache) = (root.join("bin"), root.join("cache"));
        lay(&bin, &runtimes, &cache, &files, &|_| {}, &|| {}).unwrap();
        // Of the archive's two files, the cache has the required one and lacks the other.
        runtimes[2].required = false;
        std::fs::remove_file(cached(&cache, &runtimes[2].sha256)).unwrap();
        files.served.remove(&runtimes[1].url);
        let other = root.join("other");
        let done = lay(&other, &runtimes, &cache, &files, &|_| {}, &|| {}).unwrap();
        assert_eq!(done, laid(0, 2, 0));
        assert!(other.join("streamline/sl.interposer.dll").exists());
        assert!(!other.join("streamline/sl.common.dll").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_packages_list_reads_as_built() {
        let root = temp("read");
        let file = root.join("runtimes.json");
        std::fs::write(
            &file,
            "\u{feff}{\"format\":1,\"runtimes\":[\
             {\"name\":\"D3D12\",\"label\":\"Microsoft Direct3D 12 Agility SDK\",\"version\":\"1.620.2\",\
              \"required\":true,\"vendor\":\"any\",\"path\":\"D3D12/D3D12Core.dll\",\"sha256\":\"70a6\",\
              \"url\":\"https://api.nuget.org/x.nupkg\",\"archive\":{\"sha256\":\"7048\",\"entry\":\"build/native/bin/x64/D3D12Core.dll\"},\
              \"signer\":\"Microsoft Corporation\"},\
             {\"name\":\"DLSSRR\",\"label\":\"NVIDIA DLSS Ray Reconstruction\",\"version\":\"310.9.16\",\
              \"required\":false,\"vendor\":\"nvidia\",\"path\":\"dlss/nvngx_dlssd.dll\",\"sha256\":\"b494\",\
              \"url\":\"https://github.com/NVIDIA/DLSS/raw/x/nvngx_dlssd.dll\",\"signer\":\"NVIDIA Corporation\"}]}",
        )
        .unwrap();
        let manifest = read(&file).unwrap();
        assert_eq!(manifest.format, 1);
        assert_eq!(manifest.runtimes.len(), 2);
        assert!(manifest.runtimes[0].required);
        assert!(!manifest.runtimes[1].required);
        assert_eq!(manifest.runtimes[1].vendor.as_deref(), Some("nvidia"));
        // A path out of bin\ drops the list.
        std::fs::write(
            &file,
            "{\"format\":1,\"runtimes\":[{\"name\":\"X\",\"url\":\"https://x\",\"sha256\":\"a\",\"path\":\"../x.dll\"}]}",
        )
        .unwrap();
        assert!(read(&file).is_none());
        assert!(read(&root.join("none.json")).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn runtimes_are_fetched_once_checked_and_reused_across_builds() {
        let root = temp("fetch");
        let cache = root.join("cache");
        let (runtimes, files) = pinned(b"dlss 1", b"sl 1");
        let build_a = root.join("a/bin");
        let lay_in = |dir: &Path, runtimes: &[Runtime], files: &Files| {
            lay(dir, runtimes, &cache, files, &|_| {}, &|| {}).unwrap()
        };
        // Two downloads: the shared archive once for its two files.
        assert_eq!(lay_in(&build_a, &runtimes, &files), laid(2, 3, 0));
        assert_eq!(
            std::fs::read(build_a.join("dlss/nvngx_dlss.dll")).unwrap(),
            b"dlss 1"
        );
        assert_eq!(
            std::fs::read(build_a.join("streamline/sl.interposer.dll")).unwrap(),
            b"sl 1"
        );
        assert_eq!(
            std::fs::read(build_a.join("streamline/sl.common.dll")).unwrap(),
            b"common"
        );
        // Laid again: nothing to do.
        assert_eq!(lay_in(&build_a, &runtimes, &files), laid(0, 0, 3));
        // Another build with the same pins: from the cache, no download.
        let build_b = root.join("b/bin");
        assert_eq!(lay_in(&build_b, &runtimes, &files), laid(0, 3, 0));
        assert_eq!(files.asked.borrow().len(), 2);
        // A changed file in a build is laid again from the cache.
        std::fs::write(build_b.join("dlss/nvngx_dlss.dll"), b"patched").unwrap();
        assert_eq!(lay_in(&build_b, &runtimes, &files), laid(0, 1, 2));
        // A new pin is downloaded; only that one.
        let (newer, newer_files) = pinned(b"dlss 2", b"sl 1");
        assert_eq!(lay_in(&build_b, &newer, &newer_files), laid(1, 1, 2));
        assert_eq!(
            *newer_files.asked.borrow(),
            ["https://example.com/nvngx_dlss.dll"]
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_download_that_does_not_match_its_pin_is_refused_and_nothing_is_placed() {
        let root = temp("mismatch");
        let cache = root.join("cache");
        let target = root.join("r");
        let lay_in = |runtimes: &[Runtime], files: &Files| {
            lay(&target, runtimes, &cache, files, &|_| {}, &|| {}).unwrap_err()
        };
        let (runtimes, mut files) = pinned(b"dlss", b"sl");
        files
            .served
            .insert(runtimes[0].url.clone(), b"something else".to_vec());
        let error = lay_in(&runtimes[..1], &files);
        assert!(error.contains("DLSS 1.0"), "{error}");
        assert!(error.contains("does not match the SHA-256"), "{error}");
        assert!(!target.join("dlss/nvngx_dlss.dll").exists());
        assert_eq!(
            std::fs::read_dir(&cache).unwrap().count(),
            0,
            "nothing kept"
        );

        // The archive is not the one pinned: DLSS, fetched fine, is not placed either.
        let (runtimes, mut files) = pinned(b"dlss", b"sl");
        files.served.insert(
            runtimes[1].url.clone(),
            zip_of(&[("bin/x64/sl.interposer.dll", b"sl")]),
        );
        let error = lay_in(&runtimes, &files);
        assert!(error.contains("Streamline 1.0"), "{error}");
        assert!(
            !target.join("dlss/nvngx_dlss.dll").exists(),
            "nothing placed"
        );

        // A file in the archive that does not match its own pin.
        let (mut runtimes, files) = pinned(b"dlss", b"sl");
        runtimes[1].sha256 = sha(b"other");
        let error = lay_in(&runtimes[1..2], &files);
        assert!(
            error.contains("bin/x64/sl.interposer.dll in Streamline"),
            "{error}"
        );
        // A file the archive lacks.
        let (mut runtimes, files) = pinned(b"dlss", b"sl");
        runtimes[2].archive.as_mut().unwrap().entry = "bin/x64/missing.dll".into();
        let error = lay_in(&runtimes[2..], &files);
        assert!(
            error.contains("does not hold bin/x64/missing.dll"),
            "{error}"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A one-shot HTTP server on loopback answering each request with `status` and `body`.
    fn serve(status: &'static str, body: Vec<u8>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 4096];
                let _ = stream.read(&mut request);
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        url
    }

    #[test]
    fn the_publishers_answers_reach_the_player_as_clear_errors() {
        let root = temp("http");
        let http = Http {
            allow_loopback: true,
        };
        // A good answer is saved.
        let url = serve("200 OK", b"runtime bytes".to_vec());
        http.fetch(&url, &root.join("ok"), &|_| {}).unwrap();
        assert_eq!(std::fs::read(root.join("ok")).unwrap(), b"runtime bytes");
        // A publisher that lost the file: the runtime, the link and the answer are named.
        let url = serve("404 Not Found", Vec::new());
        let runtime = entry("FSR", &url, b"x", "fsr/x.dll", None);
        let error = lay(
            &root.join("r"),
            &[runtime],
            &root.join("cache"),
            &http,
            &|_| {},
            &|| {},
        )
        .unwrap_err();
        assert!(error.contains("FSR 1.0"), "{error}");
        assert!(error.contains(&url), "{error}");
        assert!(error.contains("HTTP 404"), "{error}");
        // The real one opens HTTPS links only.
        assert!(Http::new().fetch(&url, &root.join("no"), &|_| {}).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
