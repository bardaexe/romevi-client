// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! ReShade (reshade.me, by crosire): effects drawn over the game's picture, offered on the
//! Graphics tab of a build started through the larp launch profile (runtime/profile.rs), on
//! Windows. Opt-in: nothing is downloaded until the player presses Install, and the launcher
//! never hosts or mirrors ReShade or an effect package. Files come only from reshade.me and the
//! effect packages' own GitHub repositories.
//!
//! Adapted from Ignition (zro-zro-zro-zro/Ignition, MIT), ReShade.cs:
//! - larp draws with Direct3D 12 through DXGI, so ReShade goes beside `larp.exe` as `dxgi.dll`
//!   (Windows looks beside a program first for a DLL that is not one of its known system DLLs),
//!   with `ReShade.ini` beside it.
//! - The setup program's link and version are read from reshade.me's page (the setup without
//!   add-on support), the setup is downloaded, and `ReShade64.dll` is taken out of the ZIP
//!   appended to it. The setup is never run.
//! - Effect packages are ReShade's own list (`EffectPackages.ini` in crosire/reshade-shaders),
//!   each downloaded from its GitHub repository into `reshade-shaders\`, as ReShade's setup
//!   puts them: the package's `Shaders` and `Textures` folders, without the effects the list
//!   denies and without programs.
//! - A look is a preset file written into `reshade-presets\`, with Ignition's values.
//! - Off renames `dxgi.dll` to `dxgi.dll.off`.
//!
//! Beyond Ignition: every download has a size limit, the DLL must be a 64-bit Windows DLL that
//! names ReShade and carries its signature (reshade_signature.rs), ZIP entry paths go through build_zip's checks, and every file the launcher
//! puts in the program folder is listed in a small record kept, with a copy of each file, in the
//! launcher's own folder for the build (the `store`). Remove deletes only those files. When an
//! update or a reinstall replaces the program folder, [`follow`] puts them back from the copy.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Seconds to connect to ReShade's site.
const CONNECT_SECS: u64 = 20;
/// Seconds each read from ReShade's site may take.
const READ_SECS: u64 = 60;
/// ReShade's site.
pub(crate) const RESHADE_HTTP: crate::net::http::Http =
    crate::net::http::Http::split(CONNECT_SECS, READ_SECS);

/// ReShade's site: its page names the newest setup.
pub(crate) const SITE: &str = "https://reshade.me";
/// ReShade's list of effect packages, as its own setup reads it.
const PACKAGE_LIST: &str =
    "https://raw.githubusercontent.com/crosire/reshade-shaders/list/EffectPackages.ini";

/// The largest reshade.me page read, in bytes (4 MiB).
const MAX_PAGE: u64 = 4 << 20;
/// The largest effect package list read, in bytes (1 MiB).
const MAX_LIST: u64 = 1 << 20;
/// The setup is about 4 MB; anything far larger is not it.
const MAX_SETUP: u64 = 64 << 20;
/// The largest ReShade DLL taken out of the setup, in bytes (64 MiB).
const MAX_DLL: u64 = 64 << 20;
/// An effect package's ZIP, and everything taken out of it.
const MAX_PACKAGE: u64 = 256 << 20;
/// Bytes taken out of one effect package in all (1 GiB).
const MAX_PACKAGE_FILES: u64 = 1 << 30;
/// The most entries read from one effect package's ZIP.
const MAX_ENTRIES: usize = 20_000;
/// Bytes read from a download at a time (64 KiB).
const DOWNLOAD_BUFFER_BYTES: usize = 1 << 16;

const DLL: &str = "dxgi.dll";
const DLL_OFF: &str = "dxgi.dll.off";
pub(super) const INI: &str = "ReShade.ini";
const SHADERS: &str = "reshade-shaders";
const PRESETS: &str = "reshade-presets";
/// In the store: the record, and the copy of every file put in the program folder.
const RECORD: &str = "record.json";
const FILES: &str = "files";
const DOWNLOADS: &str = "download";

/// The packages the looks are made of.
pub(crate) const SWEETFX: &str = "SweetFX by CeeJay.dk";

/// Kinds of file never taken out of an effect package: programs and scripts.
const NEVER_COPIED: &[&str] = &[
    "exe", "dll", "addon", "addon32", "addon64", "bat", "cmd", "ps1", "vbs", "js", "msi", "com",
    "scr",
];

// ------------------------------------------------------------------ reshade.me and the setup

/// The newest setup on reshade.me's page: its version and link. Only the setup without add-on
/// support (`ReShade_Setup_6.8.0.exe`, not `..._Addon.exe`), which works with every game.
pub(crate) fn setup_link(page: &str) -> Option<(String, String)> {
    const MARK: &str = "/downloads/ReShade_Setup_";
    let mut best: Option<([u32; 3], String)> = None;
    let mut rest = page;
    while let Some(at) = rest.find(MARK) {
        rest = &rest[at + MARK.len()..];
        let Some(end) = rest.find(".exe") else {
            break;
        };
        let version = &rest[..end];
        let Some(key) = parse_version(version) else {
            continue;
        };
        if best.as_ref().is_none_or(|(seen, _)| key > *seen) {
            best = Some((key, version.to_owned()));
        }
    }
    best.map(|(_, version)| {
        let url = format!("{SITE}/downloads/ReShade_Setup_{version}.exe");
        (version, url)
    })
}

/// The most digits in one number of a ReShade version.
const VERSION_PART_MAX_DIGITS: usize = 6;

/// `6.8.0` as numbers; None for anything else.
fn parse_version(text: &str) -> Option<[u32; 3]> {
    let parts: Vec<&str> = text.split('.').collect();
    let [major, minor, patch] = parts.as_slice() else {
        return None;
    };
    let number = |part: &str| {
        (!part.is_empty()
            && part.len() <= VERSION_PART_MAX_DIGITS
            && part.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| part.parse().ok())
        .flatten()
    };
    Some([number(major)?, number(minor)?, number(patch)?])
}

/// Whether `latest` is a newer version than `installed`.
pub(crate) fn is_newer(latest: &str, installed: &str) -> bool {
    match (parse_version(latest), parse_version(installed)) {
        (Some(latest), Some(installed)) => latest > installed,
        _ => false,
    }
}

// The ZIP format's end of central directory record, from PKWARE's APPNOTE.TXT (section 4.3.16).
/// Bytes in the end record without its comment.
const ZIP_END_RECORD_BYTES: usize = 22;
/// The longest comment after the end record (its length is a 16-bit number).
const ZIP_COMMENT_MAX_BYTES: usize = 0xFFFF;
/// Offset of the central directory's size in the end record.
const ZIP_END_DIRECTORY_SIZE: usize = 12;
/// Offset of the central directory's offset in the end record.
const ZIP_END_DIRECTORY_OFFSET: usize = 16;

