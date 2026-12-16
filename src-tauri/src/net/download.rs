// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adding a build from a download link: a direct file, a GitHub release, a folder listing, a
//! Google Drive or Dropbox share, or a JSON manifest (`{name, versions: [{version, files: {…}}]}`).
//!
//! [`probe`] looks at a link without downloading it all: the answer's status and headers, the
//! file's first bytes, and for ZIPs on servers that take ranges, the ZIP's own list of files and
//! its small text files (read through [`Remote`]). What it finds is an [`Offer`]: the files the
//! link gives, each with the clues ([`Clue`]) that say which graphics card maker it is made for,
//! and the one that fits this PC ([`decide`]) when the clues say so. Nothing is run.
//!
//! Only `http(s)` links on the open internet are taken: a link to this PC or a private network
//! is refused, also after a redirect ([`agent`] resolves names itself). No cookies or passwords
//! are sent. [`fetch`] downloads the chosen file with `release::save`, checking its size and
//! SHA-256 when known.
//!
//! What was installed is kept in the release record (`release::Record::source`), so Update asks
//! the link again for a newer version ([`current_tag`]).

use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;
use url::Url;

/// A download link and its files: connecting within 20 s, each read within 60 s, at most 10
/// redirects.
pub(crate) const LINK_HTTP: crate::net::http::Http =
    crate::net::http::Http::split(20, 60).redirects(10);

/// The largest download taken (as for a release).
pub(crate) const MAX_BYTES: u64 = 8 * 1024 * 1024 * 1024;
/// The largest manifest or web page read.
const MAX_PAGE: u64 = 2 * 1024 * 1024;
/// A text file inside a ZIP read for clues.
const MAX_TEXT: u64 = 1024 * 1024;
/// Files of a listing or a release looked at.
const MAX_FILES: usize = 12;
/// ZIPs looked inside per link.
const MAX_SCANNED: usize = 8;
/// The most bytes of a file's start read to tell what it is.
const SNIFF_BYTES: usize = 512;
/// The first kilobyte of a link asked for (a ranged GET) to tell what the file is.
const HEAD_BYTES: u64 = 1024;
/// The longest file name taken from a link, in characters.
const MAX_NAME_CHARS: usize = 120;
/// The longest manifest name or version kept, in characters.
const MAX_LABEL_CHARS: usize = 100;
/// The most file links taken from a web page (a folder listing).
const MAX_LISTED_LINKS: usize = 50;
/// The most text files (`Cargo.toml`s, READMEs) read inside a ZIP for clues.
const MAX_ZIP_TEXTS: usize = 10;
/// How deep in a ZIP a `Cargo.toml` is read for clues (folders down).
const CARGO_TOML_DEPTH: usize = 3;
/// How deep in a ZIP a README or notes file is read for clues (folders down).
const README_DEPTH: usize = 1;
/// How many of a ZIP's top folder levels count their names as clues.
const CLUE_FOLDER_LEVELS: usize = 2;
/// The most bytes of a `<file>.sha256` beside a download read.
const MAX_SUMS_BYTES: u64 = 4096;
/// A SHA-256 written as hex, in characters.
const SHA256_HEX_LEN: usize = 64;
/// The characters of an ETag or a SHA-256 kept as a file's version stamp.
const STAMP_CHARS: usize = 12;
/// The smallest ZIP: its end-of-central-directory record alone, in bytes.
const MIN_ZIP_BYTES: u64 = 22;
/// Bytes in a gigabyte, for sizes shown to the player.
const BYTES_PER_GB: f64 = 1e9;
/// How long asking a page whether it is a Git repository may take.
const GIT_PROBE_TIMEOUT: Duration = Duration::from_secs(8);
/// The largest GitHub API answer read for a release.
const MAX_API_BYTES: u64 = 4 * 1024 * 1024;
/// How many graphics card makers there are ([`Vendor`]): the length of a score.
const VENDOR_COUNT: usize = 3;

/// HTTP 200 OK.
const HTTP_OK: u16 = 200;
/// HTTP 206 Partial Content: the server answered a range.
const HTTP_PARTIAL_CONTENT: u16 = 206;
/// HTTP 401 Unauthorized.
const HTTP_UNAUTHORIZED: u16 = 401;
/// HTTP 403 Forbidden.
const HTTP_FORBIDDEN: u16 = 403;
/// HTTP 404 Not Found.
const HTTP_NOT_FOUND: u16 = 404;
/// HTTP 407 Proxy Authentication Required.
const HTTP_PROXY_AUTH: u16 = 407;
/// HTTP 410 Gone.
const HTTP_GONE: u16 = 410;
/// HTTP 451 Unavailable For Legal Reasons: GitHub's answer for a repository taken down.
const HTTP_LEGAL_REASONS: u16 = 451;

/// Shared address space (100.64.0.0/10, carrier-grade NAT): its first octet...
const SHARED_SPACE_FIRST: u8 = 100;
/// ...and the range of its second.
const SHARED_SPACE_SECOND: std::ops::Range<u8> = 64..128;
/// IPv6 unique local addresses (fc00::/7): the mask on the first segment and its value.
const UNIQUE_LOCAL_MASK: u16 = 0xfe00;
const UNIQUE_LOCAL_PREFIX: u16 = 0xfc00;
/// IPv6 link-local addresses (fe80::/10): the mask on the first segment and its value.
const LINK_LOCAL_MASK: u16 = 0xffc0;
const LINK_LOCAL_PREFIX: u16 = 0xfe80;

/// A GitHub file page's path: owner, repository, `blob`, branch, then the file.
const GITHUB_BLOB_AT: usize = 2;
const GITHUB_FILE_PAGE_MIN_SEGMENTS: usize = 5;
/// A repository page's path on a Git host: owner and name.
const REPO_PAGE_SEGMENTS: usize = 2;

/// How a file starts, by kind: ZIP (and an empty ZIP), MSI (OLE), ELF, and the archives the
/// launcher cannot unpack (7-Zip, RAR, gzip, bzip2, xz).
const ZIP_MAGIC: &[u8] = b"PK\x03\x04";
const EMPTY_ZIP_MAGIC: &[u8] = b"PK\x05\x06";
const MSI_MAGIC: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0];
const WINDOWS_PROGRAM_MAGIC: &[u8] = b"MZ";
const ELF_MAGIC: &[u8] = b"\x7FELF";
const SEVEN_ZIP_MAGIC: &[u8] = b"7z\xBC\xAF\x27\x1C";
const RAR_MAGIC: &[u8] = b"Rar!\x1A\x07";
const GZIP_MAGIC: &[u8] = &[0x1F, 0x8B];
const BZIP2_MAGIC: &[u8] = b"BZh";
const XZ_MAGIC: &[u8] = &[0xFD, b'7', b'z', b'X', b'Z'];

/// A percent escape in a link (`%20`), in bytes.
const PERCENT_ESCAPE_LEN: usize = 3;
/// `HH:MM` of a time, in characters.
const HOURS_MINUTES_LEN: usize = 5;

/// A graphics card maker a build can be made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Vendor {
    Nvidia,
    Amd,
    Intel,
}

impl Vendor {
    /// From the launcher's word for this PC's card (`nvidia`, `amd`, `intel`).
    pub(crate) fn from_word(word: Option<&str>) -> Option<Vendor> {
        match word? {
            "nvidia" => Some(Vendor::Nvidia),
            "amd" => Some(Vendor::Amd),
            "intel" => Some(Vendor::Intel),
            _ => None,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Where a clue was found, strongest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ClueKind {
    /// A maker's library in the ZIP (`nvngx_dlss.dll`).
    Dll,
    /// A maker's library named inside the program.
    Program,
    /// A crate or feature in a `Cargo.toml` (`dlss`, `fidelityfx`).
    Cargo,
    /// The file's or a folder's name.
    Name,
    /// The manifest's key for the file.
    Key,
    /// A README or notes naming the maker.
    Text,
}

impl ClueKind {
    fn weight(self) -> u32 {
        match self {
            ClueKind::Dll => 6,
            ClueKind::Program => 5,
            ClueKind::Cargo => 4,
            ClueKind::Name | ClueKind::Key => 3,
            ClueKind::Text => 2,
        }
    }
}

/// One sign that a file is made for a maker's cards. `detail` is what was found (a file name,
/// a word), shown as it is.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub(crate) struct Clue {
    pub vendor: Vendor,
    pub kind: ClueKind,
    pub detail: String,
}

/// What a file is, and so how it is installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Format {
    Zip,
    Program,
    Setup,
    Msi,
}

impl Format {
    pub(crate) fn kind(self) -> crate::build::release::Kind {
        match self {
            Format::Zip => crate::build::release::Kind::Zip,
            Format::Program => crate::build::release::Kind::Program,
            Format::Setup => crate::build::release::Kind::Setup,
            Format::Msi => crate::build::release::Kind::Msi,
        }
    }
}

/// A file a link offers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Candidate {
    /// The manifest's key for it (`nvidia`), when it came from one.
    pub key: Option<String>,
    pub name: String,
    pub url: String,
    pub size: Option<u64>,
    pub sha256: Option<String>,
    pub format: Format,
    /// The version it is: the manifest's or the release's, else the server's date for the file.
    pub version: Option<String>,
    /// A helper that comes with the build (a launcher, scripts), not the build itself.
    pub extra: bool,
    pub clues: Vec<Clue>,
    /// The card maker its clues point to, if one scores above the others.
    pub leans: Option<Vendor>,
}

/// How the file for this PC was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Decision {
    /// The link offers one file.
    Only,
    /// Its clues say it is made for this PC's card.
    Matched,
    /// None is made for this PC's card, and this one is made for no maker.
    Neutral,
    /// The clues do not tell: the player chooses.
    Unsure,
    /// The clues do not tell, and this one's name says it is the build for this PC's system and
    /// processor (release.rs's rule: the Windows 10 build only on Windows 10, x64 over 32-bit,
    /// a portable build before a setup).
    System,
}

