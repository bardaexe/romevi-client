// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Installing a project from its GitHub release when its source cannot be built here.
//!
//! Some listed projects are not Rust source the launcher can build with Cargo alone: a repo
//! with no `Cargo.toml` at all, or a Tauri app (FurrVI) whose bundle takes files from outside
//! the repo, or whose web front end npm builds first. Their makers ship ready-made downloads on
//! the repo's latest release, so Install takes the release instead:
//!
//! - a ZIP is unpacked and its program found as an imported build ZIP's is (`build_zip.rs`);
//! - a lone program (a portable `.exe`, an AppImage) is kept as it is;
//! - a Windows setup (NSIS, Inno Setup or MSI) runs quietly into the project's install folder,
//!   and the program it put there is the one Play starts.
//!
//! The launcher tells from the checkout, before compiling, when the source cannot be built
//! ([`unbuildable`]), and from the build log when Cargo failed in a way only the release can
//! get round ([`build_needs_release`]). What was installed is recorded in [`RECORD`] beside the
//! build, so Update looks at the newest release again (not at the repo's commits) and Uninstall
//! runs the setup's own uninstaller.
//!
//! The download is chosen by [`choose`]; its notes say the rule.

use crate::net::github::Error;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

/// The latest release's lookup: the whole request within 20 s, no redirects.
pub(crate) const LOOKUP_HTTP: crate::net::http::Http =
    crate::net::http::Http::total(20).redirects(0);
/// A release's asset: connecting within 30 s, then each read within 120 s.
pub(crate) const ASSET_HTTP: crate::net::http::Http = crate::net::http::Http::split(30, 120);

/// The record of a release install, in the project's install folder.
pub(crate) const RECORD: &str = "release.json";
/// The folder in the project's install folder that holds the download and what it installed.
/// Not `release`: Cargo's release profile writes there.
pub(crate) const FOLDER: &str = "from-release";
/// The largest download taken.
const MAX_BYTES: u64 = 8 * 1024 * 1024 * 1024;
/// The largest GitHub answer or page read, in bytes.
const MAX_PAGE_BYTES: u64 = 4 * 1024 * 1024;
/// The first Windows 11 build: lower ones are Windows 10.
const WINDOWS_11_FIRST_BUILD: u32 = 22000;
/// HTTP statuses: 404 Not Found and 451 Unavailable For Legal Reasons (a DMCA takedown).
const HTTP_NOT_FOUND: u16 = 404;
const HTTP_LEGAL_REASONS: u16 = 451;
/// HTTP's redirect statuses.
const HTTP_REDIRECTS: std::ops::Range<u16> = 300..400;
/// A SHA-256 written as hex, in characters.
const SHA256_HEX_LEN: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Asset {
    pub name: String,
    /// `github.com`'s download link (not the API's, which the API's limit counts).
    pub url: String,
    /// Bytes; 0 when not known (read from github.com's pages, not the API).
    pub size: u64,
    /// GitHub's `sha256:<hex>`, when it gives one.
    pub digest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Release {
    pub tag: String,
    pub assets: Vec<Asset>,
}

/// What a download is, and so how it is installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    /// A ZIP with the program inside.
    Zip,
    /// The program itself: a portable `.exe`, an AppImage.
    Program,
    /// A Windows setup program (NSIS or Inno Setup).
    Setup,
    /// A Windows Installer package.
    Msi,
    /// A ready-made program in the repo's own files (no release): it runs from the checkout,
    /// and updates come from the repo's commits as for a build.
    Repo,
    /// A source tree from a download link (download.rs), built as a repo is; updates come from
    /// the link.
    Source,
}

/// What the launcher installed from a release, written to [`RECORD`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Record {
    pub tag: String,
    pub asset: String,
    pub kind: Kind,
    /// Installed from a download link, not a GitHub release (download.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<crate::net::download::Source>,
}

pub(crate) fn read(target: &Path) -> Option<Record> {
    serde_json::from_slice(&std::fs::read(target.join(RECORD)).ok()?).ok()
}

pub(crate) fn write(target: &Path, record: &Record) -> Result<(), String> {
    let path = target.join(RECORD);
    let temporary = path.with_extension("tmp");
    let bytes = serde_json::to_vec(record).map_err(|error| error.to_string())?;
    std::fs::write(&temporary, bytes)
        .and_then(|_| std::fs::rename(&temporary, &path))
        .map_err(|error| format!("Could not record the release install: {error}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Os {
    Windows,
    Macos,
    Linux,
}

/// The PC a download must run on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pc {
    pub os: Os,
    pub arm: bool,
    /// Windows 10 (a build before 22000), for releases with a Windows 10 build of their own.
    pub windows10: bool,
}

impl Pc {
    pub(crate) fn this(os_build: Option<u32>) -> Pc {
        let os = if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Linux
        };
        Pc {
            os,
            arm: cfg!(target_arch = "aarch64"),
            windows10: os == Os::Windows
                && os_build.is_some_and(|build| build < WINDOWS_11_FIRST_BUILD),
        }
    }
}

/// `owner/name` on GitHub for a project id: a list id (`owner/name`) or a github.com link
/// to a whole repo. None for other hosts, a folder of a repo, and imported builds.
pub(crate) fn github_repo(repo: &str) -> Option<String> {
    let path = match repo.split_once("://") {
        None => repo,
        Some(("https", rest)) => rest
            .strip_prefix("github.com/")?
            .trim_end_matches('/')
            .trim_end_matches(".git"),
        Some(_) => return None,
    };
    let (owner, name) = path.split_once('/')?;
    let part = |part: &str| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    (part(owner) && part(name)).then(|| format!("{owner}/{name}"))
}

/// Reads the API's answer for a release.
pub(crate) fn parse(body: &[u8]) -> Result<Release, String> {
    let json: serde_json::Value =
        serde_json::from_slice(body).map_err(|error| format!("GitHub's answer: {error}"))?;
    parse_release(&json)
}

/// The newest release in the API's list of a repo's releases (newest first) that is not a
/// draft, or None when the list has none.
pub(crate) fn parse_newest(body: &[u8]) -> Result<Option<Release>, String> {
    let json: serde_json::Value =
        serde_json::from_slice(body).map_err(|error| format!("GitHub's answer: {error}"))?;
    json.as_array()
        .ok_or("GitHub's answer is not a list of releases")?
        .iter()
        .find(|release| release["draft"] != true)
        .map(parse_release)
        .transpose()
}

/// In the API's list of a repo's releases, the newest one of the same version as `tag` that
/// has a download for `pc` (#422: larpcity/larp's `v1.2.4` has Windows ZIPs only, and its
/// Linux/Proton ZIP is the pre-release `v1.2.4-linux`). Same version: its tag is `tag`, a `-`,
/// then more. Drafts are left out.
pub(crate) fn parse_companion(body: &[u8], tag: &str, pc: &Pc) -> Result<Option<Release>, String> {
    let json: serde_json::Value =
        serde_json::from_slice(body).map_err(|error| format!("GitHub's answer: {error}"))?;
    let prefix = format!("{tag}-");
    Ok(json
        .as_array()
        .ok_or("GitHub's answer is not a list of releases")?
        .iter()
        .filter(|release| release["draft"] != true)
        .filter(|release| {
            release["tag_name"]
                .as_str()
                .is_some_and(|name| name.trim().starts_with(&prefix))
        })
        .filter_map(|release| parse_release(release).ok())
        .find(|release| choose(&release.assets, pc).is_some()))
}