/// The ZIP appended to a setup program, cut out of it: the central directory's offsets count
/// from the ZIP's own start, so the start is the end record's place less the directory's size
/// and offset. None when there is no ZIP at the end.
pub(crate) fn appended_zip(bytes: &[u8]) -> Option<&[u8]> {
    const END: &[u8; 4] = b"PK\x05\x06";
    if bytes.len() < ZIP_END_RECORD_BYTES {
        return None;
    }
    // The end record is 22 bytes, followed by a comment of at most 65535.
    let lowest = bytes
        .len()
        .saturating_sub(ZIP_END_RECORD_BYTES + ZIP_COMMENT_MAX_BYTES);
    let end = (lowest..=bytes.len() - ZIP_END_RECORD_BYTES)
        .rev()
        .find(|&at| &bytes[at..at + END.len()] == END)?;
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let (size, offset) = (
        word(end + ZIP_END_DIRECTORY_SIZE),
        word(end + ZIP_END_DIRECTORY_OFFSET),
    );
    let start = end.checked_sub(size)?.checked_sub(offset)?;
    (start < end).then(|| &bytes[start..])
}

// From Microsoft's PE/COFF format specification (the "PE Format" page of the Windows docs).
/// Where the DOS header keeps the file offset of the `PE\0\0` signature (`e_lfanew`).
const PE_SIGNATURE_POINTER: usize = 0x3c;
/// Bytes in the `PE\0\0` signature.
const PE_SIGNATURE_BYTES: usize = 4;
/// Offset of the COFF header's `Machine` from the signature.
const PE_MACHINE: usize = 4;
/// Offset of the COFF header's `Characteristics` from the signature.
const PE_CHARACTERISTICS: usize = 22;
/// Offset of the optional header's magic number from the signature.
const PE_OPTIONAL_MAGIC: usize = 24;
/// `Machine` for x64 (`IMAGE_FILE_MACHINE_AMD64`).
const MACHINE_AMD64: u16 = 0x8664;
/// The characteristics flag of a DLL (`IMAGE_FILE_DLL`).
const FLAG_DLL: u16 = 0x2000;
/// The characteristics flag of a runnable image (`IMAGE_FILE_EXECUTABLE_IMAGE`).
const FLAG_EXECUTABLE: u16 = 0x0002;
/// The optional header's magic number for a 64-bit program (PE32+).
const PE32_PLUS_MAGIC: u16 = 0x20b;

/// Whether `bytes` are a 64-bit (x64) Windows DLL: MZ, then PE, machine AMD64, the DLL and
/// executable flags, and the PE32+ optional header.
pub(crate) fn is_pe64_dll(bytes: &[u8]) -> bool {
    let half = |at: usize| {
        bytes
            .get(at..at + 2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
    };
    let word = |at: usize| {
        bytes
            .get(at..at + 4)
            .map(|quad| u32::from_le_bytes([quad[0], quad[1], quad[2], quad[3]]) as usize)
    };
    if bytes.get(..2) != Some(b"MZ") {
        return false;
    }
    let Some(signature) = word(PE_SIGNATURE_POINTER) else {
        return false;
    };
    if signature.checked_add(PE_OPTIONAL_MAGIC + 2).is_none()
        || bytes.get(signature..signature + PE_SIGNATURE_BYTES) != Some(b"PE\0\0")
    {
        return false;
    }
    let flags = half(signature + PE_CHARACTERISTICS).unwrap_or(0);
    half(signature + PE_MACHINE) == Some(MACHINE_AMD64)
        && flags & FLAG_DLL != 0
        && flags & FLAG_EXECUTABLE != 0
        && half(signature + PE_OPTIONAL_MAGIC) == Some(PE32_PLUS_MAGIC)
}

/// Whether the DLL names ReShade in its file details (UTF-16 text, as its version resource
/// keeps it).
fn names_reshade(bytes: &[u8]) -> bool {
    let wide: Vec<u8> = "ReShade"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    bytes.windows(wide.len()).any(|window| window == wide)
}

fn not_reshade() -> String {
    msg_str!("The download from reshade.me is not ReShade: nothing was kept.").to_owned()
}

/// `ReShade64.dll` out of the setup program's appended ZIP, checked.
pub(crate) fn dll_from_setup(setup: &[u8]) -> Result<Vec<u8>, String> {
    let zip = appended_zip(setup).ok_or_else(not_reshade)?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|_| not_reshade())?;
    let mut entry = archive
        .by_name("ReShade64.dll")
        .map_err(|_| not_reshade())?;
    if entry.size() > MAX_DLL {
        return Err(not_reshade());
    }
    let mut dll = Vec::new();
    Read::take(&mut entry, MAX_DLL + 1)
        .read_to_end(&mut dll)
        .map_err(|_| not_reshade())?;
    if dll.len() as u64 > MAX_DLL || !is_pe64_dll(&dll) || !names_reshade(&dll) {
        return Err(not_reshade());
    }
    Ok(dll)
}

// ------------------------------------------------------------------ effect packages

/// One effect package from ReShade's list.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Package {
    pub name: String,
    pub description: String,
    /// Where its effects go, as parts under the program folder (`reshade-shaders`, ...).
    install: Vec<String>,
    texture_install: Option<Vec<String>>,
    download: String,
    /// Its GitHub page.
    pub repository: Option<String>,
    /// ReShade's setup always installs it.
    pub required: bool,
    /// ReShade's setup ticks it to start with.
    pub recommended: bool,
    deny: Vec<String>,
}

/// A list path (`.\reshade-shaders\Shaders\OtisFX`) as parts, only inside `reshade-shaders`.
fn inside_shaders(path: &str) -> Option<Vec<String>> {
    let path = path.trim();
    let path = path
        .strip_prefix(".\\")
        .or_else(|| path.strip_prefix("./"))
        .unwrap_or(path);
    let parts = crate::build::zip::entry_parts(path)?;
    match parts.first() {
        Some(first) if first.eq_ignore_ascii_case(SHADERS) => {
            Some(parts.into_iter().map(str::to_owned).collect())
        }
        _ => None,
    }
}

fn on_github(url: &str) -> bool {
    url.starts_with("https://github.com/")
}

/// ReShade's list of effect packages (`EffectPackages.ini`): only packages that download from
/// GitHub over https and install inside `reshade-shaders`.
pub(crate) fn parse_packages(text: &str) -> Vec<Package> {
    #[derive(Default)]
    struct Raw {
        name: String,
        description: String,
        install: String,
        texture: Option<String>,
        download: String,
        repository: Option<String>,
        required: bool,
        enabled: bool,
        deny: Vec<String>,
    }
    let mut raws: Vec<Raw> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            raws.push(Raw::default());
            continue;
        }
        let (Some(raw), Some((key, value))) = (raws.last_mut(), line.split_once('=')) else {
            continue;
        };
        let value = value.trim().to_owned();
        match key.trim() {
            "PackageName" => raw.name = value,
            "PackageDescription" => raw.description = value,
            "InstallPath" => raw.install = value,
            "TextureInstallPath" => raw.texture = Some(value),
            "DownloadUrl" => raw.download = value,
            "RepositoryUrl" => raw.repository = Some(value),
            "Required" => raw.required = value == "1",
            "Enabled" => raw.enabled = value == "1",
            "DenyEffectFiles" => {
                raw.deny = value
                    .split(',')
                    .map(|name| name.trim().to_owned())
                    .filter(|name| !name.is_empty())
                    .collect()
            }
            _ => {}
        }
    }
    raws.into_iter()
        .filter_map(|raw| {
            if raw.name.is_empty() || !on_github(&raw.download) {
                return None;
            }
            let install = inside_shaders(&raw.install)?;
            let texture_install = match &raw.texture {
                Some(path) => Some(inside_shaders(path)?),
                None => None,
            };
            Some(Package {
                name: raw.name,
                description: raw.description,
                install,
                texture_install,
                download: raw.download,
                repository: raw.repository.filter(|url| on_github(url)),
                required: raw.required,
                recommended: raw.required || raw.enabled,
                deny: raw.deny,
            })
        })
        .collect()
}