/// What a download link gives.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Offer {
    /// A name for the project: the manifest's, else the file's.
    pub name: String,
    pub version: Option<String>,
    /// The link's server, for "Installed from".
    pub host: String,
    /// The link as given (after a share link is turned into its download link).
    pub link: String,
    pub files: Vec<Candidate>,
    pub chosen: Option<usize>,
    pub decision: Decision,
    /// This PC's card maker, when known.
    pub vendor: Option<Vendor>,
}

/// What a link is.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum Probed {
    /// A Git repository: added as before.
    Git,
    Download(Offer),
}

/// What a download project's release record keeps about where it came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Source {
    /// The link the player gave.
    pub link: String,
    pub host: String,
    /// The file taken: its manifest key, else its name.
    pub file: String,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
}

// ---- Links ----

/// Whether an address is this PC or a private network.
pub(crate) fn private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ipv4) => {
            let [first_octet, second_octet, ..] = ipv4.octets();
            ipv4.is_loopback()
                || ipv4.is_private()
                || ipv4.is_link_local()
                || ipv4.is_unspecified()
                || ipv4.is_broadcast()
                || ipv4.is_multicast()
                || first_octet == 0
                || (first_octet == SHARED_SPACE_FIRST
                    && SHARED_SPACE_SECOND.contains(&second_octet))
        }
        IpAddr::V6(ipv6) => {
            if let Some(ipv4) = ipv6.to_ipv4_mapped() {
                return private_ip(IpAddr::V4(ipv4));
            }
            let first = ipv6.segments()[0];
            ipv6.is_loopback()
                || ipv6.is_unspecified()
                || ipv6.is_multicast()
                || (first & UNIQUE_LOCAL_MASK) == UNIQUE_LOCAL_PREFIX
                || (first & LINK_LOCAL_MASK) == LINK_LOCAL_PREFIX
        }
    }
}

/// The link, if the launcher downloads from it: http(s), no password, not this PC or a
/// private network by its name. MEGA is refused (its files are encrypted for its own app).
pub(crate) fn checked(link: &str) -> Result<Url, String> {
    let url = Url::parse(link.trim())
        .map_err(|_| msg_str!("Only http and https links can be downloaded.").to_owned())?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(msg_str!("Only http and https links can be downloaded.").into());
    }
    let private = msg_str!(
        "That link points to this PC or a private network, which the launcher does not download from."
    );
    match url.host() {
        Some(url::Host::Ipv4(ip)) if private_ip(IpAddr::V4(ip)) => return Err(private.into()),
        Some(url::Host::Ipv6(ip)) if private_ip(IpAddr::V6(ip)) => return Err(private.into()),
        Some(url::Host::Domain(name)) => {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            if name == "localhost"
                || name.ends_with(".localhost")
                || name.ends_with(".local")
                || name.ends_with(".internal")
                || !name.contains('.')
            {
                return Err(private.into());
            }
            if name == "mega.nz" || name.ends_with(".mega.nz") || name == "mega.co.nz" {
                return Err(msg_str!(
                    "MEGA links need MEGA's own app: download the file there, then import it as a build ZIP."
                )
                .into());
            }
        }
        None => return Err(msg_str!("Only http and https links can be downloaded.").into()),
        _ => {}
    }
    Ok(url)
}

/// A share link turned into its download link: Google Drive's file page, Dropbox's `dl=0`,
/// GitHub's file page (`/blob/`). Other links stay as they are.
pub(crate) fn direct(url: &Url) -> Url {
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let segments: Vec<&str> = url.path_segments().map(|s| s.collect()).unwrap_or_default();
    if host == "drive.google.com" || host == "docs.google.com" {
        let id = match segments.as_slice() {
            ["file", "d", id, ..] => Some((*id).to_owned()),
            ["uc"] | ["open"] => url
                .query_pairs()
                .find(|(key, _)| key == "id")
                .map(|(_, value)| value.into_owned()),
            _ => None,
        };
        if let Some(id) = id.filter(|id| {
            id.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        }) {
            return Url::parse(&format!(
                "https://drive.usercontent.google.com/download?id={id}&export=download&confirm=t"
            ))
            .expect("a fixed link");
        }
    }
    if host == "www.dropbox.com" || host == "dropbox.com" {
        let mut url = url.clone();
        let pairs: Vec<(String, String)> = url
            .query_pairs()
            .filter(|(key, _)| key != "dl" && key != "raw")
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .chain([("dl".to_owned(), "1".to_owned())])
            .collect();
        url.query_pairs_mut().clear().extend_pairs(pairs);
        return url;
    }
    if host == "github.com"
        && segments.len() >= GITHUB_FILE_PAGE_MIN_SEGMENTS
        && segments[GITHUB_BLOB_AT] == "blob"
    {
        let mut url = url.clone();
        let path: Vec<&str> = segments
            .iter()
            .enumerate()
            .map(|(i, s)| if i == GITHUB_BLOB_AT { "raw" } else { s })
            .collect();
        url.set_path(&format!("/{}", path.join("/")));
        return url;
    }
    url.clone()
}

const FILE_EXTENSIONS: &[&str] = &["zip", "exe", "msi", "json", "appimage", "7z", "rar"];

fn extension(name: &str) -> Option<String> {
    let last = name.rsplit('/').next()?;
    let (_, ext) = last.rsplit_once('.')?;
    Some(ext.to_ascii_lowercase())
}

const GIT_HOSTS: &[&str] = &[
    "github.com",
    "gitlab.com",
    "codeberg.org",
    "bitbucket.org",
    "gitea.com",
    "git.sr.ht",
];

/// Google Drive and Dropbox: their pages are never a listing or a repository.
fn share_host(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    host.ends_with("drive.google.com")
        || host == "docs.google.com"
        || host == "dropbox.com"
        || host.ends_with(".dropbox.com")
}

/// Whether a link is a Git repository's page or clone link (not a file or a release on it).
pub(crate) fn is_git_page(url: &Url) -> bool {
    let path = url.path().trim_end_matches('/');
    if path.ends_with(".git") {
        return true;
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if !GIT_HOSTS.contains(&host.as_str()) {
        return false;
    }
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let file = segments.last().is_some_and(|last| {
        extension(last).is_some_and(|ext| FILE_EXTENSIONS.contains(&ext.as_str()) || ext == "gz")
    });
    let download_part = segments.iter().any(|segment| {
        matches!(
            *segment,
            "releases" | "archive" | "raw" | "blob" | "download" | "uploads"
        )
    });
    if segments.len() < REPO_PAGE_SEGMENTS || file || download_part {
        return false;
    }
    segments.len() == REPO_PAGE_SEGMENTS || segments.contains(&"tree") || segments.contains(&"src")
}

/// Whether a list project's link is a download (a file, a release, a share) rather than a
/// repository to clone. Looked at by its form only: nothing is asked online.
pub(crate) fn looks_like_download(link: &str) -> bool {
    let Ok(url) = Url::parse(link) else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https") || is_git_page(&url) {
        return false;
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if host.ends_with("drive.google.com")
        || host.ends_with("dropbox.com")
        || host == "drive.usercontent.google.com"
    {
        return true;
    }
    let path = url.path();
    extension(path).is_some_and(|ext| FILE_EXTENSIONS.contains(&ext.as_str()))
        || (GIT_HOSTS.contains(&host.as_str()) && path.contains("/releases"))
}

/// The proxy hosts set in the environment: the resolver lets these through (a local proxy).
fn proxy_hosts() -> Vec<String> {
    [
        "ALL_PROXY",
        "all_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "HTTP_PROXY",
        "http_proxy",
    ]
    .iter()
    .filter_map(|name| std::env::var(name).ok())
    .filter_map(|value| {
        Url::parse(&value)
            .ok()?
            .host_str()
            .map(str::to_ascii_lowercase)
    })
    .collect()
}

/// The agent for links: no cookies, redirects followed, and names resolved here so a redirect
/// to this PC or a private network is refused.
pub(crate) fn agent() -> ureq::Agent {
    let proxies = proxy_hosts();
    LINK_HTTP
        .builder()
        .resolver(move |netloc: &str| -> std::io::Result<Vec<SocketAddr>> {
            let addresses: Vec<SocketAddr> = netloc.to_socket_addrs()?.collect();
            let host = netloc
                .rsplit_once(':')
                .map_or(netloc, |(host, _)| host)
                .trim_matches(['[', ']'])
                .to_ascii_lowercase();
            if proxies.contains(&host) {
                return Ok(addresses);
            }
            if addresses.iter().any(|address| private_ip(address.ip())) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "private network address",
                ));
            }
            Ok(addresses)
        })
        .build()
}

/// The player's message for a failed request.
pub(crate) fn request_error(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(code @ (HTTP_UNAUTHORIZED | HTTP_FORBIDDEN | HTTP_PROXY_AUTH), _) => {
            msg!("The file needs a login or is not shared publicly (the server answered {code}).")
        }
        ureq::Error::Status(HTTP_NOT_FOUND | HTTP_GONE, _) => {
            msg_str!("Nothing was found at that link (the server answered 404).").into()
        }
        ureq::Error::Status(code, _) => msg!("The server answered {code} for that link."),
        ureq::Error::Transport(transport) => {
            if transport.to_string().contains("private network address") {
                msg_str!(
                    "That link points to this PC or a private network, which the launcher does not download from."
                )
                .into()
            } else {
                let error = transport.to_string();
                msg!("Could not reach that link: {error}")
            }
        }
    }
}