/// [`parse_companion`] for `repo`'s releases on GitHub; None when it has none or GitHub could
/// not be asked.
pub(crate) fn companion(repo: &str, tag: &str, pc: &Pc) -> Option<Release> {
    /// The releases looked through for a companion.
    const COMPANION_RELEASES: usize = 20;
    let url = format!("https://api.github.com/repos/{repo}/releases?per_page={COMPANION_RELEASES}");
    let body = crate::net::github::get(&url, MAX_PAGE_BYTES).ok()?;
    parse_companion(&body, tag, pc).ok().flatten()
}

fn parse_release(json: &serde_json::Value) -> Result<Release, String> {
    let tag = json["tag_name"]
        .as_str()
        .filter(|tag| !tag.trim().is_empty())
        .ok_or("GitHub's answer has no release tag")?
        .trim()
        .to_owned();
    let assets = json["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|asset| {
            let name = asset["name"].as_str()?.to_owned();
            let url = asset["browser_download_url"].as_str()?;
            // Only GitHub's own download links: the file comes from the repo's release.
            if !url.starts_with("https://github.com/") || !crate::build::zip::valid_component(&name)
            {
                return None;
            }
            Some(Asset {
                name,
                url: url.to_owned(),
                size: asset["size"].as_u64().unwrap_or(0),
                digest: asset["digest"].as_str().map(str::to_owned),
            })
        })
        .collect();
    Ok(Release { tag, assets })
}

/// What the player is told when GitHub took a project's repository down (#282): its API answers
/// 451 "Repository access blocked", git's clone and fetch "Repository unavailable due to DMCA
/// takedown". Nothing is fetched from anywhere else instead.
pub(crate) const TAKEN_DOWN: &str = msg_str!(
    "GitHub took this project's repository down after a DMCA notice, so it can no longer be downloaded or updated. An installed copy can still be played."
);

/// What an Install (nothing installed yet) ends with when GitHub took the project down (#369):
/// that fact alone, in plain words, not why its files cannot be built.
pub(crate) const TAKEN_DOWN_INSTALL: &str = msg_str!(
    "GitHub took this project down after a DMCA notice, so the launcher can't download it. Pick another project."
);

/// The repo's latest release (`releases/latest`: not a draft or a pre-release); when it has
/// only pre-releases, the newest of them (#350: scarlett-layer publishes nothing else); None
/// when it has no release. [`TAKEN_DOWN`] when GitHub blocked the repository.
pub(crate) fn latest(repo: &str) -> Result<Option<Release>, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    /// The releases looked through for the newest pre-release.
    const NEWEST_RELEASES: usize = 10;
    match crate::net::github::get(&url, MAX_PAGE_BYTES) {
        Ok(body) => parse(&body).map(Some),
        // No full release: GitHub's list has the pre-releases too, newest first.
        Err(Error::Status(HTTP_NOT_FOUND)) => {
            let url =
                format!("https://api.github.com/repos/{repo}/releases?per_page={NEWEST_RELEASES}");
            match crate::net::github::get(&url, MAX_PAGE_BYTES) {
                Ok(body) => parse_newest(&body),
                Err(Error::Status(HTTP_NOT_FOUND)) => Ok(None),
                Err(Error::Limited(until)) => from_web_while_limited(repo, until),
                Err(error) => Err(api_error(error)),
            }
        }
        // The API's hour is spent (often by others on the network, #346): github.com's own
        // pages are not counted against it, so the release is read from them instead.
        Err(Error::Limited(until)) => from_web_while_limited(repo, until),
        Err(error) => Err(api_error(error)),
    }
}

/// [`latest_from_web`], told as the API's limit when the pages fail too.
fn from_web_while_limited(repo: &str, until: u64) -> Result<Option<Release>, String> {
    latest_from_web(repo).map_err(|error| {
        if error == TAKEN_DOWN {
            return error;
        }
        api_error(Error::Limited(until))
    })
}

/// What a failed request to GitHub's API is told as.
fn api_error(error: Error) -> String {
    match error {
        Error::Status(HTTP_LEGAL_REASONS) => TAKEN_DOWN.into(),
        Error::Limited(until) => format!(
            "GitHub limits requests from this network for {} more minutes; try again then",
            until
                .saturating_sub(crate::net::github::now())
                .div_ceil(SECS_PER_MINUTE)
        ),
        Error::Status(status) => format!("GitHub answered {status}"),
        Error::TooLarge => "GitHub's answer was too long".into(),
        Error::Other(error) => error,
    }
}

/// Seconds in a minute.
const SECS_PER_MINUTE: u64 = 60;

/// How long a release read from github.com's pages is used again before they are read again.
const WEB_KEPT: Duration = Duration::from_secs(10 * 60);

/// The repo's latest release from github.com's pages, not the API (used while the API limits
/// this network): `releases/latest` redirects to the release's tag, or to the release list
/// when there is none (whose newest entry, a pre-release, is taken then, as [`latest`] does), and `releases/expanded_assets/<tag>` lists its downloads with their
/// SHA-256. The pages give no exact sizes, so the assets' size is 0 (checked as they come).
fn latest_from_web(repo: &str) -> Result<Option<Release>, String> {
    type Kept = std::collections::HashMap<String, (Instant, Option<Release>)>;
    static KEPT: std::sync::OnceLock<std::sync::Mutex<Kept>> = std::sync::OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    if let Some((at, release)) = kept.lock().unwrap().get(repo) {
        if at.elapsed() < WEB_KEPT {
            return Ok(release.clone());
        }
    }
    let agent = LOOKUP_HTTP.agent();
    let failed = |error: ureq::Error| match error {
        ureq::Error::Status(HTTP_LEGAL_REASONS, _) => TAKEN_DOWN.to_owned(),
        ureq::Error::Status(code, _) => format!("GitHub answered {code}"),
        other => other.to_string(),
    };
    let page = |url: &str| -> Result<String, String> {
        let response = agent.get(url).call().map_err(failed)?;
        let mut html = Vec::new();
        response
            .into_reader()
            .take(MAX_PAGE_BYTES)
            .read_to_end(&mut html)
            .map_err(|error| error.to_string())?;
        Ok(String::from_utf8_lossy(&html).into_owned())
    };
    let raw = match agent
        .get(&format!("https://github.com/{repo}/releases/latest"))
        .call()
    {
        Ok(response) if HTTP_REDIRECTS.contains(&response.status()) => {
            match response.header("location").and_then(tag_of_location) {
                Some(raw) => Some(raw.to_owned()),
                // No full release: the list page, newest first, has the pre-releases (#350).
                None => newest_tag_of_page(&page(&format!("https://github.com/{repo}/releases"))?)
                    .map(str::to_owned),
            }
        }
        Ok(response) => return Err(format!("GitHub answered {}", response.status())),
        Err(ureq::Error::Status(HTTP_NOT_FOUND, _)) => None,
        Err(error) => return Err(failed(error)),
    };
    let release = match raw {
        None => None,
        Some(raw) => Some(Release {
            assets: assets_of_page(&page(&format!(
                "https://github.com/{repo}/releases/expanded_assets/{raw}"
            ))?),
            tag: percent_decode(&raw),
        }),
    };
    kept.lock()
        .unwrap()
        .insert(repo.to_owned(), (Instant::now(), release.clone()));
    Ok(release)
}