// ------------------------------------------------------------------ ReShade.ini

/// A value of an ini file (`[section]`, `key=value`), sections and keys in any case.
pub(crate) fn ini_get(text: &str, section: &str, key: &str) -> Option<String> {
    let mut current = "";
    for line in text.lines() {
        let line = line.trim();
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|inner| inner.strip_suffix(']'))
        {
            current = name.trim();
            continue;
        }
        if let Some((name, value)) = line.split_once('=') {
            if current.eq_ignore_ascii_case(section) && name.trim().eq_ignore_ascii_case(key) {
                return Some(value.trim().to_owned());
            }
        }
    }
    None
}

/// `text` with `key` in `section` set to `value`: replaced where it is, else added at the end
/// of its section (made at the end when missing). Lines end in CRLF, as ReShade writes them.
pub(crate) fn ini_set(text: &str, section: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let header = format!("[{section}]");
    let line = format!("{key}={value}");
    let start = lines
        .iter()
        .position(|have| have.trim().eq_ignore_ascii_case(&header));
    match start {
        None => {
            while lines.last().is_some_and(|last| last.trim().is_empty()) {
                lines.pop();
            }
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(header);
            lines.push(line);
        }
        Some(start) => {
            let end = (start + 1..lines.len())
                .find(|&i| lines[i].trim_start().starts_with('['))
                .unwrap_or(lines.len());
            let found = (start + 1..end).find(|&i| {
                lines[i]
                    .split_once('=')
                    .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case(key))
            });
            match found {
                Some(at) => lines[at] = line,
                None => {
                    let mut last = end;
                    while last > start + 1 && lines[last - 1].trim().is_empty() {
                        last -= 1;
                    }
                    lines.insert(last, line);
                }
            }
        }
    }
    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

/// ReShade.ini as the launcher sets it up (Ignition's choices): effects and textures under
/// `reshade-shaders`, Home opens its menu, Scroll Lock turns the effects on and off, Print
/// Screen saves a screenshot (PNG), only the effects in use are compiled, the controller stays
/// the game's, and the tutorial is skipped. Only values not there yet are added.
pub(crate) fn configured(text: &str) -> String {
    const DEFAULTS: &[(&str, &str, &str)] = &[
        (
            "GENERAL",
            "EffectSearchPaths",
            ".\\reshade-shaders\\Shaders\\**",
        ),
        (
            "GENERAL",
            "TextureSearchPaths",
            ".\\reshade-shaders\\Textures\\**",
        ),
        ("GENERAL", "PresetPath", ".\\ReShadePreset.ini"),
        ("GENERAL", "PerformanceMode", "0"),
        ("GENERAL", "SkipLoadingDisabledEffects", "1"),
        ("INPUT", "KeyOverlay", "36,0,0,0"),
        ("INPUT", "KeyEffects", "145,0,0,0"),
        ("INPUT", "KeyScreenshot", "44,0,0,0"),
        ("INPUT", "GamepadNavigation", "0"),
        ("OVERLAY", "TutorialProgress", "4"),
        ("OVERLAY", "ShowFPS", "0"),
        ("SCREENSHOT", "FileFormat", "1"),
    ];
    let mut text = text.to_owned();
    for (section, key, value) in DEFAULTS {
        if ini_get(&text, section, key).is_none() {
            text = ini_set(&text, section, key, value);
        }
    }
    text
}

// ------------------------------------------------------------------ looks

/// The looks offered (Ignition's): a preset each, written into `reshade-presets` the first time
/// it is picked; changes made in ReShade's menu in the game are saved into it. All but None use
/// SweetFX's effects. `own` is ReShade's own preset file, for effects set up in the game.
pub(crate) const LOOKS: &[&str] = &["none", "sharp", "vivid", "cinematic", "own"];

pub(crate) fn look_needs_sweetfx(id: &str) -> bool {
    matches!(id, "sharp" | "vivid" | "cinematic")
}

/// A look's preset, relative to the program folder.
fn look_file(id: &str) -> String {
    format!("{PRESETS}/romevi-{id}.ini")
}

/// `look_file` as ReShade.ini's PresetPath writes it.
fn look_setting(id: &str) -> String {
    if id == "own" {
        return ".\\ReShadePreset.ini".to_owned();
    }
    format!(".\\{}", look_file(id).replace('/', "\\"))
}

/// The look ReShade.ini points at: one of [`LOOKS`], `own` for any other preset.
pub(crate) fn look_of(ini: &str) -> &'static str {
    let path = ini_get(ini, "GENERAL", "PresetPath").unwrap_or_default();
    LOOKS
        .iter()
        .find(|id| **id != "own" && path.eq_ignore_ascii_case(&look_setting(id)))
        .copied()
        .unwrap_or("own")
}

/// A look's preset: plain ReShade configuration, the values Ignition writes (its ReShade.cs,
/// `LookText`), with the effects of SweetFX by CeeJay.dk.
fn look_text(id: &str) -> &'static str {
    match id {
        "sharp" => concat!(
            "Techniques=ContrastAdaptiveSharpen@CAS.fx\r\n",
            "TechniqueSorting=ContrastAdaptiveSharpen@CAS.fx\r\n\r\n",
            "[CAS.fx]\r\nContrast=0.000000\r\nSharpening=0.600000\r\n",
        ),
        "vivid" => concat!(
            "Techniques=Vibrance@Vibrance.fx,Curves@Curves.fx,ContrastAdaptiveSharpen@CAS.fx\r\n",
            "TechniqueSorting=Vibrance@Vibrance.fx,Curves@Curves.fx,ContrastAdaptiveSharpen@CAS.fx\r\n\r\n",
            "[CAS.fx]\r\nContrast=0.000000\r\nSharpening=0.400000\r\n\r\n",
            "[Curves.fx]\r\nContrast=0.150000\r\nFormula=4\r\nMode=0\r\n\r\n",
            "[Vibrance.fx]\r\nVibrance=0.250000\r\nVibranceRGBBalance=1.000000,1.000000,1.000000\r\nVibrance_Luma=0\r\n",
        ),
        "cinematic" => concat!(
            "Techniques=Tonemap@Tonemap.fx,Curves@Curves.fx,Vignette@Vignette.fx,FilmGrain@FilmGrain.fx\r\n",
            "TechniqueSorting=Tonemap@Tonemap.fx,Curves@Curves.fx,Vignette@Vignette.fx,FilmGrain@FilmGrain.fx\r\n\r\n",
            "[Curves.fx]\r\nContrast=0.250000\r\nFormula=4\r\nMode=0\r\n\r\n",
            "[FilmGrain.fx]\r\nIntensity=0.150000\r\nMean=0.500000\r\nSignalToNoiseRatio=6\r\nVariance=0.400000\r\n\r\n",
            "[Tonemap.fx]\r\nBleach=0.100000\r\nDefog=0.000000\r\nExposure=0.000000\r\nFogColor=0.000000,0.000000,1.000000\r\nGamma=1.000000\r\nSaturation=-0.100000\r\n\r\n",
            "[Vignette.fx]\r\nAmount=-0.500000\r\nCenter=0.500000,0.500000\r\nRadius=1.600000\r\nRatio=1.000000\r\nSlope=2\r\nType=0\r\n",
        ),
        _ => "Techniques=\r\nTechniqueSorting=\r\n",
    }
}