// ---- What a file is ----

/// The file name a `Content-Disposition` header gives.
pub(crate) fn disposition_name(header: &str) -> Option<String> {
    let mut plain = None;
    for part in header.split(';').map(str::trim) {
        if let Some(value) = part.strip_prefix("filename*=") {
            let value = value.trim_matches('"');
            let encoded = value.split_once("''").map_or(value, |(_, rest)| rest);
            let decoded = percent_decode(encoded);
            return safe_name(&decoded);
        }
        if let Some(value) = part.strip_prefix("filename=") {
            plain = safe_name(value.trim_matches('"'));
        }
    }
    plain
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + PERCENT_ESCAPE_LEN <= bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + PERCENT_ESCAPE_LEN]).unwrap_or("");
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                out.push(byte);
                i += PERCENT_ESCAPE_LEN;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A name safe to save a file under, from the last part of a path.
pub(crate) fn safe_name(name: &str) -> Option<String> {
    let last = name.rsplit(['/', '\\']).next()?.trim();
    let last: String = last.chars().take(MAX_NAME_CHARS).collect();
    crate::build::zip::valid_component(&last).then_some(last)
}

/// What the start of a file and its name say it is. An error names what is not supported.
pub(crate) fn classify(name: &str, content_type: &str, start: &[u8]) -> Result<Sniffed, String> {
    let ext = extension(name).unwrap_or_default();
    let content_type = content_type.to_ascii_lowercase();
    let text = String::from_utf8_lossy(&start[..start.len().min(SNIFF_BYTES)]).to_string();
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    let words = name.to_ascii_lowercase();
    let setup_name = ["setup", "install", "installer"]
        .iter()
        .any(|word| words.contains(word));
    let unsupported = || {
        let name = name.to_owned();
        msg!("{name} is a 7-Zip, RAR or tar archive, which the launcher cannot unpack. Use a ZIP, a program or a setup instead.")
    };
    if start.starts_with(ZIP_MAGIC) || start.starts_with(EMPTY_ZIP_MAGIC) {
        return Ok(Sniffed::File(Format::Zip));
    }
    if start.starts_with(MSI_MAGIC) {
        return Ok(Sniffed::File(Format::Msi));
    }
    if start.starts_with(WINDOWS_PROGRAM_MAGIC) {
        return Ok(Sniffed::File(if setup_name {
            Format::Setup
        } else {
            Format::Program
        }));
    }
    if start.starts_with(ELF_MAGIC) {
        return Ok(Sniffed::File(Format::Program));
    }
    if start.starts_with(SEVEN_ZIP_MAGIC)
        || start.starts_with(RAR_MAGIC)
        || start.starts_with(GZIP_MAGIC)
        || start.starts_with(BZIP2_MAGIC)
        || start.starts_with(XZ_MAGIC)
    {
        return Err(unsupported());
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') || content_type.contains("json") {
        return Ok(Sniffed::Json);
    }
    if trimmed.starts_with('<') || content_type.contains("html") {
        return Ok(Sniffed::Html);
    }
    match ext.as_str() {
        "zip" => Ok(Sniffed::File(Format::Zip)),
        "msi" => Ok(Sniffed::File(Format::Msi)),
        "exe" => Ok(Sniffed::File(if setup_name { Format::Setup } else { Format::Program })),
        "appimage" => Ok(Sniffed::File(Format::Program)),
        "7z" | "rar" | "gz" | "tgz" | "xz" | "bz2" => Err(unsupported()),
        _ => Err(msg_str!(
            "That link is not a file the launcher can install: it takes a ZIP, a program, a setup or a download manifest."
        )
        .into()),
    }
}

/// What a link's answer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sniffed {
    File(Format),
    Json,
    Html,
}

// ---- Manifests and pages ----

/// A manifest's name, latest version and files: `{name, versions: [{version, date, files:
/// {key: {name, url, sha256, size}}}]}` (also a single version at the top, or `files` as a list).
pub(crate) fn parse_manifest(
    body: &[u8],
    base: &Url,
) -> Option<(Option<String>, Option<String>, Vec<Candidate>)> {
    let json: serde_json::Value = serde_json::from_slice(body).ok()?;
    let name = json["name"].as_str().map(clean);
    let versions: Vec<&serde_json::Value> = match json["versions"].as_array() {
        Some(list) => list.iter().collect(),
        None => vec![&json],
    };
    let newest = versions
        .into_iter()
        .filter(|v| v["files"].is_object() || v["files"].is_array())
        .max_by(|first, second| {
            let key = |version: &serde_json::Value| {
                (
                    version["date"].as_str().unwrap_or_default().to_owned(),
                    version_parts(version["version"].as_str().unwrap_or_default()),
                )
            };
            key(first).cmp(&key(second))
        })?;
    let version = newest["version"].as_str().map(clean);
    let entries: Vec<(Option<String>, &serde_json::Value)> = match &newest["files"] {
        serde_json::Value::Object(map) => map.iter().map(|(k, v)| (Some(k.clone()), v)).collect(),
        serde_json::Value::Array(list) => list.iter().map(|v| (None, v)).collect(),
        _ => Vec::new(),
    };
    let files: Vec<Candidate> = entries
        .into_iter()
        .filter_map(|(key, file)| {
            let url = base.join(file["url"].as_str()?).ok()?;
            if !matches!(url.scheme(), "http" | "https") {
                return None;
            }
            let name = file["name"]
                .as_str()
                .and_then(safe_name)
                .or_else(|| url.path_segments()?.next_back().and_then(safe_name))?;
            let format = match classify(&name, "", &[]) {
                Ok(Sniffed::File(format)) => format,
                _ => return None,
            };
            let sha256 = file["sha256"]
                .as_str()
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| s.len() == SHA256_HEX_LEN && s.bytes().all(|b| b.is_ascii_hexdigit()));
            let extra = is_extra(key.as_deref().unwrap_or_default()) || is_extra(&name);
            let mut clues = name_clues(&name, ClueKind::Name);
            if let Some(key) = &key {
                clues.extend(name_clues(key, ClueKind::Key));
            }
            Some(Candidate {
                leans: None,
                key,
                name,
                url: url.to_string(),
                size: file["size"].as_u64(),
                sha256,
                format,
                version: version.clone(),
                extra,
                clues,
            })
        })
        .collect();
    Some((name, version, files))
}

fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(MAX_LABEL_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn version_parts(version: &str) -> Vec<u64> {
    version
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect()
}

/// A helper shipped beside the build (a launcher, scripts, tools), not offered by default.
fn is_extra(name: &str) -> bool {
    words_of(name).iter().any(|word| {
        matches!(
            word.as_str(),
            "launcher" | "scripts" | "script" | "tools" | "symbols" | "pdb" | "debug"
        )
    })
}

/// The links to files on a web page (a folder listing), as full links.
pub(crate) fn listing_links(base: &Url, html: &str) -> Vec<Url> {
    let mut found: Vec<Url> = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut at = 0;
    const HREF: &str = "href=";
    while let Some(start) = lower[at..].find(HREF) {
        let begin = at + start + HREF.len();
        let rest = &html[begin..];
        let (quote, rest) = match rest.chars().next() {
            Some(quote_mark @ ('"' | '\'')) => (Some(quote_mark), &rest[1..]),
            _ => (None, rest),
        };
        let end = match quote {
            Some(quote_mark) => rest.find(quote_mark),
            None => rest.find(|c: char| c.is_whitespace() || c == '>'),
        }
        .unwrap_or(rest.len());
        let href = rest[..end].replace("&amp;", "&");
        at = begin + end.max(1);
        let Ok(url) = base.join(href.trim()) else {
            continue;
        };
        let wanted = extension(url.path())
            .is_some_and(|ext| matches!(ext.as_str(), "zip" | "exe" | "msi" | "appimage"));
        if wanted && matches!(url.scheme(), "http" | "https") && !found.contains(&url) {
            found.push(url);
        }
        if found.len() >= MAX_LISTED_LINKS {
            break;
        }
    }
    found
}

// ---- Clues ----

fn words_of(text: &str) -> Vec<String> {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Words in a name, a path or a crate that mean a maker.
fn vendor_of_word(word: &str) -> Option<Vendor> {
    match word {
        "nvidia" | "nv" | "geforce" | "rtx" | "gtx" | "dlss" | "cuda" | "nvapi" | "nvngx"
        | "streamline" => Some(Vendor::Nvidia),
        "amd" | "radeon" | "rdna" | "fsr" | "fsr2" | "fsr3" | "fidelityfx" | "ags" | "rocm" => {
            Some(Vendor::Amd)
        }
        "intel" | "arc" | "xess" => Some(Vendor::Intel),
        _ => None,
    }
}

/// Clues in a file's name or a manifest's key.
pub(crate) fn name_clues(name: &str, kind: ClueKind) -> Vec<Clue> {
    let mut clues = Vec::new();
    for word in words_of(name) {
        if word == "nv" {
            continue;
        }
        if let Some(vendor) = vendor_of_word(&word) {
            push(
                &mut clues,
                vendor,
                kind,
                name.rsplit('/').next().unwrap_or(name),
            );
        }
    }
    clues
}

fn push(clues: &mut Vec<Clue>, vendor: Vendor, kind: ClueKind, detail: &str) {
    let clue = Clue {
        vendor,
        kind,
        detail: detail.to_owned(),
    };
    if !clues.contains(&clue) {
        clues.push(clue);
    }
}

/// A maker's library, by its file name.
fn vendor_of_library(file: &str) -> Option<Vendor> {
    let file = file.to_ascii_lowercase();
    if file.starts_with("nvngx")
        || (file.starts_with("sl.") && file.ends_with(".dll"))
        || file.starts_with("nvapi")
        || file.starts_with("nvcuda")
        || file.starts_with("cudart")
        || file.starts_with("nvlowlatency")
    {
        Some(Vendor::Nvidia)
    } else if file.starts_with("amd_fidelityfx")
        || file.starts_with("amd_ags")
        || file.starts_with("ffx_fsr")
        || file.starts_with("amdxc")
    {
        Some(Vendor::Amd)
    } else if file.starts_with("libxess") || file.starts_with("igxess") {
        Some(Vendor::Intel)
    } else {
        None
    }
}

/// Clues in a ZIP: the libraries and folders it holds (`names`), and its small text files
/// (`texts`: `Cargo.toml`s, READMEs), as `(path, text)`.
pub(crate) fn zip_clues(names: &[String], texts: &[(String, String)]) -> Vec<Clue> {
    let mut clues = Vec::new();
    for name in names {
        let file = name
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or(name);
        let lower = file.to_ascii_lowercase();
        if lower.ends_with(".dll") || lower.ends_with(".so") {
            if let Some(vendor) = vendor_of_library(&lower) {
                push(&mut clues, vendor, ClueKind::Dll, file);
            }
        }
        // A folder's name (`Whiplash-NVIDIA/`), the top two levels.
        let folders: Vec<&str> = name.split('/').collect();
        for folder in folders
            .iter()
            .take(folders.len().saturating_sub(1))
            .take(CLUE_FOLDER_LEVELS)
        {
            for word in words_of(folder) {
                if word == "nv" || word == "arc" {
                    continue;
                }
                if let Some(vendor) = vendor_of_word(&word) {
                    push(&mut clues, vendor, ClueKind::Name, &format!("{folder}/"));
                }
            }
        }
    }
    for (path, text) in texts {
        let file = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
        if file == "cargo.toml" {
            for word in cargo_words(text) {
                if matches!(word.as_str(), "nv" | "arc" | "ags") {
                    continue;
                }
                if let Some(vendor) = vendor_of_word(&word) {
                    push(&mut clues, vendor, ClueKind::Cargo, &word);
                }
            }
        } else {
            let lower = text.to_ascii_lowercase();
            let words = words_of(&lower);
            for (vendor, names) in [
                (Vendor::Nvidia, &["nvidia", "geforce", "rtx", "dlss"][..]),
                (Vendor::Amd, &["amd", "radeon", "rdna"][..]),
                (Vendor::Intel, &["xess"][..]),
            ] {
                for found in names.iter().filter(|n| words.iter().any(|w| w == *n)) {
                    push(&mut clues, vendor, ClueKind::Text, found);
                }
            }
            if lower.contains("intel arc") {
                push(&mut clues, Vendor::Intel, ClueKind::Text, "arc");
            }
        }
    }
    clues
}

/// The words of a `Cargo.toml` that name crates and features: keys and quoted values, split
/// at `-` and `_` too, not its comments or its description.
fn cargo_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty()
            || [
                "description",
                "authors",
                "repository",
                "homepage",
                "documentation",
                "keywords",
                "license",
                "readme",
            ]
            .iter()
            .any(|key| line.starts_with(key))
        {
            continue;
        }
        for word in words_of(line) {
            if !words.contains(&word) {
                words.push(word);
            }
        }
    }
    words
}