/// The tag (as it is in the link) a `releases/latest` redirect leads to; None when it leads to
/// the release list (the repo has no release).
fn tag_of_location(location: &str) -> Option<&str> {
    let (_, rest) = location.split_once("/releases/tag/")?;
    let tag = rest.split(['?', '#', '/']).next()?;
    (!tag.is_empty()).then_some(tag)
}

/// The tag (as it is in the link) of the first release a repo's `releases` page links to: the
/// newest, drafts not being shown. None when it lists none.
fn newest_tag_of_page(html: &str) -> Option<&str> {
    html.split("href=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .filter(|href| href.starts_with('/') && !href.starts_with("//"))
        .find_map(tag_of_location)
}

/// The downloads a release's `expanded_assets` page lists: each row's
/// `/<owner>/<repo>/releases/download/<tag>/<name>` link and the `sha256:` beside it.
fn assets_of_page(html: &str) -> Vec<Asset> {
    let mut assets: Vec<Asset> = Vec::new();
    for row in html.split("<li").skip(1) {
        let Some(href) = row
            .split("href=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .find(|href| {
                href.starts_with('/')
                    && !href.starts_with("//")
                    && href.contains("/releases/download/")
            })
        else {
            continue;
        };
        let name = percent_decode(href.rsplit('/').next().unwrap_or_default());
        if !crate::build::zip::valid_component(&name)
            || assets.iter().any(|asset| asset.name == name)
        {
            continue;
        }
        let digest = row.split("sha256:").skip(1).find_map(|rest| {
            let hex = rest.get(..SHA256_HEX_LEN)?;
            hex.bytes()
                .all(|b| b.is_ascii_hexdigit())
                .then(|| format!("sha256:{hex}"))
        });
        assets.push(Asset {
            name,
            url: format!("https://github.com{href}"),
            size: 0,
            digest,
        });
    }
    assets
}

/// A `%XX` escape's length, in bytes.
const PERCENT_ESCAPE_LEN: usize = 3;