// ------------------------------------------------------------------ the record and the folder

/// What the launcher put in a program folder, kept in the store beside a copy of each file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Record {
    pub version: String,
    pub dll_sha256: String,
    pub dll_bytes: u64,
    pub on: bool,
    /// The launcher wrote ReShade.ini (there was none): Remove deletes it.
    pub ini: bool,
    /// Each effect package's files, relative to the program folder, `/` between folders.
    pub packages: BTreeMap<String, Vec<String>>,
    /// The look presets the launcher wrote, relative to the program folder.
    pub looks: Vec<String>,
}

pub(super) fn read_record(store: &Path) -> Option<Record> {
    serde_json::from_slice(&fs::read(store.join(RECORD)).ok()?).ok()
}

fn write_record(store: &Path, record: &Record) -> Result<(), String> {
    fs::create_dir_all(store).map_err(failed)?;
    let bytes = serde_json::to_vec_pretty(record).map_err(|error| error.to_string())?;
    write_atomic(&store.join(RECORD), &bytes)
}

fn failed(error: impl std::fmt::Display) -> String {
    msg!("Could not change ReShade's files: {error}")
}

/// A relative path the launcher made (`/` between parts) under `root`.
fn under(root: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(root.to_path_buf(), |path, part| path.join(part))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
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

/// Writes a file into the program folder and its copy into the store.
pub(super) fn place(dir: &Path, store: &Path, relative: &str, bytes: &[u8]) -> Result<(), String> {
    write_atomic(&under(dir, relative), bytes)?;
    write_atomic(&under(&store.join(FILES), relative), bytes)
}

pub(super) fn sha256(bytes: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Whether `path` is the DLL the record names (by its SHA-256).
fn is_ours(path: &Path, record: &Record) -> bool {
    !record.dll_sha256.is_empty()
        && fs::read(path).is_ok_and(|bytes| sha256(&bytes) == record.dll_sha256)
}

/// A quick look for the window: the file is there with the recorded size.
fn looks_ours(path: &Path, record: &Record) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() == record.dll_bytes)
}

/// ReShade in a program folder, for the window.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct State {
    pub installed: bool,
    pub on: bool,
    pub version: Option<String>,
    /// A `dxgi.dll` the launcher did not put there (another tool's): left alone.
    pub foreign: bool,
    /// Installed, but its DLL is gone from the program folder (an update replaced the folder);
    /// it is put back at the next Play.
    pub missing: bool,
    /// One of [`LOOKS`].
    pub look: &'static str,
    /// The effect packages installed, by name.
    pub packages: Vec<String>,
}

pub(crate) fn state(dir: &Path, store: &Path) -> State {
    let dll = dir.join(DLL);
    let Some(record) = read_record(store) else {
        return State {
            foreign: dll.exists(),
            look: "none",
            ..State::default()
        };
    };
    let on = looks_ours(&dll, &record);
    let off = looks_ours(&dir.join(DLL_OFF), &record);
    let ini = fs::read_to_string(dir.join(INI)).unwrap_or_default();
    State {
        installed: true,
        on,
        version: Some(record.version.clone()),
        foreign: dll.exists() && !on,
        missing: !on && !off,
        look: look_of(&ini),
        packages: record.packages.keys().cloned().collect(),
    }
}

/// Puts ReShade's DLL (out of the setup) beside the program, on unless it was off before, and
/// sets up ReShade.ini. A `dxgi.dll` that is not the launcher's is never replaced.
pub(crate) fn install(dir: &Path, store: &Path, version: &str, dll: &[u8]) -> Result<(), String> {
    let mut record = read_record(store).unwrap_or_default();
    for name in [DLL, DLL_OFF] {
        let path = dir.join(name);
        if path.exists() && !is_ours(&path, &record) {
            return Err(foreign());
        }
    }
    let first = record.dll_sha256.is_empty();
    let on = first || record.on;
    let (target, other) = if on { (DLL, DLL_OFF) } else { (DLL_OFF, DLL) };
    if dir.join(other).exists() {
        fs::remove_file(dir.join(other)).map_err(failed)?;
    }
    write_atomic(&dir.join(target), dll)?;
    write_atomic(&store.join(FILES).join(DLL), dll)?;
    let ini_path = dir.join(INI);
    let before = fs::read_to_string(&ini_path).ok();
    if before.is_none() {
        record.ini = true;
    }
    let ini = configured(before.as_deref().unwrap_or(""));
    place(dir, store, INI, ini.as_bytes())?;
    record.version = version.to_owned();
    record.dll_sha256 = sha256(dll);
    record.dll_bytes = dll.len() as u64;
    record.on = on;
    write_record(store, &record)
}

fn foreign() -> String {
    msg_str!("This build's folder already has a dxgi.dll that is not the launcher's ReShade. It is left alone, so ReShade cannot go beside it.").to_owned()
}

fn need_install() -> String {
    msg_str!("Install ReShade first.").to_owned()
}

/// Turns ReShade on or off: `dxgi.dll` is renamed to `dxgi.dll.off` and back.
pub(crate) fn set_on(dir: &Path, store: &Path, on: bool) -> Result<(), String> {
    let mut record = read_record(store).ok_or_else(need_install)?;
    let (from, to) = if on { (DLL_OFF, DLL) } else { (DLL, DLL_OFF) };
    let (from, to) = (dir.join(from), dir.join(to));
    if to.exists() || (from.exists() && !is_ours(&from, &record)) {
        if !is_ours(&to, &record) {
            return Err(foreign());
        }
    } else if is_ours(&from, &record) {
        fs::rename(&from, &to).map_err(failed)?;
    } else {
        return Err(msg_str!(
            "ReShade's files are not in this build's folder. Press Play once to put them back, or install ReShade again."
        )
        .to_owned());
    }
    record.on = on;
    write_record(store, &record)
}