/// Clues in a program's bytes: the makers' libraries it names (its import table).
pub(crate) fn binary_clues(bytes: &[u8]) -> Vec<Clue> {
    let lower: Vec<u8> = bytes.iter().map(u8::to_ascii_lowercase).collect();
    let mut clues = Vec::new();
    for library in [
        "nvngx_dlss.dll",
        "nvapi64.dll",
        "sl.interposer.dll",
        "nvcuda.dll",
        "amd_ags_x64.dll",
        "amd_fidelityfx_dx12.dll",
        "amd_fidelityfx_vk.dll",
        "libxess.dll",
    ] {
        if lower
            .windows(library.len())
            .any(|w| w == library.as_bytes())
        {
            if let Some(vendor) = vendor_of_library(library) {
                push(&mut clues, vendor, ClueKind::Program, library);
            }
        }
    }
    clues
}

/// A file's score for each maker: its distinct clues' weights.
pub(crate) fn scores(clues: &[Clue]) -> [u32; VENDOR_COUNT] {
    let mut scores = [0; VENDOR_COUNT];
    for clue in clues {
        scores[clue.vendor.index()] += clue.kind.weight();
    }
    scores
}

/// The file for this PC's card maker, and how it was chosen. A file that leans to the maker
/// (scores for it above the others) and scores highest wins; with none, the one file made for no
/// maker; a tie or no clues leaves the choice to the player. Helpers ([`Candidate::extra`])
/// are passed over while there is anything else.
pub(crate) fn decide(files: &[Candidate], vendor: Option<Vendor>) -> (Option<usize>, Decision) {
    let main: Vec<usize> = (0..files.len()).filter(|&i| !files[i].extra).collect();
    let pool = if main.is_empty() {
        (0..files.len()).collect()
    } else {
        main
    };
    if pool.len() == 1 {
        return (Some(pool[0]), Decision::Only);
    }
    let score: Vec<[u32; VENDOR_COUNT]> = files.iter().map(|f| scores(&f.clues)).collect();
    if let Some(vendor) = vendor {
        let wanted = vendor.index();
        let leaning: Vec<usize> = pool
            .iter()
            .copied()
            .filter(|&i| {
                let file_score = score[i];
                file_score[wanted] > 0
                    && (0..VENDOR_COUNT)
                        .all(|other| other == wanted || file_score[other] < file_score[wanted])
            })
            .collect();
        if let Some(best) = leaning.iter().map(|&i| score[i][wanted]).max() {
            let top: Vec<usize> = leaning
                .into_iter()
                .filter(|&i| score[i][wanted] == best)
                .collect();
            return match top.as_slice() {
                [one] => (Some(*one), Decision::Matched),
                _ => (None, Decision::Unsure),
            };
        }
    }
    let neutral: Vec<usize> = pool
        .iter()
        .copied()
        .filter(|&i| score[i] == [0; VENDOR_COUNT])
        .collect();
    match neutral.as_slice() {
        [one] if pool.len() > neutral.len() => (Some(*one), Decision::Neutral),
        _ => (None, Decision::Unsure),
    }
}

/// The card maker `clues` point to: the one that scores above the others.
pub(crate) fn leaning(clues: &[Clue]) -> Option<Vendor> {
    let score = scores(clues);
    let best = (0..VENDOR_COUNT).max_by_key(|&i| score[i])?;
    (score[best] > 0 && (0..VENDOR_COUNT).all(|i| i == best || score[i] < score[best]))
        .then(|| [Vendor::Nvidia, Vendor::Amd, Vendor::Intel][best])
}

/// After [`decide`] left it to the player: when the files do not differ by card maker (all
/// lean the same way, or none does), the one whose name fits this PC's system and processor
/// best, if only one does.
pub(crate) fn by_system(files: &[Candidate], pc: &crate::build::release::Pc) -> Option<usize> {
    let main: Vec<usize> = (0..files.len()).filter(|&i| !files[i].extra).collect();
    let lean = files.get(*main.first()?)?.leans;
    if main.len() < 2 || main.iter().any(|&i| files[i].leans != lean) {
        return None;
    }
    let ranked: Vec<(usize, (u8, u8, u8))> = main
        .iter()
        .filter_map(|&i| Some((i, crate::build::release::rank(&files[i].name, pc)?.0)))
        .collect();
    let best = ranked.iter().map(|(_, rank)| *rank).min()?;
    match ranked
        .iter()
        .filter(|(_, rank)| *rank == best)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [(one, _)] => Some(*one),
        _ => None,
    }
}

/// The file to install: the one saved for the project (its key or name), else the one that
/// fits this PC.
pub(crate) fn pick<'a>(offer: &'a Offer, saved: Option<&str>) -> Option<&'a Candidate> {
    match saved {
        Some(saved) => offer
            .files
            .iter()
            .find(|f| f.key.as_deref() == Some(saved))
            .or_else(|| offer.files.iter().find(|f| f.name == saved)),
        None => offer.chosen.map(|i| &offer.files[i]),
    }
}

// ---- Reading a remote ZIP's list of files ----

/// A file on a server that takes ranges, read in blocks: enough for `zip` to read a ZIP's
/// list of files and a few small entries without downloading it.
pub(crate) struct Remote {
    agent: ureq::Agent,
    url: String,
    len: u64,
    pos: u64,
    blocks: std::collections::HashMap<u64, Vec<u8>>,
    requests: u32,
}

/// The size of a block of a [`Remote`] file read in one range request.
const BLOCK: u64 = 256 * 1024;
/// The most range requests one [`Remote`] file makes.
const MAX_REQUESTS: u32 = 24;

impl Remote {
    pub(crate) fn new(agent: ureq::Agent, url: String, len: u64) -> Remote {
        Remote {
            agent,
            url,
            len,
            pos: 0,
            blocks: Default::default(),
            requests: 0,
        }
    }

    fn block(&mut self, index: u64) -> std::io::Result<&[u8]> {
        if !self.blocks.contains_key(&index) {
            if self.requests >= MAX_REQUESTS {
                return Err(std::io::Error::other("too many range requests"));
            }
            self.requests += 1;
            let start = index * BLOCK;
            let end = (start + BLOCK).min(self.len) - 1;
            let response = self
                .agent
                .get(&self.url)
                .set("Range", &format!("bytes={start}-{end}"))
                .call()
                .map_err(std::io::Error::other)?;
            if response.status() != HTTP_PARTIAL_CONTENT {
                return Err(std::io::Error::other("the server does not take ranges"));
            }
            let mut bytes = Vec::new();
            response
                .into_reader()
                .take(end - start + 1)
                .read_to_end(&mut bytes)?;
            self.blocks.insert(index, bytes);
        }
        Ok(&self.blocks[&index])
    }
}