/// `text` with its `%XX` escapes decoded.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let byte = text
            .get(at + 1..at + PERCENT_ESCAPE_LEN)
            .filter(|_| bytes[at] == b'%')
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match byte {
            Some(byte) => {
                out.push(byte);
                at += PERCENT_ESCAPE_LEN;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The words of a file name, lower case: `FurrVI-Win10_1.0.14_x64-setup.exe` is `furrvi`,
/// `win10`, `1`, `0`, `14`, `x64`, `setup`, `exe`.
fn words(name: &str) -> Vec<String> {
    name.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

const WINDOWS_WORDS: &[&str] = &["win", "windows", "win32", "win64", "win10", "win11", "msvc"];
const MAC_WORDS: &[&str] = &["mac", "macos", "darwin", "osx", "apple", "dmg"];
const LINUX_WORDS: &[&str] = &[
    "linux", "ubuntu", "debian", "fedora", "appimage", "deb", "rpm", "flatpak",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arch {
    X64,
    X86,
    Arm,
}

fn arch_of(name: &str, words: &[String]) -> Option<Arch> {
    let lower = name.to_ascii_lowercase();
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    if has(&["arm64", "aarch64", "arm"]) {
        Some(Arch::Arm)
    } else if lower.contains("x86_64")
        || lower.contains("x86-64")
        || has(&["x64", "amd64", "win64", "64bit"])
    {
        Some(Arch::X64)
    } else if has(&["x86", "i386", "i686", "win32", "32bit"]) {
        Some(Arch::X86)
    } else {
        None
    }
}

/// Which Windows a build is made for, when its name says: `Win10` or `Windows-10` and the like.
fn windows_variant(words: &[String]) -> Option<u8> {
    words.iter().enumerate().find_map(|(at, word)| {
        let next = words.get(at + 1).map(String::as_str);
        match (word.as_str(), next) {
            ("win10" | "windows10", _) | ("win" | "windows", Some("10")) => Some(10),
            ("win11" | "windows11", _) | ("win" | "windows", Some("11")) => Some(11),
            _ => None,
        }
    })
}

/// How a download is installed on `os`; None for what the launcher does not take there
/// (checksums, signatures, notes, other systems' packages, source archives).
fn kind_of(name: &str, words: &[String], os: Os) -> Option<Kind> {
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    if has(&["source", "src", "symbols", "pdb", "sig", "sha256", "sha512"]) {
        return None;
    }
    let lower = name.to_ascii_lowercase();
    let extension = lower.rsplit_once('.').map(|(_, ext)| ext)?;
    // A name for another system is not this one's, unless it names this one too.
    let others: &[&[&str]] = match os {
        Os::Windows => &[MAC_WORDS, LINUX_WORDS],
        Os::Macos => &[WINDOWS_WORDS, LINUX_WORDS],
        Os::Linux => &[WINDOWS_WORDS, MAC_WORDS],
    };
    let ours = match os {
        Os::Windows => WINDOWS_WORDS,
        Os::Macos => MAC_WORDS,
        Os::Linux => LINUX_WORDS,
    };
    if others.iter().any(|list| has(list)) && !has(ours) {
        return None;
    }
    match (os, extension) {
        (Os::Windows, "exe") if has(&["setup", "install", "installer"]) => Some(Kind::Setup),
        (Os::Windows, "exe") => Some(Kind::Program),
        (Os::Windows, "msi") => Some(Kind::Msi),
        (Os::Windows, "zip") => Some(Kind::Zip),
        (Os::Linux, "appimage") => Some(Kind::Program),
        // A ZIP that does not say its system is most likely a Windows build.
        (Os::Macos | Os::Linux, "zip") if has(ours) => Some(Kind::Zip),
        _ => None,
    }
}

/// The download to install on `pc`, and how, from a release's files. The rule, first to last:
///
/// 1. Only files for the PC's system: on Windows a ZIP, an `.exe` or an `.msi`; on macOS a ZIP
///    that names macOS; on Linux an AppImage or a ZIP that names Linux. Files named for another
///    system, source archives, checksums and signatures are left out.
/// 2. The PC's Windows: a build named for Windows 10 (`Win10`) is the one for a Windows 10 PC,
///    and second choice elsewhere. A release with a plain and a `Win10` build (FurrVI) makes
///    the plain one the main build, so Windows 11 takes that and Windows 10 the `Win10` one.
/// 3. The processor: x64 (or no processor named) first on an x64 PC, then 32-bit x86; Arm builds
///    are left out there. An Arm PC takes Arm first, then the rest (they run emulated).
/// 4. The kind: a ZIP or lone program that says it is a build (names a system, a processor or
///    `portable`) first, as it changes nothing on the PC; then a setup `.exe`, then an `.msi`;
///    then a ZIP or program that says none of that (it may be extras, not the program).
/// 5. The release's own order.
pub(crate) fn choose<'a>(assets: &'a [Asset], pc: &Pc) -> Option<(&'a Asset, Kind)> {
    assets
        .iter()
        .enumerate()
        .filter_map(|(at, asset)| {
            let ((variant_rank, arch_rank, kind_rank), kind) = rank(&asset.name, pc)?;
            Some(((variant_rank, arch_rank, kind_rank, at), asset, kind))
        })
        .min_by_key(|(rank, _, _)| *rank)
        .map(|(_, asset, kind)| (asset, kind))
}

/// A download's place in [`choose`]'s rule (lower first; the release's own order aside), and
/// what it is. None when it does not run on `pc`. Also used for download links (download.rs).
pub(crate) fn rank(name: &str, pc: &Pc) -> Option<((u8, u8, u8), Kind)> {
    let words = words(name);
    let kind = kind_of(name, &words, pc.os)?;
    let arch = arch_of(name, &words);
    let arch_rank = match (pc.arm, arch) {
        (false, Some(Arch::Arm)) => return None,
        (false, Some(Arch::X64) | None) | (true, Some(Arch::Arm)) => 0,
        (false, Some(Arch::X86)) | (true, None) => 1,
        (true, Some(Arch::X64)) => 2,
        (true, Some(Arch::X86)) => 3,
    };
    let variant_rank = match (pc.os, windows_variant(&words)) {
        (Os::Windows, Some(10)) if pc.windows10 => 0,
        (Os::Windows, None) if pc.windows10 => 1,
        (Os::Windows, Some(_)) if pc.windows10 => 2,
        (Os::Windows, Some(10)) => 1,
        _ => 0,
    };
    let says_build = arch.is_some()
        || words.iter().any(|word| {
            word == "portable"
                || WINDOWS_WORDS.contains(&word.as_str())
                || MAC_WORDS.contains(&word.as_str())
                || LINUX_WORDS.contains(&word.as_str())
        });
    let kind_rank = match kind {
        Kind::Zip if says_build => 0,
        Kind::Program if says_build || pc.os == Os::Linux => 1,
        Kind::Setup => 2,
        Kind::Msi => 3,
        Kind::Zip => 4,
        Kind::Program | Kind::Repo | Kind::Source => 5,
    };
    Some(((variant_rank, arch_rank, kind_rank), kind))
}

/// Why the checkout at `repo` cannot be built by Cargo alone, or None when it can be tried.
pub(crate) fn unbuildable(repo: &Path) -> Option<String> {
    let manifest_at = |dir: &Path| dir.join("Cargo.toml").is_file();
    let children: Vec<PathBuf> = std::fs::read_dir(repo)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .map(|entry| entry.path())
                .filter(|path| !path.ends_with(".git"))
                .collect()
        })
        .unwrap_or_default();
    if !manifest_at(repo) && !children.iter().any(|dir| manifest_at(dir)) {
        return Some("it has no Rust source (no Cargo.toml at its top or one folder down)".into());
    }
    // Only the app Cargo builds: the workspace at the top, else the one folder down (FurrVI's
    // `src-tauri`). A Tauri app beside a game build (a fork's own launcher) is not the project.
    let nested: Vec<&PathBuf> = children.iter().filter(|dir| manifest_at(dir)).collect();
    let workspace = if manifest_at(repo) {
        repo.to_owned()
    } else if let [only] = nested.as_slice() {
        (*only).clone()
    } else {
        return None;
    };
    let config = workspace.join("tauri.conf.json");
    config
        .is_file()
        .then(|| tauri_unbuildable(repo, &config))
        .flatten()
}

/// Joins `relative` to `base` without touching the disk, and None when it leaves `root`.
fn inside(root: &Path, base: &Path, relative: &str) -> Option<PathBuf> {
    let mut path = base.to_owned();
    for part in Path::new(&relative.replace('\\', "/")).components() {
        match part {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !path.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    path.starts_with(root).then_some(path)
}

/// A Tauri app is built by `tauri build`, which runs the web front end's build (npm) first and
/// bundles its resources. Cargo alone cannot do that: when the front end's folder or a bundled
/// file is not in the checkout, the build fails (or makes an app that shows nothing).
fn tauri_unbuildable(repo: &Path, config: &Path) -> Option<String> {
    let text = std::fs::read_to_string(config).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let base = config.parent()?;
    let shown = |path: &str| path.replace('\\', "/");
    let missing = |path: &str| inside(repo, base, path).is_none_or(|full| !full.exists());
    // Tauri 2 has `bundle`; Tauri 1 had `tauri.bundle` and `build.distDir`.
    let bundle = if json["bundle"].is_object() {
        &json["bundle"]
    } else {
        &json["tauri"]["bundle"]
    };
    let resources: Vec<&str> = match &bundle["resources"] {
        serde_json::Value::Array(list) => list.iter().filter_map(|v| v.as_str()).collect(),
        serde_json::Value::Object(map) => map.keys().map(String::as_str).collect(),
        _ => Vec::new(),
    };
    // Globs are Tauri's to expand; a plain path must be there.
    if let Some(resource) = resources
        .iter()
        .find(|path| !path.contains(['*', '?', '[']) && missing(path))
    {
        return Some(format!(
            "it is a Tauri app whose bundle takes {}, which is not in the repo (it comes with the maker's release)",
            shown(resource)
        ));
    }
    let front = json["build"]["frontendDist"]
        .as_str()
        .or_else(|| json["build"]["distDir"].as_str())?;
    (!front.contains("://") && missing(front)).then(|| {
        format!(
            "it is a Tauri app whose web front end ({}) is built with npm by `tauri build`, which the launcher does not run",
            shown(front)
        )
    })
}

/// Whether a failed build's log shows a failure only the release gets round: Tauri's build
/// script missing a bundled file or the web front end.
pub(crate) fn build_needs_release(log: &[String]) -> bool {
    log.iter().any(|line| {
        line.contains("tauri build script failed")
            || (line.contains("resource path") && line.contains("doesn't exist"))
            || (line.contains("frontendDist") && line.contains("doesn't exist"))
    })
}

/// Downloads `asset` to `to` from github.com, checking its size (when known) and GitHub's
/// SHA-256 when given; `say` hears the progress about every two seconds.
pub(crate) fn download(asset: &Asset, to: &Path, say: &dyn Fn(String)) -> Result<(), String> {
    if !asset.url.starts_with("https://github.com/") {
        return Err(format!("{} is not a GitHub download", asset.url));
    }
    if asset.size > MAX_BYTES {
        return Err(format!(
            "{} is {} bytes, outside what the launcher downloads",
            asset.name, asset.size
        ));
    }
    let response = ASSET_HTTP
        .agent()
        .get(&asset.url)
        .call()
        .map_err(|error| match error {
            ureq::Error::Status(HTTP_LEGAL_REASONS, _) => TAKEN_DOWN.to_owned(),
            ureq::Error::Status(code, _) => format!("GitHub answered {code} for {}", asset.name),
            other => format!("Could not download {}: {other}", asset.name),
        })?;
    let size = (asset.size > 0).then_some(asset.size);
    let hex = save(response, &asset.name, size, MAX_BYTES, to, say)?;
    if let Some(expected) = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
    {
        if !expected.eq_ignore_ascii_case(&hex) {
            let _ = std::fs::remove_file(to);
            return Err("The download does not match GitHub's SHA-256 checksum".into());
        }
    }
    Ok(())
}

/// The size of each piece a download is read in, in bytes.
const READ_BUFFER: usize = 1 << 20;
/// How often a download's progress is told.
const PROGRESS_EVERY: Duration = Duration::from_secs(2);
/// Shifting bytes right by this gives megabytes (MiB).
const BYTES_TO_MB_SHIFT: u32 = 20;

/// Saves a download's body to `to` (through `<to>.part`), checking its size when known and
/// taking no more than `max` bytes; returns its SHA-256. `say` hears the progress about every
/// two seconds. Also used for download links (download.rs).
pub(crate) fn save(
    response: ureq::Response,
    name: &str,
    size: Option<u64>,
    max: u64,
    to: &Path,
    say: &dyn Fn(String),
) -> Result<String, String> {
    let partial = to.with_extension("part");
    let result = (|| {
        let mut file = std::fs::File::create(&partial).map_err(|error| error.to_string())?;
        let mut reader = response.into_reader().take(size.unwrap_or(max) + 1);
        let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
        let mut buffer = vec![0u8; READ_BUFFER];
        let (mut got, mut told) = (0u64, Instant::now());
        loop {
            let read = match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(format!("The download stopped at {got} bytes: {error}")),
            };
            got += read as u64;
            if got > max {
                return Err(format!("{name} is larger than the launcher downloads"));
            }
            digest.update(&buffer[..read]);
            file.write_all(&buffer[..read])
                .map_err(|error| error.to_string())?;
            if told.elapsed() > PROGRESS_EVERY {
                told = Instant::now();
                say(match size {
                    Some(size) => format!(
                        "Downloading {name}: {} of {} MB",
                        got >> BYTES_TO_MB_SHIFT,
                        size >> BYTES_TO_MB_SHIFT
                    ),
                    None => format!("Downloading {name}: {} MB", got >> BYTES_TO_MB_SHIFT),
                });
            }
        }
        if let Some(size) = size.filter(|&size| got != size) {
            return Err(format!(
                "The download is {got} bytes, not the {size} the server gives"
            ));
        }
        let hex: String = digest
            .finish()
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        file.sync_all().map_err(|error| error.to_string())?;
        drop(file);
        std::fs::rename(&partial, to).map_err(|error| error.to_string())?;
        Ok(hex)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result
}

/// The program that makes a Windows setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Maker {
    Nsis,
    Inno,
}

/// Which program made a setup, from the text in its first megabytes (its manifest says).
pub(crate) fn setup_maker(bytes: &[u8]) -> Option<Maker> {
    let has = |needle: &[u8]| bytes.windows(needle.len()).any(|window| window == needle);
    if has(b"Nullsoft") {
        Some(Maker::Nsis)
    } else if has(b"Inno Setup") || has(b"JR.Inno.Setup") {
        Some(Maker::Inno)
    } else {
        None
    }
}

/// Reads the start of a setup for [`setup_maker`].
pub(crate) fn setup_maker_of(path: &Path) -> Option<Maker> {
    let mut start = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_PAGE_BYTES)
        .read_to_end(&mut start)
        .ok()?;
    setup_maker(&start)
}

/// The command line that runs a setup quietly into `folder`. NSIS takes `/D=` last and
/// unquoted, to the end of the line; Inno Setup takes `/DIR="…"`.
pub(crate) fn setup_arguments(maker: Maker, folder: &Path) -> String {
    match maker {
        Maker::Nsis => format!("/S /D={}", folder.display()),
        Maker::Inno => format!(
            "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /CURRENTUSER /DIR=\"{}\"",
            folder.display()
        ),
    }
}

/// The uninstaller a setup left in `folder`, with its quiet command line: NSIS's
/// `uninstall.exe` (`_?=` makes it wait), or Inno Setup's `unins000.exe`.
pub(crate) fn uninstaller(folder: &Path) -> Option<(PathBuf, String)> {
    let nsis = folder.join("uninstall.exe");
    if nsis.is_file() {
        return Some((nsis, format!("/S _?={}", folder.display())));
    }
    let inno = folder.join("unins000.exe");
    inno.is_file()
        .then(|| (inno, "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART".to_owned()))
}

/// The program a setup installed in `folder` (relative to it): its only `.exe` other than the
/// uninstaller; among several, the one named like the download (`FurrVI.exe` for
/// `FurrVI_1.0.14_x64-setup.exe`), else the largest.
pub(crate) fn installed_program(folder: &Path, asset: &str) -> Option<PathBuf> {
    let squash = |text: &str| -> String {
        text.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase()
    };
    // The product's name: the download's words before its version, system or kind.
    let product: String = words(asset)
        .into_iter()
        .take_while(|word| {
            !word.starts_with(|c: char| c.is_ascii_digit())
                && !WINDOWS_WORDS.contains(&word.as_str())
                && ![
                    "x64",
                    "x86",
                    "amd64",
                    "arm64",
                    "setup",
                    "installer",
                    "portable",
                ]
                .contains(&word.as_str())
        })
        .collect();
    let mut programs: Vec<(PathBuf, u64)> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let size = entry.metadata().ok().filter(|m| m.is_file())?.len();
            (name.ends_with(".exe") && !name.starts_with("uninstall") && !name.starts_with("unins"))
                .then(|| (PathBuf::from(entry.file_name()), size))
        })
        .collect();
    programs.sort();
    if let [(only, _)] = programs.as_slice() {
        return Some(only.clone());
    }
    let named: Vec<&(PathBuf, u64)> = programs
        .iter()
        .filter(|(path, _)| {
            let stem = squash(&path.file_stem().unwrap_or_default().to_string_lossy());
            !product.is_empty()
                && !stem.is_empty()
                && (stem.contains(&product) || product.contains(&stem))
        })
        .collect();
    let pool: Vec<&(PathBuf, u64)> = if named.is_empty() {
        programs.iter().collect()
    } else {
        named
    };
    pool.into_iter()
        .max_by_key(|(_, size)| *size)
        .map(|(path, _)| path.clone())
}