/// Takes out every file the launcher put there (and nothing else), then the store.
pub(crate) fn remove(dir: &Path, store: &Path) -> Result<(), String> {
    let Some(record) = read_record(store) else {
        return Ok(());
    };
    for name in [DLL, DLL_OFF] {
        let path = dir.join(name);
        if is_ours(&path, &record) {
            fs::remove_file(&path).map_err(failed)?;
        }
    }
    let mut files: Vec<&String> = record.packages.values().flatten().collect();
    files.extend(&record.looks);
    for relative in files {
        let path = under(dir, relative);
        if path.is_file() {
            fs::remove_file(&path).map_err(failed)?;
        }
    }
    if record.ini {
        let _ = fs::remove_file(dir.join(INI));
    }
    for folder in [SHADERS, PRESETS] {
        remove_empty(&dir.join(folder));
    }
    fs::remove_dir_all(store).map_err(failed)
}

/// Deletes the empty folders in `dir`, then `dir` itself if it is empty.
fn remove_empty(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                remove_empty(&entry.path());
            }
        }
    }
    let _ = fs::remove_dir(dir);
}

/// Sets the look: its preset is written the first time (and kept after that, with the changes
/// made in the game), and ReShade.ini points at it.
pub(crate) fn set_look(dir: &Path, store: &Path, id: &str) -> Result<(), String> {
    let mut record = read_record(store).ok_or_else(need_install)?;
    if !LOOKS.contains(&id) {
        return Err("unknown look".into());
    }
    if id != "own" {
        let file = look_file(id);
        if !under(dir, &file).is_file() {
            place(dir, store, &file, look_text(id).as_bytes())?;
        }
        if !record.looks.contains(&file) {
            record.looks.push(file);
        }
    }
    let ini = fs::read_to_string(dir.join(INI)).unwrap_or_default();
    let ini = ini_set(
        &configured(&ini),
        "GENERAL",
        "PresetPath",
        &look_setting(id),
    );
    place(dir, store, INI, ini.as_bytes())?;
    write_record(store, &record)
}

/// One file of a package's ZIP to take: its index and where it goes.
struct Take {
    index: usize,
    to: Vec<String>,
}

/// The folder of a package's ZIP that holds `kind` (`Shaders`, `Textures`): the shallowest
/// folder of that name, else the folder of the shallowest file with one of `extensions`.
fn source_folder(files: &[Vec<String>], kind: &str, extensions: &[&str]) -> Option<Vec<String>> {
    let named = files
        .iter()
        .flat_map(|parts| {
            (1..parts.len())
                .filter(|&depth| parts[depth - 1].eq_ignore_ascii_case(kind))
                .map(|depth| parts[..depth].to_vec())
        })
        .min_by_key(Vec::len);
    named.or_else(|| {
        files
            .iter()
            .filter(|parts| extensions.iter().any(|ext| has_extension(parts, ext)))
            .min_by_key(|parts| parts.len())
            .map(|parts| parts[..parts.len() - 1].to_vec())
    })
}

fn has_extension(parts: &[String], extension: &str) -> bool {
    parts.last().is_some_and(|name| {
        Path::new(name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
    })
}

/// What to take out of a package's ZIP (its files' paths, by index), as ReShade's setup
/// does: the effects folder into the package's install path, the textures folder into its
/// texture path, without denied effects or programs.
fn plan(package: &Package, files: &[(usize, Vec<String>)]) -> Result<Vec<Take>, String> {
    let paths: Vec<Vec<String>> = files.iter().map(|(_, parts)| parts.clone()).collect();
    let effects = source_folder(&paths, "Shaders", &["fx"]).ok_or_else(|| {
        msg!(
            "{name} has no effects in it: nothing was kept.",
            name = package.name
        )
    })?;
    let textures = package.texture_install.as_ref().and_then(|install| {
        source_folder(&paths, "Textures", &["png", "jpg", "jpeg", "dds"])
            .filter(|folder| !folder.starts_with(&effects))
            .map(|folder| (folder, install.clone()))
    });
    let mut takes = Vec::new();
    for (index, parts) in files {
        let name = parts.last().map(String::as_str).unwrap_or("");
        let extension = Path::new(name)
            .extension()
            .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if NEVER_COPIED.contains(&extension.as_str()) {
            continue;
        }
        let place = if parts.starts_with(&effects) && parts.len() > effects.len() {
            if package
                .deny
                .iter()
                .any(|deny| deny.eq_ignore_ascii_case(name))
            {
                continue;
            }
            Some((&effects, &package.install))
        } else {
            textures
                .as_ref()
                .filter(|(folder, _)| parts.starts_with(folder) && parts.len() > folder.len())
                .map(|(folder, install)| (folder, install))
        };
        if let Some((folder, install)) = place {
            let mut to = install.clone();
            to.extend(parts[folder.len()..].iter().cloned());
            takes.push(Take { index: *index, to });
        }
    }
    Ok(takes)
}

/// Takes a downloaded package's effects and textures into the program folder (and their copy
/// into the store), and lists them in the record.
pub(crate) fn install_package(
    dir: &Path,
    store: &Path,
    package: &Package,
    zip_path: &Path,
) -> Result<(), String> {
    let mut record = read_record(store).ok_or_else(need_install)?;
    let broken = |error: zip::result::ZipError| {
        msg!(
            "{name} could not be read: {error}. Nothing was kept.",
            name = package.name
        )
    };
    let file = fs::File::open(zip_path).map_err(failed)?;
    let mut archive = zip::ZipArchive::new(file).map_err(broken)?;
    if archive.len() > MAX_ENTRIES {
        return Err(too_large());
    }
    let mut files = Vec::new();
    let mut total = 0u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(broken)?;
        if entry.is_dir() || entry.is_symlink() {
            continue;
        }
        let raw = entry.name().map_err(broken)?.into_owned();
        // A path that would leave the folder is never taken.
        let Some(parts) = crate::build::zip::entry_parts(&raw) else {
            continue;
        };
        if parts.is_empty() {
            continue;
        }
        total = total.saturating_add(entry.size());
        files.push((index, parts.into_iter().map(str::to_owned).collect()));
    }
    if total > MAX_PACKAGE_FILES {
        return Err(too_large());
    }
    let takes = plan(package, &files)?;
    let mut placed = Vec::new();
    // What was placed is recorded even when a later file fails, so Remove can take it out.
    let mut taken = 0u64;
    let mut outcome = Ok(());
    for take in takes {
        let result = archive
            .by_index(take.index)
            .map_err(broken)
            .and_then(|mut entry| {
                let mut bytes = Vec::new();
                Read::take(&mut entry, MAX_PACKAGE_FILES + 1 - taken)
                    .read_to_end(&mut bytes)
                    .map_err(failed)?;
                taken += bytes.len() as u64;
                if taken > MAX_PACKAGE_FILES {
                    return Err(too_large());
                }
                let relative = take.to.join("/");
                place(dir, store, &relative, &bytes)?;
                placed.push(relative);
                Ok(())
            });
        if result.is_err() {
            outcome = result;
            break;
        }
    }
    placed.sort();
    placed.dedup();
    let entry = record.packages.entry(package.name.clone()).or_default();
    entry.extend(placed);
    entry.sort();
    entry.dedup();
    write_record(store, &record)?;
    outcome
}