impl Read for Remote {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        let index = self.pos / BLOCK;
        let offset = (self.pos % BLOCK) as usize;
        let block = self.block(index)?;
        if offset >= block.len() {
            return Ok(0);
        }
        let count = (block.len() - offset).min(buf.len());
        buf[..count].copy_from_slice(&block[offset..offset + count]);
        self.pos += count as u64;
        Ok(count)
    }
}

impl Seek for Remote {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let pos = match to {
            SeekFrom::Start(at) => at as i128,
            SeekFrom::End(back) => self.len as i128 + back as i128,
            SeekFrom::Current(by) => self.pos as i128 + by as i128,
        };
        if pos < 0 {
            return Err(std::io::Error::other("seek before the start"));
        }
        self.pos = pos as u64;
        Ok(self.pos)
    }
}

/// The clues in a ZIP read through `reader` (a file here or a [`Remote`] one): its list of
/// files, and its `Cargo.toml`s and READMEs under 1 MB.
pub(crate) fn clues_in_zip<R: Read + Seek>(reader: R) -> Option<Vec<Clue>> {
    let mut zip = zip::ZipArchive::new(reader).ok()?;
    let names: Vec<String> = zip
        .file_names()
        .filter_map(Result::ok)
        .map(|name| name.into_owned())
        .collect();
    let mut wanted: Vec<&String> = names
        .iter()
        .filter(|name| {
            let depth = name.matches('/').count();
            let file = name.rsplit('/').next().unwrap_or(name).to_ascii_lowercase();
            (file == "cargo.toml" && depth <= CARGO_TOML_DEPTH)
                || (depth <= README_DEPTH
                    && (file.starts_with("readme")
                        || file.starts_with("notes")
                        || file.ends_with(".md")
                        || file.ends_with(".txt")))
        })
        .collect();
    // The top first: a workspace's own Cargo.toml says more than a crate's.
    wanted.sort_by_key(|name| name.matches('/').count());
    wanted.truncate(MAX_ZIP_TEXTS);
    let mut texts = Vec::new();
    for name in wanted {
        let Ok(mut entry) = zip.by_name(name) else {
            continue;
        };
        if entry.size() > MAX_TEXT {
            continue;
        }
        let mut text = String::new();
        if (&mut entry)
            .take(MAX_TEXT)
            .read_to_string(&mut text)
            .is_ok()
        {
            texts.push((name.clone(), text));
        }
    }
    Some(zip_clues(&names, &texts))
}

// ---- Asking the link ----

/// What the server says about a link, without its body.
#[derive(Clone, Debug, Default)]
struct Head {
    url: String,
    content_type: String,
    name: Option<String>,
    size: Option<u64>,
    ranges: bool,
    stamp: Option<String>,
    start: Vec<u8>,
}

/// The status and headers of `url`, and its first bytes: HEAD, then a ranged GET of the first
/// kilobyte (the start is needed for what the file is; a server that refuses HEAD answers it).
fn head(agent: &ureq::Agent, url: &str) -> Result<Head, String> {
    let mut head = Head {
        url: url.to_owned(),
        ..Head::default()
    };
    match agent.head(url).call() {
        Ok(response) => read_headers(&mut head, &response),
        Err(ureq::Error::Status(
            code @ (HTTP_UNAUTHORIZED | HTTP_FORBIDDEN | HTTP_NOT_FOUND | HTTP_GONE),
            response,
        )) => {
            // Some file hosts refuse HEAD only: the GET below says for sure.
            if code != HTTP_FORBIDDEN {
                return Err(request_error(ureq::Error::Status(code, response)));
            }
        }
        Err(ureq::Error::Status(_, _)) => {}
        Err(error) => return Err(request_error(error)),
    }
    let response = agent
        .get(url)
        .set("Range", &format!("bytes=0-{}", HEAD_BYTES - 1))
        .call()
        .map_err(request_error)?;
    let status = response.status();
    read_headers(&mut head, &response);
    if status == HTTP_PARTIAL_CONTENT {
        head.ranges = true;
        if let Some(total) = response
            .header("content-range")
            .and_then(|range| range.rsplit('/').next())
            .and_then(|total| total.trim().parse().ok())
        {
            head.size = Some(total);
        }
    }
    let mut start = Vec::new();
    response
        .into_reader()
        .take(HEAD_BYTES)
        .read_to_end(&mut start)
        .map_err(|error| msg!("Could not reach that link: {error}"))?;
    head.start = start;
    Ok(head)
}

fn read_headers(head: &mut Head, response: &ureq::Response) {
    head.url = response.get_url().to_owned();
    if let Some(kind) = response.header("content-type") {
        head.content_type = kind.to_owned();
    }
    if let Some(name) = response
        .header("content-disposition")
        .and_then(disposition_name)
    {
        head.name = Some(name);
    }
    if response.status() == HTTP_OK {
        if let Some(len) = response
            .header("content-length")
            .and_then(|l| l.parse().ok())
        {
            head.size = Some(len);
        }
    }
    if response
        .header("accept-ranges")
        .is_some_and(|r| r.contains("bytes"))
    {
        head.ranges = true;
    }
    let stamp = response
        .header("last-modified")
        .map(short_date)
        .or_else(|| {
            response.header("etag").map(|e| {
                e.trim_matches(['"', 'W', '/'])
                    .chars()
                    .take(STAMP_CHARS)
                    .collect()
            })
        });
    if stamp.is_some() {
        head.stamp = stamp;
    }
}

/// `Mon, 30 Nov 2026 08:54:39 GMT` as `2026-11-30 08:54`; anything else as it is.
pub(crate) fn short_date(date: &str) -> String {
    let parts: Vec<&str> = date.split_whitespace().collect();
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    if let [_, day, month, year, time, ..] = parts.as_slice() {
        if let Some(month_index) = MONTHS.iter().position(|name| name == month) {
            return format!(
                "{year}-{:02}-{:0>2} {}",
                month_index + 1,
                day,
                time.get(..HOURS_MINUTES_LEN).unwrap_or(time)
            );
        }
    }
    date.trim().to_owned()
}

/// Reads a whole small answer (a manifest, a page).
fn body(agent: &ureq::Agent, url: &str) -> Result<(String, Vec<u8>), String> {
    let response = agent.get(url).call().map_err(request_error)?;
    let final_url = response.get_url().to_owned();
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_PAGE)
        .read_to_end(&mut bytes)
        .map_err(|error| msg!("Could not reach that link: {error}"))?;
    Ok((final_url, bytes))
}

/// Google Drive's "can't scan this file for viruses" page: its form's download link.
fn drive_confirm(page: &str, base: &Url) -> Option<Url> {
    let form = &page[page.find("<form")?..];
    let action = attribute(form, "action")?;
    let mut url = base.join(&action.replace("&amp;", "&")).ok()?;
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut rest = &form[..form.find("</form>").unwrap_or(form.len())];
    while let Some(at) = rest.find("<input") {
        let tag_end = rest[at..].find('>').map_or(rest.len(), |end| at + end);
        let tag = &rest[at..tag_end];
        if let (Some(name), Some(value)) = (attribute(tag, "name"), attribute(tag, "value")) {
            pairs.push((name, value));
        }
        rest = &rest[tag_end..];
    }
    if pairs.is_empty() {
        return None;
    }
    url.query_pairs_mut().clear().extend_pairs(pairs);
    Some(url)
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let opening = format!("{name}=\"");
    let at = tag.find(&opening)? + opening.len();
    let end = tag[at..].find('"')?;
    Some(tag[at..at + end].to_owned())
}

/// Whether the link is a Git repository served over HTTP (its page may also link ZIPs).
fn serves_git(agent: &ureq::Agent, url: &Url) -> bool {
    let probe = format!(
        "{}/info/refs?service=git-upload-pack",
        url.as_str().trim_end_matches('/')
    );
    agent
        .get(&probe)
        .timeout(GIT_PROBE_TIMEOUT)
        .call()
        .is_ok_and(|response| {
            response
                .header("content-type")
                .is_some_and(|t| t.contains("git-upload-pack"))
        })
}

/// A GitHub release page (`/owner/name/releases`, `/releases/latest`, `/releases/tag/x`): its
/// downloads for this PC's system.
fn github_release(url: &Url) -> Option<Result<(String, Vec<Candidate>), String>> {
    if url.host_str() != Some("github.com") {
        return None;
    }
    let segments: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
    let tag = match segments.as_slice() {
        [_, _, "releases"] | [_, _, "releases", "latest"] => None,
        [_, _, "releases", "tag", tag] => Some((*tag).to_owned()),
        _ => return None,
    };
    let repo = format!("{}/{}", segments[0], segments[1]);
    let found = match &tag {
        None => crate::build::release::latest(&repo).map(|latest| {
            latest.ok_or_else(|| {
                msg_str!("Nothing was found at that link (the server answered 404).").to_owned()
            })
        }),
        Some(tag) => {
            let api = format!("https://api.github.com/repos/{repo}/releases/tags/{tag}");
            crate::net::github::get(&api, MAX_API_BYTES)
                .map_err(|error| match error {
                    crate::net::github::Error::Status(HTTP_LEGAL_REASONS) => {
                        crate::build::release::TAKEN_DOWN.to_owned()
                    }
                    _ => msg_str!("Nothing was found at that link (the server answered 404).")
                        .to_owned(),
                })
                .and_then(|body| crate::build::release::parse(&body))
                .map(Ok)
        }
    };
    let release = match found {
        Ok(Ok(release)) => release,
        Ok(Err(error)) | Err(error) => return Some(Err(error)),
    };
    let other_systems: &[&str] = if cfg!(windows) {
        &[
            "mac", "macos", "darwin", "osx", "linux", "appimage", "deb", "rpm",
        ]
    } else if cfg!(target_os = "macos") {
        &[
            "win", "windows", "win32", "win64", "linux", "appimage", "msvc",
        ]
    } else {
        &[
            "mac", "macos", "darwin", "osx", "win", "windows", "win32", "win64", "msvc",
        ]
    };
    let files = release
        .assets
        .into_iter()
        .filter(|asset| {
            !words_of(&asset.name)
                .iter()
                .any(|w| other_systems.contains(&w.as_str()))
        })
        .filter_map(|asset| {
            let format = match classify(&asset.name, "", &[]) {
                Ok(Sniffed::File(format)) => format,
                _ => return None,
            };
            Some(Candidate {
                leans: None,
                key: None,
                clues: name_clues(&asset.name, ClueKind::Name),
                extra: is_extra(&asset.name),
                sha256: asset
                    .digest
                    .as_deref()
                    .and_then(|d| d.strip_prefix("sha256:"))
                    .map(str::to_owned),
                size: (asset.size > 0).then_some(asset.size),
                version: Some(release.tag.clone()),
                url: asset.url,
                name: asset.name,
                format,
            })
        })
        .take(MAX_FILES)
        .collect();
    Some(Ok((release.tag, files)))
}