/// Programs that come with a build but are not it: runtimes' and drivers' installers, the
/// build's own setup or uninstaller.
const NOT_THE_PROGRAM: &[&str] = &[
    "redist",
    "vcredist",
    "vc_redist",
    "directx",
    "dxsetup",
    "dxwebsetup",
    "dotnet",
    "ndp",
    "windowsdesktop",
    "webview2",
    "uninstall",
    "unins",
    "setup",
    "install",
    "installer",
];

/// The ready-made program a checkout ships for this system (relative to `repo`), when its
/// source cannot be built and it has no release: a Windows `.exe`, a Linux AppImage or a
/// macOS `.app`, at the top or one folder down. Runtimes' installers (vc_redist, DirectX),
/// setups and uninstallers are not it. One that is named like the project (`RAZDA4A_XEN.exe`
/// for RAZDA4A-XEN) wins over one that only has the name in it (`RAZDA4A XEN Launcher.exe`);
/// then the top folder wins. Several with no such name are no guess: None.
pub(crate) fn prebuilt_program(repo: &Path, names: &[&str], os: Os) -> Option<PathBuf> {
    // How well a program is named: exactly like the project, with its name in it, or neither.
    const NAMED_EXACTLY: u8 = 0;
    const NAMED_PARTLY: u8 = 1;
    const NOT_NAMED: u8 = 2;
    let squash = |text: &str| -> String {
        text.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let names: Vec<String> = names
        .iter()
        .map(|name| squash(name))
        .filter(|name| !name.is_empty())
        .collect();
    let is_program = |path: &Path, is_dir: bool| {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let extension = name.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
        let fits = match os {
            Os::Windows => !is_dir && extension == "exe",
            Os::Linux => !is_dir && extension == "appimage",
            Os::Macos => is_dir && extension == "app",
        };
        let squashed = squash(&name);
        fits && !NOT_THE_PROGRAM
            .iter()
            .any(|word| squashed.contains(&squash(word)))
    };
    // (how well it is named, how deep, the path); and the folders one level down.
    let mut found: Vec<(u8, u8, PathBuf)> = Vec::new();
    let mut folders: Vec<PathBuf> = Vec::new();
    let mut queue = vec![(repo.to_owned(), 0u8)];
    while let Some((dir, depth)) = queue.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if name.starts_with('.') {
                continue;
            }
            if is_program(&path, is_dir) {
                let stem = squash(&path.file_stem().unwrap_or_default().to_string_lossy());
                let named = if names.contains(&stem) {
                    NAMED_EXACTLY
                } else if !stem.is_empty()
                    && names
                        .iter()
                        .any(|n| stem.contains(n.as_str()) || n.contains(&stem))
                {
                    NAMED_PARTLY
                } else {
                    NOT_NAMED
                };
                if let Ok(relative) = path.strip_prefix(repo) {
                    found.push((named, depth, relative.to_owned()));
                }
            } else if is_dir
                && depth == 0
                && !NOT_THE_PROGRAM.iter().any(|word| name.contains(word))
            {
                folders.push(path);
            }
        }
        if depth == 0 {
            queue.extend(folders.drain(..).map(|folder| (folder, 1)));
        }
    }
    found.sort();
    match found.as_slice() {
        [] => None,
        [(_, _, only)] => Some(only.clone()),
        [(named, depth, first), (next_named, next_depth, _), ..] => {
            let clear = *named < NOT_NAMED && (named, depth) != (next_named, next_depth);
            clear.then(|| first.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset {
            name: name.into(),
            url: format!("https://github.com/o/r/releases/download/v1/{name}"),
            size: 1,
            digest: None,
        }
    }

    fn assets(names: &[&str]) -> Vec<Asset> {
        names.iter().map(|name| asset(name)).collect()
    }

    const WIN11: Pc = Pc {
        os: Os::Windows,
        arm: false,
        windows10: false,
    };
    const WIN10: Pc = Pc {
        os: Os::Windows,
        arm: false,
        windows10: true,
    };
    const MAC: Pc = Pc {
        os: Os::Macos,
        arm: true,
        windows10: false,
    };
    const LINUX: Pc = Pc {
        os: Os::Linux,
        arm: false,
        windows10: false,
    };

    fn chosen(list: &[Asset], pc: &Pc) -> Option<(String, Kind)> {
        choose(list, pc).map(|(asset, kind)| (asset.name.clone(), kind))
    }

    #[test]
    fn larps_linux_zip_is_found_in_the_pre_release_beside_its_windows_release() {
        // #422: larpcity/larp's releases, newest first.
        let entry = |tag: &str, pre: bool, files: &[&str]| {
            let files: Vec<String> = files
                .iter()
                .map(|name| {
                    format!(
                        r#"{{"name":"{name}","browser_download_url":"https://github.com/larpcity/larp/releases/download/{tag}/{name}","size":1}}"#
                    )
                })
                .collect();
            format!(
                r#"{{"tag_name":"{tag}","draft":false,"prerelease":{pre},"assets":[{}]}}"#,
                files.join(",")
            )
        };
        let list = format!(
            "[{},{},{},{},{},{}]",
            entry("v1.2.5-rc.1", true, &["larp-v1.2.5-rc.1-windows-FULL.zip"]),
            entry(
                "v1.2.4",
                false,
                &[
                    "larp-v1.2.4-windows-FULL.zip",
                    "larp-v1.2.4-windows-UPDATE.zip"
                ]
            ),
            entry(
                "v1.2.4-linux",
                true,
                &[
                    "larp-v1.2.4-linux-linux-FULL.zip",
                    "larp-v1.2.4-linux-linux-UPDATE.zip"
                ]
            ),
            entry(
                "v1.2.4-amd",
                true,
                &["larp-v1.2.4-amd-windows-amd-FULL.zip"]
            ),
            entry("v1.2.3", false, &["larp-v1.2.3-windows-FULL.zip"]),
            entry(
                "v1.2.3-linux.1",
                true,
                &["larp-v1.2.3-linux.1-linux-FULL.zip"]
            ),
        );
        let found = parse_companion(list.as_bytes(), "v1.2.4", &LINUX)
            .unwrap()
            .unwrap();
        assert_eq!(found.tag, "v1.2.4-linux");
        assert_eq!(
            chosen(&found.assets, &LINUX),
            Some(("larp-v1.2.4-linux-linux-FULL.zip".into(), Kind::Zip))
        );
        // Another version's is not taken, nor one with nothing for this PC.
        let found = parse_companion(list.as_bytes(), "v1.2.3", &LINUX)
            .unwrap()
            .unwrap();
        assert_eq!(found.tag, "v1.2.3-linux.1");
        assert!(parse_companion(list.as_bytes(), "v1.2.5", &LINUX)
            .unwrap()
            .is_none());
        assert!(parse_companion(list.as_bytes(), "v1.2.4", &MAC)
            .unwrap()
            .is_none());
    }

    #[test]
    fn furrvi_takes_the_plain_setup_and_windows_10_its_own() {
        let furrvi = assets(&[
            "FurrVI-Win10_1.0.14_x64-setup.exe",
            "FurrVI_1.0.14_x64-setup.exe",
            "high-end-pc.json",
            "low-end-pc.json",
            "mid-tier-pc.json",
        ]);
        assert_eq!(
            chosen(&furrvi, &WIN11),
            Some(("FurrVI_1.0.14_x64-setup.exe".into(), Kind::Setup))
        );
        assert_eq!(
            chosen(&furrvi, &WIN10),
            Some(("FurrVI-Win10_1.0.14_x64-setup.exe".into(), Kind::Setup))
        );
        // A Windows setup is nothing a Mac or Linux PC can install.
        assert_eq!(chosen(&furrvi, &MAC), None);
        assert_eq!(chosen(&furrvi, &LINUX), None);
        // Windows 11 still takes the Windows 10 build when it is the only one.
        let only10 = assets(&["FurrVI-Win10_1.0.14_x64-setup.exe"]);
        assert!(chosen(&only10, &WIN11).is_some());
    }

    #[test]
    fn a_portable_build_wins_over_a_setup_and_extras_lose_to_both() {
        let list = assets(&[
            "app_1.2_x64-setup.exe",
            "app_1.2_x64_en-US.msi",
            "app-windows-x64.zip",
            "Source code.zip",
        ]);
        assert_eq!(
            chosen(&list, &WIN11),
            Some(("app-windows-x64.zip".into(), Kind::Zip))
        );
        let extras = assets(&[
            "presets.zip",
            "app_1.2_x64_en-US.msi",
            "app_1.2_x64-setup.exe",
        ]);
        assert_eq!(
            chosen(&extras, &WIN11),
            Some(("app_1.2_x64-setup.exe".into(), Kind::Setup))
        );
        let msi = assets(&["presets.zip", "app_1.2_x64_en-US.msi"]);
        assert_eq!(chosen(&msi, &WIN11).map(|c| c.1), Some(Kind::Msi));
    }

    #[test]
    fn the_processor_and_system_must_fit() {
        let list = assets(&[
            "app-windows-arm64.zip",
            "app-linux-x86_64.zip",
            "app-macos-universal.zip",
            "app-x86_64-pc-windows-msvc.zip",
            "app.sha256",
        ]);
        assert_eq!(
            chosen(&list, &WIN11).unwrap().0,
            "app-x86_64-pc-windows-msvc.zip"
        );
        assert_eq!(chosen(&list, &MAC).unwrap().0, "app-macos-universal.zip");
        assert_eq!(chosen(&list, &LINUX).unwrap().0, "app-linux-x86_64.zip");
        let linux = assets(&["App-1.0-x86_64.AppImage", "app_1.0_amd64.deb"]);
        assert_eq!(
            chosen(&linux, &LINUX),
            Some(("App-1.0-x86_64.AppImage".into(), Kind::Program))
        );
        let arm_only = assets(&["app-windows-arm64.zip"]);
        assert_eq!(chosen(&arm_only, &WIN11), None);
    }

    #[test]
    fn list_ids_and_github_links_name_the_repo() {
        assert_eq!(
            github_repo("furrVIco/furrVI-launcher").as_deref(),
            Some("furrVIco/furrVI-launcher")
        );
        assert_eq!(
            github_repo("https://github.com/o/r.git").as_deref(),
            Some("o/r")
        );
        assert_eq!(github_repo("https://codeberg.org/o/r"), None);
        assert_eq!(github_repo("https://github.com/o/r.git#folder"), None);
        assert_eq!(github_repo("archive://00ff"), None);
        assert_eq!(github_repo("o/../x"), None);
    }

    #[test]
    fn github_s_answer_gives_the_tag_and_its_downloads() {
        let body = br#"{"tag_name":"v1.0.14","assets":[
            {"name":"FurrVI_1.0.14_x64-setup.exe","size":17362499,"digest":"sha256:ab",
             "browser_download_url":"https://github.com/furrVIco/furrVI-launcher/releases/download/v1.0.14/FurrVI_1.0.14_x64-setup.exe"},
            {"name":"evil.exe","size":1,"browser_download_url":"https://example.com/evil.exe"},
            {"name":"..","size":1,"browser_download_url":"https://github.com/o/r/releases/download/v1/.."}
        ]}"#;
        let release = parse(body).unwrap();
        assert_eq!(release.tag, "v1.0.14");
        assert_eq!(release.assets.len(), 1);
        assert_eq!(release.assets[0].size, 17362499);
        assert_eq!(release.assets[0].digest.as_deref(), Some("sha256:ab"));
    }

    #[test]
    fn github_s_release_page_gives_the_downloads_while_the_api_is_limited() {
        // #346: the rows of FurrVI's `expanded_assets/v1.0.20` page, cut short.
        let digest = "5ad48935537c2363603096dfeac63eb1190d7d8998aa559de5a0ecee452485fe";
        let html = format!(
            r#"<ul>
        <li data-view-component="true" class="Box-row d-flex">
          <a href="/furrVIco/furrVI-launcher/releases/download/v1.0.20/FurrVI-Win10_1.0.20_x64-setup.exe" rel="nofollow" data-turbo="false" class="wb-break-all">
    <span data-view-component="true" class="Truncate-text">sha256:{digest}</span>
</div></li>
        <li data-view-component="true" class="Box-row d-flex">
          <a href="/furrVIco/furrVI-launcher/releases/download/v1.0.20/FurrVI_1.0.20_x64-setup.exe" rel="nofollow">
</div></li>
        <li data-view-component="true" class="Box-row d-flex">
          <a href="/furrVIco/furrVI-launcher/archive/refs/tags/v1.0.20.zip" rel="nofollow">Source code</a>
</div></li>
        <li><a href="//example.com/releases/download/v1/evil.exe">x</a></li>
        <li><a href="/o/r/releases/download/v1/..">x</a></li>
</ul>"#
        );
        let assets = assets_of_page(&html);
        let names: Vec<&str> = assets.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "FurrVI-Win10_1.0.20_x64-setup.exe",
                "FurrVI_1.0.20_x64-setup.exe"
            ]
        );
        assert_eq!(
            assets[0].url,
            "https://github.com/furrVIco/furrVI-launcher/releases/download/v1.0.20/FurrVI-Win10_1.0.20_x64-setup.exe"
        );
        assert_eq!(assets[0].digest, Some(format!("sha256:{digest}")));
        assert_eq!(assets[1].digest, None);
        assert_eq!(assets[0].size, 0);
        // The same choice as from the API's answer.
        let pc = Pc {
            os: Os::Windows,
            arm: false,
            windows10: false,
        };
        let (chosen, kind) = choose(&assets, &pc).unwrap();
        assert_eq!(
            (chosen.name.as_str(), kind),
            ("FurrVI_1.0.20_x64-setup.exe", Kind::Setup)
        );
    }

    #[test]
    fn the_latest_redirect_names_the_tag_or_no_release() {
        let at = "https://github.com/furrVIco/furrVI-launcher/releases/tag/v1.0.20";
        assert_eq!(tag_of_location(at), Some("v1.0.20"));
        assert_eq!(
            tag_of_location("https://github.com/o/r/releases/tag/v1%2Bx?x=1"),
            Some("v1%2Bx")
        );
        assert_eq!(percent_decode("v1%2Bx"), "v1+x");
        assert_eq!(percent_decode("100%"), "100%");
        // A repo without a release is sent to its release list.
        assert_eq!(
            tag_of_location("https://github.com/octocat/Hello-World/releases"),
            None
        );
    }

    #[test]
    fn github_s_release_list_page_names_the_newest_release() {
        // #350 while the API is limited: scarlett-layer has only pre-releases, which
        // `releases/latest` does not lead to; its list page is newest first.
        let html = r#"<div><a href="/jadeowaowa/scarlett-layer/releases/tag/v0.69.0-pre" class="Link--primary">v0.69.0-pre</a>
<a href="/jadeowaowa/scarlett-layer/releases/tag/v0.69.0-pre">again</a>
<a href="/jadeowaowa/scarlett-layer/releases/tag/v1.0.0-scarlett-layer">older</a></div>"#;
        assert_eq!(newest_tag_of_page(html), Some("v0.69.0-pre"));
        assert_eq!(
            newest_tag_of_page("<p>There aren't any releases here</p>"),
            None
        );
    }

    #[test]
    fn a_repo_with_only_pre_releases_installs_the_newest_that_is_not_a_draft() {
        // #350: scarlett-layer's releases are all pre-releases; GitHub's list is newest first.
        let body = br#"[
            {"tag_name":"v0.70.0-draft","draft":true,"prerelease":true,"assets":[]},
            {"tag_name":"v0.69.0-pre","draft":false,"prerelease":true,"assets":[
                {"name":"scarlett-layer-v0.69.0-pre-win64.zip","size":2687044,
                 "browser_download_url":"https://github.com/o/r/releases/download/v0.69.0-pre/scarlett-layer-v0.69.0-pre-win64.zip"}]},
            {"tag_name":"v1.0.0-scarlett-layer","draft":false,"prerelease":true,"assets":[]}
        ]"#;
        let release = parse_newest(body).unwrap().unwrap();
        assert_eq!(release.tag, "v0.69.0-pre");
        assert_eq!(release.assets.len(), 1);
        assert_eq!(parse_newest(b"[]").unwrap(), None);
        assert!(parse_newest(b"{}").is_err());
    }

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("romevi-release-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_repo_without_rust_or_a_tauri_app_missing_its_files_is_not_built() {
        let none = temp("none");
        std::fs::write(none.join("README.md"), "ready-made programs").unwrap();
        assert!(unbuildable(&none).unwrap().contains("no Rust source"));

        // FurrVI: the app is one folder down and bundles files from outside the repo.
        let furrvi = temp("furrvi");
        let app = furrvi.join("src-tauri");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(furrvi.join("resources")).unwrap();
        std::fs::write(app.join("Cargo.toml"), "[package]").unwrap();
        std::fs::write(furrvi.join("resources/manifest.json"), "{}").unwrap();
        let config = r#"{"build":{"frontendDist":"../dist"},"bundle":{"resources":{
            "../resources/manifest.json":"manifest.json",
            "..\\..\\dist\\README.txt":"furrvi/README.txt"}}}"#;
        std::fs::write(app.join("tauri.conf.json"), config).unwrap();
        let why = unbuildable(&furrvi).unwrap();
        assert!(why.contains("../../dist/README.txt"), "{why}");

        // With its files in the repo, only the npm front end is missing; with that, it builds.
        let config =
            r#"{"build":{"frontendDist":"../dist"},"bundle":{"resources":["../resources/*"]}}"#;
        std::fs::write(app.join("tauri.conf.json"), config).unwrap();
        assert!(unbuildable(&furrvi).unwrap().contains("../dist"));
        std::fs::create_dir_all(furrvi.join("dist")).unwrap();
        assert_eq!(unbuildable(&furrvi), None);

        // A plain Cargo project is built as before.
        let plain = temp("plain");
        std::fs::write(plain.join("Cargo.toml"), "[workspace]").unwrap();
        assert_eq!(unbuildable(&plain), None);
        for dir in [none, furrvi, plain] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn tauri_s_missing_resource_in_a_build_log_calls_for_the_release() {
        let log = vec![
            "  thread 'main' (35560) panicked at build.rs:7:92:".to_string(),
            "  tauri build script failed: resource path `..\\..\\dist\\README.txt` doesn't exist"
                .to_string(),
        ];
        assert!(build_needs_release(&log));
        assert!(!build_needs_release(&[
            "error[E0425]: cannot find value".to_string()
        ]));
    }

    #[test]
    fn the_setup_s_maker_and_its_program_are_found() {
        assert_eq!(
            setup_maker(b"MZ....<assemblyIdentity name=\"Nullsoft.NSIS.exehead\""),
            Some(Maker::Nsis)
        );
        assert_eq!(setup_maker(b"MZ....JR.Inno.Setup"), Some(Maker::Inno));
        assert_eq!(setup_maker(b"MZ...."), None);
        let folder = PathBuf::from(r"C:\Games\romevi\target\x\from-release\app");
        assert_eq!(
            setup_arguments(Maker::Nsis, &folder),
            format!("/S /D={}", folder.display())
        );

        let installed = temp("installed");
        std::fs::write(installed.join("uninstall.exe"), b"MZ").unwrap();
        std::fs::write(installed.join("FurrVI.exe"), b"MZ").unwrap();
        assert_eq!(
            installed_program(&installed, "FurrVI_1.0.14_x64-setup.exe"),
            Some(PathBuf::from("FurrVI.exe"))
        );
        std::fs::write(installed.join("helper.exe"), b"MZ-larger").unwrap();
        assert_eq!(
            installed_program(&installed, "FurrVI-Win10_1.0.14_x64-setup.exe"),
            Some(PathBuf::from("FurrVI.exe"))
        );
        assert!(uninstaller(&installed).is_some());
        let _ = std::fs::remove_dir_all(installed);
    }

    #[test]
    fn a_repo_s_own_program_is_found_by_its_name() {
        // RAZDA4A-XEN: the build and its launcher at the top, runtimes' installers elsewhere.
        let repo = temp("prebuilt");
        for file in [
            "RAZDA4A XEN Launcher.exe",
            "RAZDA4A_XEN.exe",
            "VC_redist.x64.exe",
            "unins000.exe",
            "README.md",
        ] {
            std::fs::write(repo.join(file), b"MZ").unwrap();
        }
        std::fs::create_dir_all(repo.join("redist")).unwrap();
        std::fs::write(repo.join("redist/dxwebsetup.exe"), b"MZ").unwrap();
        let names = ["RAZDA4A-XEN", "RAZDA4A XEN"];
        assert_eq!(
            prebuilt_program(&repo, &names, Os::Windows),
            Some(PathBuf::from("RAZDA4A_XEN.exe"))
        );
        // The same rules as a release: no Windows program for Linux or macOS.
        assert_eq!(prebuilt_program(&repo, &names, Os::Linux), None);
        assert_eq!(prebuilt_program(&repo, &names, Os::Macos), None);
        // Several programs not named like the project are no guess; a lone one is the program.
        assert_eq!(prebuilt_program(&repo, &["Other"], Os::Windows), None);
        let lone = temp("prebuilt-lone");
        std::fs::create_dir_all(lone.join("bin")).unwrap();
        std::fs::write(lone.join("bin/game.exe"), b"MZ").unwrap();
        std::fs::write(lone.join("bin/vcredist_x64.exe"), b"MZ").unwrap();
        assert_eq!(
            prebuilt_program(&lone, &["Other"], Os::Windows),
            Some(PathBuf::from("bin").join("game.exe"))
        );
        let empty = temp("prebuilt-empty");
        assert_eq!(prebuilt_program(&empty, &names, Os::Windows), None);
        for dir in [repo, lone, empty] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn a_record_round_trips() {
        let dir = temp("record");
        let record = Record {
            tag: "v1.0.14".into(),
            asset: "FurrVI_1.0.14_x64-setup.exe".into(),
            kind: Kind::Setup,
            source: None,
        };
        write(&dir, &record).unwrap();
        assert_eq!(read(&dir), Some(record));
        let _ = std::fs::remove_dir_all(dir);
    }
}