fn too_large() -> String {
    msg_str!("The download is larger than it should be: nothing was kept.").to_owned()
}

/// Takes a package's files out, but those another installed package brought too.
pub(crate) fn remove_package(dir: &Path, store: &Path, name: &str) -> Result<(), String> {
    let mut record = read_record(store).ok_or_else(need_install)?;
    let Some(files) = record.packages.remove(name) else {
        return Ok(());
    };
    let kept: std::collections::HashSet<String> = record
        .packages
        .values()
        .flatten()
        .map(|file| file.to_ascii_lowercase())
        .collect();
    for relative in files {
        if kept.contains(&relative.to_ascii_lowercase()) {
            continue;
        }
        let _ = fs::remove_file(under(dir, &relative));
        let _ = fs::remove_file(under(&store.join(FILES), &relative));
    }
    remove_empty(&dir.join(SHADERS));
    // The looks are made of SweetFX's effects: without it, the look in use would show nothing.
    if name == SWEETFX {
        let ini = fs::read_to_string(dir.join(INI)).unwrap_or_default();
        if look_needs_sweetfx(look_of(&ini)) {
            write_record(store, &record)?;
            return set_look(dir, store, "none");
        }
    }
    write_record(store, &record)
}

/// After an update or a reinstall replaced the program folder: puts ReShade's files back from
/// the store. While they are there, the settings ReShade keeps beside the program (ReShade.ini,
/// the looks, changed in the game) are copied into the store instead, so a later replacement
/// keeps them. Returns a line for the job's log when something was put back or could not be.
pub(crate) fn follow(dir: &Path, store: &Path) -> Option<String> {
    let record = read_record(store)?;
    let wanted = dir.join(if record.on { DLL } else { DLL_OFF });
    let other = dir.join(if record.on { DLL_OFF } else { DLL });
    if wanted.exists() || other.exists() {
        let mut keep: Vec<String> = record.looks.clone();
        keep.push(INI.to_owned());
        for relative in keep {
            if let Ok(bytes) = fs::read(under(dir, &relative)) {
                let _ = write_atomic(&under(&store.join(FILES), &relative), &bytes);
            }
        }
        return None;
    }
    if dir.join(DLL).exists() {
        return Some(
            "A dxgi.dll that is not the launcher's ReShade is beside the program: ReShade was not put back."
                .into(),
        );
    }
    let copy = store.join(FILES);
    match fs::read(copy.join(DLL)) {
        Ok(dll) if sha256(&dll) == record.dll_sha256 => {
            if let Err(error) = write_atomic(&wanted, &dll) {
                return Some(format!("Could not put ReShade back: {error}"));
            }
        }
        _ => {
            return Some(
                "ReShade's files are gone from the build's folder and the launcher's copy is missing: install it again on the Graphics tab."
                    .into(),
            )
        }
    }
    let mut files: Vec<&String> = record.packages.values().flatten().collect();
    files.extend(&record.looks);
    let ini = INI.to_owned();
    files.push(&ini);
    let mut missing = 0;
    for relative in files {
        let to = under(dir, relative);
        if to.exists() {
            continue;
        }
        match fs::read(under(&copy, relative)) {
            Ok(bytes) => {
                if write_atomic(&to, &bytes).is_err() {
                    missing += 1;
                }
            }
            Err(_) => missing += 1,
        }
    }
    let gaps = if missing > 0 {
        format!(" {missing} of its files could not be put back.")
    } else {
        String::new()
    };
    Some(format!(
        "Put ReShade {} back beside the program from the launcher's copy (the build's folder was replaced).{gaps}",
        record.version
    ))
}

// ------------------------------------------------------------------ downloads

/// A host the downloads may come from or be sent on to.
fn allowed(url: &str) -> bool {
    [
        "https://reshade.me/",
        "https://github.com/",
        "https://codeload.github.com/",
        "https://raw.githubusercontent.com/",
    ]
    .iter()
    .any(|host| url.starts_with(host))
}

fn get(url: &str, max: u64, progress: &dyn Fn(u64)) -> Result<Vec<u8>, String> {
    let unreachable = |error: &dyn std::fmt::Display| msg!("Could not download {url}: {error}");
    if !allowed(url) {
        return Err(unreachable(&"not an allowed address"));
    }
    let agent = RESHADE_HTTP.agent();
    let response = agent.get(url).call().map_err(|error| unreachable(&error))?;
    if !allowed(response.get_url()) {
        return Err(unreachable(&"sent on to another site"));
    }
    if response
        .header("Content-Length")
        .and_then(|length| length.parse::<u64>().ok())
        .is_some_and(|length| length > max)
    {
        return Err(too_large());
    }
    let mut reader = response.into_reader().take(max + 1);
    let mut bytes = Vec::new();
    let mut buffer = vec![0u8; DOWNLOAD_BUFFER_BYTES];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| unreachable(&error))?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..read]);
        progress(bytes.len() as u64);
    }
    if bytes.len() as u64 > max {
        return Err(too_large());
    }
    Ok(bytes)
}

/// The newest ReShade on reshade.me: its version and the setup's link.
pub(crate) fn latest() -> Result<(String, String), String> {
    let page = get(&format!("{SITE}/"), MAX_PAGE, &|_| {})?;
    setup_link(&String::from_utf8_lossy(&page))
        .ok_or_else(|| msg_str!("reshade.me did not say which ReShade is the newest.").to_owned())
}

/// ReShade's list of effect packages, from GitHub; the copy kept in `cache` when GitHub cannot
/// be reached.
pub(crate) fn packages(cache: &Path) -> Result<Vec<Package>, String> {
    match get(PACKAGE_LIST, MAX_LIST, &|_| {}) {
        Ok(bytes) => {
            let _ = write_atomic(cache, &bytes);
            Ok(parse_packages(&String::from_utf8_lossy(&bytes)))
        }
        Err(error) => match fs::read(cache) {
            Ok(bytes) => Ok(parse_packages(&String::from_utf8_lossy(&bytes))),
            Err(_) => Err(error),
        },
    }
}

/// The copy of the package list kept between starts, read without going online.
pub(crate) fn cached_packages(cache: &Path) -> Vec<Package> {
    fs::read(cache)
        .map(|bytes| parse_packages(&String::from_utf8_lossy(&bytes)))
        .unwrap_or_default()
}

/// Downloads the setup from reshade.me and puts ReShade beside the program.
pub(crate) fn download_and_install(
    dir: &Path,
    store: &Path,
    (version, url): &(String, String),
    progress: &dyn Fn(u64),
) -> Result<(), String> {
    let setup = get(url, MAX_SETUP, progress)?;
    let dll = super::reshade_signature::signed(store, dll_from_setup(&setup)?)?;
    install(dir, store, version, &dll)
}