/// Looks at a link: a Git repository, or the files it offers and which fits this PC's card
/// (`vendor`). `scan` looks inside the ZIPs for clues (for the dialog); Install and Update
/// leave it off when the file is already chosen.
pub(crate) fn probe(
    link: &str,
    vendor: Option<Vendor>,
    os_build: Option<u32>,
    scan: bool,
) -> Result<Probed, String> {
    let given = checked(link)?;
    if is_git_page(&given) {
        return Ok(Probed::Git);
    }
    let url = direct(&given);
    let agent = agent();
    let host = given
        .host_str()
        .unwrap_or_default()
        .trim_start_matches("www.")
        .to_owned();
    let mut title = None;
    let mut version = None;
    let mut files: Vec<Candidate>;
    if let Some(release) = github_release(&url) {
        let (tag, found) = release?;
        version = Some(tag);
        files = found;
    } else {
        let mut head = head(&agent, url.as_str())?;
        let mut name = head
            .name
            .clone()
            .or_else(|| {
                Url::parse(&head.url)
                    .ok()?
                    .path_segments()?
                    .next_back()
                    .and_then(safe_name)
            })
            .unwrap_or_else(|| "download".to_owned());
        let mut sniffed = classify(&name, &head.content_type, &head.start)?;
        // Google Drive answers a large file with a page to confirm the download.
        if sniffed == Sniffed::Html && head.url.contains("google.com") {
            let (at, page) = body(&agent, &head.url)?;
            let page = String::from_utf8_lossy(&page).into_owned();
            let next = Url::parse(&at)
                .ok()
                .and_then(|base| drive_confirm(&page, &base))
                .ok_or_else(|| {
                    let code = HTTP_FORBIDDEN;
                    msg!("The file needs a login or is not shared publicly (the server answered {code}).")
                })?;
            head = self::head(&agent, next.as_str())?;
            name = head.name.clone().unwrap_or(name);
            sniffed = classify(&name, &head.content_type, &head.start)?;
        }
        match sniffed {
            Sniffed::File(format) => {
                let mut clues = name_clues(&name, ClueKind::Name);
                if format == Format::Program || format == Format::Setup {
                    clues.extend(binary_clues(&head.start));
                }
                files = vec![Candidate {
                    leans: None,
                    key: None,
                    extra: false,
                    clues,
                    sha256: None,
                    size: head.size,
                    version: head.stamp.clone(),
                    url: head.url.clone(),
                    name,
                    format,
                }];
            }
            Sniffed::Json => {
                let (at, bytes) = body(&agent, &head.url)?;
                let base = Url::parse(&at).map_err(|error| error.to_string())?;
                let (name, newest, found) = parse_manifest(&bytes, &base).ok_or_else(|| {
                    msg_str!("That link is not a file the launcher can install: it takes a ZIP, a program, a setup or a download manifest.").to_owned()
                })?;
                title = name;
                version = newest;
                files = found;
            }
            // A share host's page instead of its file: the file is gone, or not shared.
            Sniffed::Html if share_host(&given) => {
                return Err(msg_str!(
                    "The share link did not give a file: it may be wrong, removed, or not shared publicly."
                )
                .into());
            }
            Sniffed::Html => {
                if serves_git(&agent, &given) {
                    return Ok(Probed::Git);
                }
                let (at, bytes) = body(&agent, &head.url)?;
                let base = Url::parse(&at).map_err(|error| error.to_string())?;
                let links = listing_links(&base, &String::from_utf8_lossy(&bytes));
                if links.is_empty() {
                    return Err(msg_str!(
                        "That link is a web page, not a download or a Git repository."
                    )
                    .into());
                }
                files = Vec::new();
                for link in links.into_iter().take(MAX_FILES) {
                    if checked(link.as_str()).is_err() {
                        continue;
                    }
                    let Ok(head) = self::head(&agent, link.as_str()) else {
                        continue;
                    };
                    let name = head
                        .name
                        .clone()
                        .or_else(|| link.path_segments()?.next_back().and_then(safe_name))
                        .unwrap_or_else(|| "download".to_owned());
                    if let Ok(Sniffed::File(format)) =
                        classify(&name, &head.content_type, &head.start)
                    {
                        files.push(Candidate {
                            leans: None,
                            key: None,
                            extra: is_extra(&name),
                            clues: name_clues(&name, ClueKind::Name),
                            sha256: None,
                            size: head.size,
                            version: head.stamp.clone(),
                            url: head.url.clone(),
                            name,
                            format,
                        });
                    }
                }
            }
        }
    }
    if files.is_empty() {
        return Err(msg_str!("The link offers no file the launcher can install.").into());
    }
    if let Some(big) = files.iter().find(|f| f.size.is_some_and(|s| s > MAX_BYTES)) {
        let gigabytes = big.size.unwrap_or(0) as f64 / BYTES_PER_GB;
        let size = format!("{gigabytes:.1}");
        return Err(msg!(
            "The file is {size} GB, more than the 8 GB the launcher downloads."
        ));
    }
    // A sha256 beside the file (`file.zip.sha256`), when the server has one: checked on download.
    if files.len() == 1 && files[0].sha256.is_none() {
        let sums = format!("{}.sha256", files[0].url);
        if let Ok(response) = agent.get(&sums).call() {
            let mut text = String::new();
            let _ = response
                .into_reader()
                .take(MAX_SUMS_BYTES)
                .read_to_string(&mut text);
            if let Some(hex) = text
                .split_whitespace()
                .next()
                .filter(|s| s.len() == SHA256_HEX_LEN && s.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                files[0].sha256 = Some(hex.to_ascii_lowercase());
            }
        }
    }
    if scan && files.len() > 1 {
        for file in files
            .iter_mut()
            .filter(|f| f.format == Format::Zip)
            .take(MAX_SCANNED)
        {
            let Some(len) = file.size.filter(|&len| len > MIN_ZIP_BYTES) else {
                continue;
            };
            let remote = Remote::new(agent.clone(), file.url.clone(), len);
            if let Some(found) = clues_in_zip(remote) {
                for clue in found {
                    if !file.clues.contains(&clue) {
                        file.clues.push(clue);
                    }
                }
            }
        }
        for file in &mut files {
            file.clues.sort_by_key(|clue| clue.kind);
        }
    }
    for file in &mut files {
        file.leans = leaning(&file.clues);
    }
    let (mut chosen, mut decision) = decide(&files, vendor);
    if decision == Decision::Unsure {
        if let Some(one) = by_system(&files, &crate::build::release::Pc::this(os_build)) {
            (chosen, decision) = (Some(one), Decision::System);
        }
    }
    let name = title
        .or_else(|| chosen.map(|i| stem(&files[i].name)))
        .unwrap_or_else(|| stem(&files[0].name));
    Ok(Probed::Download(Offer {
        name,
        version: version.or_else(|| chosen.and_then(|i| files[i].version.clone())),
        host,
        link: given.to_string(),
        files,
        chosen,
        decision,
        vendor,
    }))
}

fn stem(name: &str) -> String {
    name.rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_owned()
}

/// The version the link offers now for the file in `source`, for Update. None when the link
/// cannot be asked or the file is gone.
pub(crate) fn current_tag(source: &Source) -> Option<String> {
    let Ok(Probed::Download(offer)) = probe(&source.link, None, None, false) else {
        return None;
    };
    let file = pick(&offer, Some(source.key.as_deref().unwrap_or(&source.file)))
        .or_else(|| (offer.files.len() == 1).then(|| &offer.files[0]))?;
    tag_of(file)
}

/// The version recorded for a file: the manifest's or release's, else the server's date.
pub(crate) fn tag_of(file: &Candidate) -> Option<String> {
    file.version.clone().or_else(|| {
        file.sha256
            .as_ref()
            .map(|sha| sha[..STAMP_CHARS].to_owned())
    })
}