/// Downloads a package from its GitHub repository and takes it into the program folder.
pub(crate) fn download_package(
    dir: &Path,
    store: &Path,
    package: &Package,
    progress: &dyn Fn(u64),
) -> Result<(), String> {
    let bytes = get(&package.download, MAX_PACKAGE, progress)?;
    let downloads = store.join(DOWNLOADS);
    fs::create_dir_all(&downloads).map_err(failed)?;
    let file = downloads.join(format!("package-{}.zip", std::process::id()));
    fs::write(&file, &bytes).map_err(failed)?;
    let result = install_package(dir, store, package, &file);
    let _ = fs::remove_dir_all(&downloads);
    result
}

// ------------------------------------------------------------------ the window's view of the work

/// What runs in the background, for the window: one download at a time.
#[derive(Clone, Debug, Default)]
pub(crate) struct Work {
    /// The build a download runs for, and what it says.
    pub busy: Option<(String, String)>,
    /// Why the last change failed, and for which build.
    pub said: Option<(String, String)>,
    /// reshade.me's newest version and setup link, once looked up.
    pub latest: Option<(String, String)>,
    /// The effect packages, once read.
    pub packages: Vec<Package>,
    /// The check (newest version, list) runs or ran.
    pub checking: bool,
    pub checked: bool,
}

pub(crate) type Shared = Arc<Mutex<Work>>;