/// Downloads `file` to `to`, checking its size and SHA-256 when known; returns its SHA-256.
pub(crate) fn fetch(file: &Candidate, to: &Path, say: &dyn Fn(String)) -> Result<String, String> {
    checked(&file.url)?;
    let response = agent().get(&file.url).call().map_err(request_error)?;
    let size = file.size.or_else(|| {
        response
            .header("content-length")
            .and_then(|l| l.parse().ok())
    });
    if size.is_some_and(|size| size > MAX_BYTES) {
        let size = format!("{:.1}", size.unwrap_or(0) as f64 / BYTES_PER_GB);
        return Err(msg!(
            "The file is {size} GB, more than the 8 GB the launcher downloads."
        ));
    }
    let hex = crate::build::release::save(response, &file.name, size, MAX_BYTES, to, say)?;
    if let Some(expected) = &file.sha256 {
        if !sha_matches(expected, &hex) {
            let _ = std::fs::remove_file(to);
            return Err(msg_str!(
                "The download does not match its SHA-256 checksum, so it was not used."
            )
            .into());
        }
    }
    Ok(hex)
}

pub(crate) fn sha_matches(expected: &str, got: &str) -> bool {
    expected.trim().eq_ignore_ascii_case(got.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, clues: Vec<Clue>) -> Candidate {
        Candidate {
            leans: None,
            key: None,
            name: name.into(),
            url: format!("https://example.com/{name}"),
            size: Some(1),
            sha256: None,
            format: Format::Zip,
            version: None,
            extra: is_extra(name),
            clues,
        }
    }

    #[test]
    fn private_and_local_links_are_refused() {
        for link in [
            "http://localhost/a.zip",
            "http://127.0.0.1/a.zip",
            "https://10.0.0.5/a.zip",
            "https://192.168.1.2/a.zip",
            "https://172.16.0.1/a.zip",
            "https://169.254.1.1/a.zip",
            "https://100.64.0.1/a.zip",
            "https://[::1]/a.zip",
            "https://[fd00::1]/a.zip",
            "https://[::ffff:10.0.0.1]/a.zip",
            "https://nas.local/a.zip",
            "https://intranet/a.zip",
            "ftp://example.com/a.zip",
            "file:///C:/a.zip",
            "https://user:pass@example.com/a.zip",
        ] {
            assert!(checked(link).is_err(), "{link}");
        }
        assert!(checked("https://mega.nz/file/abc#key")
            .unwrap_err()
            .contains("MEGA"));
        assert!(checked("https://files.zortos.me/whiplash/index.json").is_ok());
        assert!(checked("http://8.8.8.8/a.zip").is_ok());
    }

    #[test]
    fn share_links_become_download_links() {
        let drive = |link: &str| direct(&Url::parse(link).unwrap()).to_string();
        assert_eq!(
            drive("https://drive.google.com/file/d/1AbC-d_E/view?usp=sharing"),
            "https://drive.usercontent.google.com/download?id=1AbC-d_E&export=download&confirm=t"
        );
        assert_eq!(
            drive("https://drive.google.com/open?id=XYZ123"),
            "https://drive.usercontent.google.com/download?id=XYZ123&export=download&confirm=t"
        );
        assert_eq!(
            drive("https://www.dropbox.com/scl/fi/abc/build.zip?rlkey=k&dl=0"),
            "https://www.dropbox.com/scl/fi/abc/build.zip?rlkey=k&dl=1"
        );
        assert_eq!(
            drive("https://github.com/o/r/blob/main/dist/build.zip"),
            "https://github.com/o/r/raw/main/dist/build.zip"
        );
        assert_eq!(
            drive("https://example.com/a.zip"),
            "https://example.com/a.zip"
        );
    }

    #[test]
    fn repositories_and_downloads_are_told_apart() {
        let git = |link: &str| is_git_page(&Url::parse(link).unwrap());
        assert!(git("https://github.com/owner/project"));
        assert!(git("https://codeberg.org/owner/project.git"));
        assert!(git(
            "https://github.com/owner/project/tree/main/Whiplash-NVIDIA"
        ));
        assert!(git("https://git.example.org/team/project.git"));
        assert!(!git(
            "https://github.com/o/r/releases/download/v1/build.zip"
        ));
        assert!(!git("https://github.com/o/r/archive/refs/heads/main.zip"));
        assert!(!git("https://codeberg.org/o/r/archive/main.zip"));
        assert!(!git("https://gitlab.com/o/r/-/archive/main/r-main.zip"));
        assert!(!git("https://github.com/o/r/releases/latest"));
        assert!(looks_like_download(
            "https://files.zortos.me/whiplash/index.json"
        ));
        assert!(looks_like_download(
            "https://github.com/o/r/releases/download/v1/build.zip"
        ));
        assert!(looks_like_download(
            "https://drive.google.com/file/d/abc/view"
        ));
        assert!(looks_like_download(
            "https://github.com/o/r/releases/latest"
        ));
        assert!(!looks_like_download("https://github.com/owner/project"));
        assert!(!looks_like_download("https://codeberg.org/owner/project"));
        assert!(!looks_like_download("owner/project"));
    }

    #[test]
    fn files_are_known_by_their_first_bytes_then_their_names() {
        let file = |name, kind, start: &[u8]| classify(name, kind, start);
        assert_eq!(
            file("x", "", b"PK\x03\x04rest"),
            Ok(Sniffed::File(Format::Zip))
        );
        assert_eq!(
            file("Game.exe", "application/octet-stream", b"MZ\x90\0"),
            Ok(Sniffed::File(Format::Program))
        );
        assert_eq!(
            file("Game_1.0_x64-setup.exe", "", b"MZ"),
            Ok(Sniffed::File(Format::Setup))
        );
        assert_eq!(
            file("a.msi", "", &[0xD0, 0xCF, 0x11, 0xE0]),
            Ok(Sniffed::File(Format::Msi))
        );
        assert_eq!(
            file("index.json", "application/json", b"{\"name\":1}"),
            Ok(Sniffed::Json)
        );
        assert_eq!(
            file("x", "text/html; charset=utf-8", b"<!doctype html>"),
            Ok(Sniffed::Html)
        );
        assert_eq!(file("a.zip", "", b""), Ok(Sniffed::File(Format::Zip)));
        assert!(file("a.7z", "", b"7z\xBC\xAF\x27\x1C")
            .unwrap_err()
            .contains("7-Zip"));
        assert!(file("a.rar", "", b"Rar!\x1A\x07\0")
            .unwrap_err()
            .contains("RAR"));
        assert!(file("a.bin", "application/octet-stream", b"\0\0\0").is_err());
        assert_eq!(
            disposition_name("attachment; filename=\"Whiplash NV.zip\""),
            Some("Whiplash NV.zip".into())
        );
        assert_eq!(
            disposition_name("attachment; filename=x.zip; filename*=UTF-8''Build%20%C3%A9.zip"),
            Some("Build é.zip".into())
        );
        assert_eq!(
            disposition_name("attachment; filename=\"../../evil.exe\""),
            Some("evil.exe".into())
        );
        assert_eq!(
            short_date("Mon, 30 Nov 2026 08:54:39 GMT"),
            "2026-11-30 08:54"
        );
    }

    const MANIFEST: &str = r#"{
        "name": "Whiplash source mirror",
        "versions": [
          {"version": "2026.11.01", "date": "2026-11-01", "files": {"nvidia": {"name": "old.zip", "url": "https://x.example/old.zip"}}},
          {"version": "2026.11.30", "date": "2026-11-30", "files": {
            "nvidia": {"name": "whiplash-nvidia-source.zip", "url": "2026.11.30/whiplash-nvidia-source.zip", "sha256": "7E73B51EEE094225E1A9FD2A3ACF89557B5BBC3DBA7C24E4ABD5B880662F36BF", "size": 3470847},
            "amd": {"name": "whiplash-amd-source.zip", "url": "https://files.zortos.me/whiplash/2026.11.30/whiplash-amd-source.zip", "sha256": "fd915f09763d0aae072e6ca3af4490d22b74abf20e59ddecf21eac5c24588b15", "size": 2362731},
            "launcher": {"name": "whiplash-launcher-source.zip", "url": "https://files.zortos.me/whiplash/2026.11.30/whiplash-launcher-source.zip", "size": 611704}
          }}
        ]
    }"#;

    #[test]
    fn a_manifest_gives_its_newest_files_and_the_card_picks_one() {
        let base = Url::parse("https://files.zortos.me/whiplash/index.json").unwrap();
        let (name, version, files) = parse_manifest(MANIFEST.as_bytes(), &base).unwrap();
        assert_eq!(name.as_deref(), Some("Whiplash source mirror"));
        assert_eq!(version.as_deref(), Some("2026.11.30"));
        assert_eq!(files.len(), 3);
        let nvidia = files
            .iter()
            .find(|f| f.key.as_deref() == Some("nvidia"))
            .unwrap();
        assert_eq!(
            nvidia.url,
            "https://files.zortos.me/whiplash/2026.11.30/whiplash-nvidia-source.zip"
        );
        assert_eq!(
            nvidia.sha256.as_deref(),
            Some("7e73b51eee094225e1a9fd2a3acf89557b5bbc3dba7c24e4abd5b880662f36bf")
        );
        assert!(
            files
                .iter()
                .find(|f| f.key.as_deref() == Some("launcher"))
                .unwrap()
                .extra
        );
        let chosen = |vendor| {
            let (i, decision) = decide(&files, vendor);
            (i.map(|i| files[i].key.clone().unwrap()), decision)
        };
        assert_eq!(
            chosen(Some(Vendor::Nvidia)),
            (Some("nvidia".into()), Decision::Matched)
        );
        assert_eq!(
            chosen(Some(Vendor::Amd)),
            (Some("amd".into()), Decision::Matched)
        );
        // An Intel card: neither is made for it and neither is neutral, so the player chooses.
        assert_eq!(chosen(Some(Vendor::Intel)), (None, Decision::Unsure));
        assert_eq!(chosen(None), (None, Decision::Unsure));
    }

    #[test]
    fn what_is_inside_a_zip_says_its_maker_without_names() {
        let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let nvidia_zip = zip_clues(
            &names(&[
                "build/game.exe",
                "build/nvngx_dlss.dll",
                "build/sl.interposer.dll",
            ]),
            &[],
        );
        assert_eq!(scores(&nvidia_zip), [12, 0, 0]);
        assert!(nvidia_zip
            .iter()
            .any(|c| c.kind == ClueKind::Dll && c.detail == "nvngx_dlss.dll"));
        let amd_zip = zip_clues(
            &names(&["game.exe", "amd_fidelityfx_dx12.dll", "amd_ags_x64.dll"]),
            &[],
        );
        assert_eq!(scores(&amd_zip)[1], 12);
        let cargo = "[package]\nname = \"victory-gpu\"\ndescription = \"works with nvidia and amd\"\n[features]\ndefault = [\"fsr\"]\n[dependencies]\nfidelityfx-sys = \"1\"\n";
        let cargo_zip = zip_clues(
            &names(&["Cargo.toml", "crates/gpu/Cargo.toml"]),
            &[("crates/gpu/Cargo.toml".into(), cargo.into())],
        );
        assert_eq!(scores(&cargo_zip), [0, 4 + 4, 0], "{cargo_zip:?}");
        let readme = zip_clues(
            &names(&["README.md"]),
            &[("README.md".into(), "Needs an RTX card (NVIDIA).".into())],
        );
        assert_eq!(scores(&readme), [4, 0, 0]);
        let xess = zip_clues(&names(&["bin/libxess.dll"]), &[]);
        assert_eq!(scores(&xess), [0, 0, 6]);
        // A folder named for the maker counts as nvidia_zip name.
        let folder = zip_clues(&names(&["Whiplash-AMD/Cargo.toml"]), &[]);
        assert_eq!(scores(&folder), [0, 3, 0]);

        let files = vec![
            file("build-nvidia_zip.zip", nvidia_zip),
            file("build-amd_zip.zip", amd_zip),
            file("build-c.zip", Vec::new()),
        ];
        assert_eq!(
            decide(&files, Some(Vendor::Nvidia)),
            (Some(0), Decision::Matched)
        );
        assert_eq!(
            decide(&files, Some(Vendor::Amd)),
            (Some(1), Decision::Matched)
        );
        // Nothing for Intel: the build made for no maker fits.
        assert_eq!(
            decide(&files, Some(Vendor::Intel)),
            (Some(2), Decision::Neutral)
        );
    }

    #[test]
    fn a_tie_or_no_clues_leaves_the_choice_to_the_player() {
        let nvidia_clue = |detail: &str| Clue {
            vendor: Vendor::Nvidia,
            kind: ClueKind::Name,
            detail: detail.into(),
        };
        let tied = vec![
            file("a.zip", vec![nvidia_clue("a")]),
            file("b.zip", vec![nvidia_clue("b")]),
        ];
        assert_eq!(
            decide(&tied, Some(Vendor::Nvidia)),
            (None, Decision::Unsure)
        );
        let blank = vec![file("a.zip", Vec::new()), file("b.zip", Vec::new())];
        assert_eq!(
            decide(&blank, Some(Vendor::Nvidia)),
            (None, Decision::Unsure)
        );
        // One file and a helper: the file, whatever the card.
        let one = vec![
            file("game.zip", Vec::new()),
            file("game-launcher.zip", Vec::new()),
        ];
        assert_eq!(decide(&one, Some(Vendor::Amd)), (Some(0), Decision::Only));
        // Mixed clues: a README that names both makers does not make it an AMD build.
        let mixed = zip_clues(
            &["x/amd_ags_x64.dll".to_string()],
            &[("README.md".into(), "Runs on NVIDIA and AMD".into())],
        );
        let files = vec![file("x.zip", mixed), file("y.zip", vec![nvidia_clue("y")])];
        assert_eq!(
            decide(&files, Some(Vendor::Amd)),
            (Some(0), Decision::Matched)
        );
    }

    #[test]
    fn a_release_s_builds_for_windows_10_and_11_are_told_apart_by_the_system() {
        let release = vec![
            file("FurrVI-Win10_1.0.14_x64-setup.exe", Vec::new()),
            file("FurrVI_1.0.14_x64-setup.exe", Vec::new()),
            file("FurrVI_1.0.14_arm64-setup.exe", Vec::new()),
        ];
        assert_eq!(
            decide(&release, Some(Vendor::Nvidia)),
            (None, Decision::Unsure)
        );
        let pc = |windows10| crate::build::release::Pc {
            os: crate::build::release::Os::Windows,
            arm: false,
            windows10,
        };
        assert_eq!(by_system(&release, &pc(false)), Some(1));
        assert_eq!(by_system(&release, &pc(true)), Some(0));
        // Files for different card makers are not told apart by their system.
        let mut makers = vec![
            file("game-nvidia.zip", Vec::new()),
            file("game-amd.zip", Vec::new()),
        ];
        makers[0].leans = Some(Vendor::Nvidia);
        makers[1].leans = Some(Vendor::Amd);
        assert_eq!(by_system(&makers, &pc(false)), None);
        // Two files the rule ranks the same: still the player's choice.
        let same = vec![file("a.zip", Vec::new()), file("b.zip", Vec::new())];
        assert_eq!(by_system(&same, &pc(false)), None);
    }

    #[test]
    fn a_file_s_clues_say_which_maker_it_leans_to() {
        let amd = name_clues("whiplash-amd-source.zip", ClueKind::Name);
        assert_eq!(leaning(&amd), Some(Vendor::Amd));
        assert_eq!(leaning(&[]), None);
        let both = zip_clues(&[], &[("README.md".into(), "NVIDIA or AMD".into())]);
        assert_eq!(leaning(&both), None);
    }

    #[test]
    fn a_program_s_libraries_are_read_from_its_bytes() {
        let bytes = b"MZ....KERNEL32.dll\0nvapi64.dll\0NVNGX_DLSS.DLL\0";
        let clues = binary_clues(bytes);
        assert_eq!(scores(&clues), [10, 0, 0]);
    }

    #[test]
    fn a_folder_listing_gives_its_files() {
        let base = Url::parse("https://example.com/builds/").unwrap();
        let page = r#"<a href="../">..</a> <a href="game-nvidia.zip">x</a> <a href='https://cdn.example.com/game-amd.zip?x=1&amp;y=2'>y</a> <a href=readme.txt>r</a> <a href="game-nvidia.zip">again</a>"#;
        let links: Vec<String> = listing_links(&base, page)
            .iter()
            .map(Url::to_string)
            .collect();
        assert_eq!(
            links,
            [
                "https://example.com/builds/game-nvidia.zip",
                "https://cdn.example.com/game-amd.zip?x=1&y=2"
            ]
        );
    }

    #[test]
    fn google_drive_s_confirm_page_gives_its_download() {
        let page = r#"<html><form id="download-form" action="https://drive.usercontent.google.com/download" method="get"><input type="hidden" name="id" value="ABC"><input type="hidden" name="export" value="download"><input type="hidden" name="confirm" value="t"><input type="hidden" name="uuid" value="u-1"></form></html>"#;
        let base = Url::parse("https://drive.usercontent.google.com/download?id=ABC").unwrap();
        assert_eq!(
            drive_confirm(page, &base).unwrap().as_str(),
            "https://drive.usercontent.google.com/download?id=ABC&export=download&confirm=t&uuid=u-1"
        );
    }

    #[test]
    fn a_saved_choice_is_found_by_key_then_name() {
        let mut files = vec![file("a.zip", Vec::new()), file("b.zip", Vec::new())];
        files[1].key = Some("amd".into());
        let offer = Offer {
            name: "x".into(),
            version: None,
            host: "example.com".into(),
            link: "https://example.com/".into(),
            files,
            chosen: None,
            decision: Decision::Unsure,
            vendor: None,
        };
        assert_eq!(pick(&offer, Some("amd")).unwrap().name, "b.zip");
        assert_eq!(pick(&offer, Some("a.zip")).unwrap().name, "a.zip");
        assert!(pick(&offer, Some("c.zip")).is_none());
        assert!(pick(&offer, None).is_none());
        assert!(sha_matches("ABCDEF", "abcdef"));
        assert!(!sha_matches("abcdef", "abcdee"));
    }

    /// The real manifest: run once with `cargo test --locked -- --ignored whiplash`.
    #[test]
    #[ignore]
    fn whiplash_s_manifest_downloads_and_checks_out() {
        let Probed::Download(offer) = probe(
            "https://files.zortos.me/whiplash/index.json",
            Some(Vendor::Nvidia),
            None,
            true,
        )
        .unwrap() else {
            panic!("not a download");
        };
        eprintln!("{offer:#?}");
        let file = pick(&offer, None).expect("a choice for NVIDIA");
        assert_eq!(file.key.as_deref(), Some("nvidia"));
        let dir = std::env::temp_dir().join(format!("vil-download-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let to = dir.join(&file.name);
        let hex = fetch(file, &to, &|line| eprintln!("{line}")).unwrap();
        eprintln!("sha256 {hex}");
        assert_eq!(
            hex,
            "7e73b51eee094225e1a9fd2a3acf89557b5bbc3dba7c24e4abd5b880662f36bf"
        );
        let found = crate::build::zip::extract(&to, &dir.join("x"), &[]).unwrap();
        eprintln!("extracted: {found:?}");
        assert_eq!(found, crate::build::zip::Extracted::Source);
        // A wrong checksum is refused and the file removed.
        let mut wrong = file.clone();
        wrong.sha256 = Some("0".repeat(SHA256_HEX_LEN));
        let bad = dir.join("bad.zip");
        assert!(fetch(&wrong, &bad, &|_| {})
            .unwrap_err()
            .contains("SHA-256"));
        assert!(!bad.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