pub(crate) fn lock(work: &Shared) -> std::sync::MutexGuard<'_, Work> {
    work.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vl-reshade-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A tiny x64 DLL header that names ReShade, as `ReShade64.dll` would.
    fn fake_dll() -> Vec<u8> {
        let mut dll = vec![0u8; 512];
        dll[..2].copy_from_slice(b"MZ");
        dll[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        dll[0x80..0x84].copy_from_slice(b"PE\0\0");
        dll[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        dll[0x96..0x98].copy_from_slice(&0x2022u16.to_le_bytes());
        dll[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
        let name: Vec<u8> = "ReShade"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        dll[0x100..0x100 + name.len()].copy_from_slice(&name);
        dll
    }

    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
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

    /// A synthetic setup: a program's bytes, then a ZIP appended, as ReShade's setup is made.
    fn fake_setup(dll: &[u8]) -> Vec<u8> {
        let mut setup = b"MZ fake setup program, never run".to_vec();
        setup.extend(std::iter::repeat_n(0x90u8, 4096));
        setup.extend(zip_of(&[
            ("ReShade32.dll", b"32-bit"),
            ("ReShade64.dll", dll),
        ]));
        setup
    }

    #[test]
    fn finds_the_zip_appended_to_a_setup_and_takes_reshade64_out() {
        let dll = fake_dll();
        let setup = fake_setup(&dll);
        let zip = appended_zip(&setup).expect("the appended zip");
        assert!(zip.starts_with(b"PK\x03\x04"), "cut at the ZIP's own start");
        assert_eq!(dll_from_setup(&setup).unwrap(), dll);
        // A comment after the end record is allowed.
        let mut commented = fake_setup(&dll);
        let len = commented.len();
        commented[len - 2..].copy_from_slice(&5u16.to_le_bytes());
        commented.extend(b"hello");
        assert_eq!(dll_from_setup(&commented).unwrap(), dll);
        // No zip at all, or offsets pointing before the file's start.
        assert!(appended_zip(b"MZ just a program").is_none());
        let mut bad = setup.clone();
        let end = bad.len() - 22;
        bad[end + 16..end + 20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(appended_zip(&bad).is_none());
    }

    #[test]
    fn only_a_64_bit_reshade_dll_is_taken() {
        let dll = fake_dll();
        assert!(is_pe64_dll(&dll));
        let mut x86 = dll.clone();
        x86[0x84..0x86].copy_from_slice(&0x14cu16.to_le_bytes());
        assert!(!is_pe64_dll(&x86));
        let mut exe = dll.clone();
        exe[0x96..0x98].copy_from_slice(&0x0022u16.to_le_bytes());
        assert!(!is_pe64_dll(&exe));
        let mut pe32 = dll.clone();
        pe32[0x98..0x9a].copy_from_slice(&0x10bu16.to_le_bytes());
        assert!(!is_pe64_dll(&pe32));
        assert!(!is_pe64_dll(b"MZ"));
        let mut far = dll.clone();
        far[0x3c..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!is_pe64_dll(&far));
        // A DLL that does not name ReShade, or a 32-bit one, is refused from the setup.
        let mut other = dll.clone();
        other[0x100..0x110].fill(0);
        assert!(dll_from_setup(&fake_setup(&other)).is_err());
        assert!(dll_from_setup(&fake_setup(&x86)).is_err());
    }

    #[test]
    fn reads_the_newest_setup_from_reshades_page() {
        let page = r#"<a href="/downloads/ReShade_Setup_6.7.3.exe">old</a>
            <a href="/downloads/ReShade_Setup_6.8.0.exe">Download ReShade 6.8.0</a>
            <a href="/downloads/ReShade_Setup_6.9.0_Addon.exe">with full add-on support</a>
            <a href="/downloads/ReShade_Setup_6.10.x.exe">broken</a>"#;
        assert_eq!(
            setup_link(page),
            Some((
                "6.8.0".to_owned(),
                "https://reshade.me/downloads/ReShade_Setup_6.8.0.exe".to_owned()
            ))
        );
        assert_eq!(setup_link("<html>nothing here</html>"), None);
        assert!(is_newer("6.10.0", "6.9.2"));
        assert!(!is_newer("6.8.0", "6.8.0"));
        assert!(!is_newer("junk", "6.8.0"));
    }

    #[test]
    fn parses_reshades_list_of_effect_packages() {
        let list = "[00]\r\nEnabled=1\r\nRequired=1\r\nPackageName=Standard effects\r\nPackageDescription=A small set\r\nInstallPath=.\\reshade-shaders\\Shaders\r\nTextureInstallPath=.\\reshade-shaders\\Textures\r\nDownloadUrl=https://github.com/crosire/reshade-shaders/archive/slim.zip\r\nRepositoryUrl=https://github.com/crosire/reshade-shaders/tree/slim\r\n\r\n\
[01]\r\nEnabled=1\r\nPackageName=SweetFX by CeeJay.dk\r\nInstallPath=.\\reshade-shaders\\Shaders\r\nDownloadUrl=https://github.com/CeeJayDK/SweetFX/archive/master.zip\r\nDenyEffectFiles=Template.fx, Other.fx\r\n\r\n\
[02]\r\nPackageName=OtisFX by Otis_Inf\r\nInstallPath=.\\reshade-shaders\\Shaders\\OtisFX\r\nDownloadUrl=https://github.com/FransBouma/OtisFX/archive/master.zip\r\nRepositoryUrl=http://example.com\r\n\r\n\
[03]\r\nPackageName=Elsewhere\r\nInstallPath=.\\reshade-shaders\\..\\..\\Windows\r\nDownloadUrl=https://github.com/x/y/archive/master.zip\r\n\r\n\
[04]\r\nPackageName=Not GitHub\r\nInstallPath=.\\reshade-shaders\\Shaders\r\nDownloadUrl=https://example.com/a.zip\r\n\r\n\
[05]\r\nPackageName=Outside\r\nInstallPath=.\\Shaders\r\nDownloadUrl=https://github.com/x/y/archive/master.zip\r\n";
        let packages = parse_packages(list);
        let names: Vec<&str> = packages
            .iter()
            .map(|package| package.name.as_str())
            .collect();
        assert_eq!(names, ["Standard effects", SWEETFX, "OtisFX by Otis_Inf"]);
        assert!(packages[0].required && packages[0].recommended);
        assert!(!packages[1].required && packages[1].recommended);
        assert!(!packages[2].recommended);
        assert_eq!(packages[0].install, ["reshade-shaders", "Shaders"]);
        assert_eq!(
            packages[0].texture_install.as_deref(),
            Some(&["reshade-shaders".to_owned(), "Textures".to_owned()][..])
        );
        assert_eq!(packages[1].deny, ["Template.fx", "Other.fx"]);
        assert_eq!(
            packages[2].install,
            ["reshade-shaders", "Shaders", "OtisFX"]
        );
        assert_eq!(packages[2].repository, None, "only GitHub pages are linked");
    }

    #[test]
    fn ini_values_are_read_set_and_defaulted() {
        let text = "[GENERAL]\r\nPresetPath=.\\Mine.ini\r\n\r\n[INPUT]\r\nKeyOverlay=35,0,0,0\r\n";
        assert_eq!(
            ini_get(text, "general", "presetpath").as_deref(),
            Some(".\\Mine.ini")
        );
        let set = ini_set(text, "GENERAL", "PerformanceMode", "1");
        assert_eq!(
            ini_get(&set, "GENERAL", "PerformanceMode").as_deref(),
            Some("1")
        );
        assert!(set.find("PerformanceMode").unwrap() < set.find("[INPUT]").unwrap());
        let configured = configured(text);
        assert_eq!(
            ini_get(&configured, "INPUT", "KeyOverlay").as_deref(),
            Some("35,0,0,0"),
            "kept"
        );
        assert_eq!(
            ini_get(&configured, "INPUT", "KeyEffects").as_deref(),
            Some("145,0,0,0")
        );
        assert_eq!(look_of(&configured), "own");
        let sharp = ini_set(&configured, "GENERAL", "PresetPath", &look_setting("sharp"));
        assert_eq!(look_of(&sharp), "sharp");
    }

    #[test]
    fn on_and_off_rename_only_the_launchers_dll() {
        let dir = temp("toggle");
        let (program, store) = (dir.join("bin"), dir.join("store"));
        fs::create_dir_all(&program).unwrap();
        let dll = fake_dll();
        install(&program, &store, "6.8.0", &dll).unwrap();
        assert!(program.join(DLL).is_file());
        let status = state(&program, &store);
        assert!(status.installed && status.on && !status.foreign && !status.missing);
        set_on(&program, &store, false).unwrap();
        assert!(!program.join(DLL).exists() && program.join(DLL_OFF).is_file());
        assert!(!state(&program, &store).on);
        set_on(&program, &store, true).unwrap();
        assert!(program.join(DLL).is_file() && !program.join(DLL_OFF).exists());
        // Another tool's dxgi.dll is never renamed, replaced or removed.
        fs::remove_file(program.join(DLL)).unwrap();
        fs::write(program.join(DLL), b"someone else's").unwrap();
        assert!(set_on(&program, &store, false).is_err());
        assert!(install(&program, &store, "6.8.0", &dll).is_err());
        assert!(state(&program, &store).foreign);
        remove(&program, &store).unwrap();
        assert_eq!(fs::read(program.join(DLL)).unwrap(), b"someone else's");
        assert!(!store.exists() && !program.join(INI).exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn packages_looks_and_a_replaced_folder() {
        let dir = temp("packages");
        let (program, store) = (dir.join("bin"), dir.join("store"));
        fs::create_dir_all(&program).unwrap();
        fs::write(program.join("larp.exe"), b"program").unwrap();
        install(&program, &store, "6.8.0", &fake_dll()).unwrap();
        let package = parse_packages(
            "[01]\nPackageName=SweetFX by CeeJay.dk\nInstallPath=.\\reshade-shaders\\Shaders\nTextureInstallPath=.\\reshade-shaders\\Textures\nDownloadUrl=https://github.com/CeeJayDK/SweetFX/archive/master.zip\nDenyEffectFiles=Template.fx\n",
        )
        .remove(0);
        let zip = dir.join("sweetfx.zip");
        fs::write(
            &zip,
            zip_of(&[
                ("SweetFX-master/README.md", b"read me"),
                ("SweetFX-master/Shaders/CAS.fx", b"cas"),
                ("SweetFX-master/Shaders/SweetFX/Tools.fxh", b"tools"),
                ("SweetFX-master/Shaders/Template.fx", b"denied"),
                ("SweetFX-master/Shaders/evil.exe", b"never"),
                ("SweetFX-master/Textures/Noise.png", b"png"),
                ("../escape.fx", b"never"),
            ]),
        )
        .unwrap();
        install_package(&program, &store, &package, &zip).unwrap();
        let shaders = program.join(SHADERS).join("Shaders");
        assert!(shaders.join("CAS.fx").is_file());
        assert!(shaders.join("SweetFX").join("Tools.fxh").is_file());
        assert!(!shaders.join("Template.fx").exists() && !shaders.join("evil.exe").exists());
        assert!(program
            .join(SHADERS)
            .join("Textures")
            .join("Noise.png")
            .is_file());
        assert!(!dir.join("escape.fx").exists() && !program.join("README.md").exists());
        set_look(&program, &store, "sharp").unwrap();
        assert_eq!(state(&program, &store).look, "sharp");
        assert_eq!(state(&program, &store).packages, [SWEETFX]);

        // An update replaces the folder: the next follow puts ReShade back from the copy.
        fs::remove_dir_all(&program).unwrap();
        fs::create_dir_all(&program).unwrap();
        fs::write(program.join("larp.exe"), b"the new build").unwrap();
        assert!(state(&program, &store).missing);
        assert!(follow(&program, &store).is_some());
        assert!(program.join(DLL).is_file() && shaders.join("CAS.fx").is_file());
        assert_eq!(state(&program, &store).look, "sharp");
        assert!(
            follow(&program, &store).is_none(),
            "nothing to put back now"
        );

        // Taking SweetFX out takes its files and the look that needs it.
        remove_package(&program, &store, SWEETFX).unwrap();
        assert!(!shaders.join("CAS.fx").exists());
        assert_eq!(state(&program, &store).look, "none");
        remove(&program, &store).unwrap();
        let left: Vec<_> = fs::read_dir(&program)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["larp.exe"], "only the launcher's files were removed");
        let _ = fs::remove_dir_all(dir);
    }
}
