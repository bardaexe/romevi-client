// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Microsoft's D3D12 Agility SDK files: which version a program asks for, where a verified copy
//! is, and the fix that puts it beside the program.

use ring::digest::{digest, SHA256};
use std::io::Cursor;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
/// Microsoft's D3D12 Agility SDK files and the package that holds them. Each copy is
/// checked against a SHA-256: these when the project's own build names no version.
pub(crate) const AGILITY_PINNED: &[(&str, &str)] = &[
    (
        "D3D12Core.dll",
        "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0",
    ),
    (
        "d3d12SDKLayers.dll",
        "3140822f550003d322b0a0681e0c40af7364c561296a1d7eeb96b3258c9cd32d",
    ),
];

pub(crate) const PINNED_PACKAGE: &str = "1.620.2";

pub(crate) const PACKAGE_ID: &str = "microsoft.direct3d.d3d12";

/// The Agility SDK files the launcher knows how to install, in the casing they ship with.
pub(crate) const AGILITY_NAMES: [&str; 2] = ["D3D12Core.dll", "d3d12SDKLayers.dll"];

/// Each `D3D12\` file beside the exe must hash to one of the values listed for its
/// name. A project can name more than one hash near a file (its package's and the
/// file's own), so every name carries the set of acceptable SHA-256 hashes; an empty
/// set means "present".
pub(crate) type Agility = Vec<(String, Vec<String>)>;

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn sha256_hex(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(hex(digest(&SHA256, &bytes).as_ref()))
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    hex(digest(&SHA256, bytes).as_ref())
}

/// Writes `bytes` to `dest` only when they are the expected file, replacing any old copy.
pub(crate) fn write_verified(
    dest: &Path,
    bytes: &[u8],
    sha: &str,
    log: &dyn Fn(String),
) -> Result<(), String> {
    let got = sha256(bytes);
    if got != sha {
        return Err(format!(
            "{} did not pass the hash check ({got}, wanted {sha}).",
            dest.display()
        ));
    }
    let temporary = dest.with_extension("part");
    std::fs::write(&temporary, bytes)
        .map_err(|error| format!("Could not write {}: {error}", temporary.display()))?;
    std::fs::rename(&temporary, dest)
        .map_err(|error| format!("Could not place {}: {error}", dest.display()))?;
    log(format!("checked {} ({sha})", dest.display()));
    Ok(())
}

/// Whether `dir\D3D12` holds every Agility file at an accepted version. An empty
/// hash set (the project named a file but no hash) means "present".
pub(crate) fn agility_ok(dir: &Path, agility: &Agility) -> bool {
    agility.iter().all(|(name, shas)| {
        let path = dir.join("D3D12").join(name);
        if shas.is_empty() {
            path.is_file()
        } else {
            sha256_hex(&path).is_some_and(|got| shas.contains(&got))
        }
    })
}

/// Whether `dir` is a `D3D12` folder with every expected file.
pub(crate) fn agility_folder_ok(dir: &Path, agility: &Agility) -> bool {
    dir.file_name().is_some_and(|name| name == "D3D12")
        && agility.iter().all(|(name, shas)| {
            let path = dir.join(name);
            if shas.is_empty() {
                path.is_file()
            } else {
                sha256_hex(&path).is_some_and(|got| shas.contains(&got))
            }
        })
}

/// The folder named `D3D12` under `dir` that the build left the Agility SDK in.
pub(crate) fn find_agility_build(dir: &Path, depth: u32) -> Option<PathBuf> {
    if dir.file_name().is_some_and(|name| name == "D3D12") && dir.join("D3D12Core.dll").is_file() {
        return Some(dir.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            if let Some(found) = find_agility_build(&entry.path(), depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

/// Every 64-character hexadecimal string on `lines[start..start+window]`, lowercased,
/// in the order they appear. A project may write more than one (its package's hash and
/// the file's own), so every one is a candidate rather than just the first.
pub(crate) fn hashes_near(lines: &[&str], start: usize, window: usize) -> Vec<String> {
    let mut found = Vec::new();
    for line in lines.iter().skip(start).take(window) {
        let bytes = line.as_bytes();
        let mut run = 0;
        for (at, byte) in bytes.iter().enumerate() {
            if byte.is_ascii_hexdigit() {
                run += 1;
                if run == 64 {
                    found.push(line[at + 1 - 64..=at].to_ascii_lowercase());
                    run = 0;
                }
            } else {
                run = 0;
            }
        }
    }
    found
}

/// The file types a project's Agility version or hash may sit in: source, scripts,
/// build manifests (MSBuild, CMake, Cargo), config and docs.
pub(crate) const PROJECT_TEXT_EXTENSIONS: &[&str] = &[
    "rs", "ps1", "cmd", "bat", "sh", "py", "js", "ts", "cs", "cpp", "cc", "c", "h", "hpp", "lua",
    "toml", "json", "yml", "yaml", "ini", "cfg", "xml", "props", "targets", "csproj", "vcxproj",
    "sln", "cmake", "md", "txt",
];

/// A project's own text files (source, scripts, manifests), capped so a large repo is
/// still cheap to scan.
pub(crate) fn project_text_files(repo: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: u32, left: &mut usize, files: &mut Vec<PathBuf>) {
        if *left == 0 || depth == 0 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if *left == 0 {
                return;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                if !matches!(
                    name.as_str(),
                    ".git" | "target" | "node_modules" | "diagnostics" | "tests"
                ) {
                    walk(&path, depth - 1, left, files);
                }
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| {
                    PROJECT_TEXT_EXTENSIONS
                        .iter()
                        .any(|known| ext.eq_ignore_ascii_case(known))
                })
            {
                *left -= 1;
                files.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(repo, 5, &mut 400, &mut files);
    files
}

/// The Agility files a project's own build script checks, by searching its text files
/// for a file name followed by its SHA-256. Empty when it names none.
pub(crate) fn agility_from_project(repo: &Path) -> Agility {
    let mut found: Agility = Vec::new();
    for path in project_text_files(repo) {
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if meta.len() > 2_000_000 {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            for name in AGILITY_NAMES {
                if !line.contains(name) {
                    continue;
                }
                // Read at most six lines, but stop before the next line that names a
                // different file, so one file's hash is not taken for another's.
                let max = 6.min(lines.len() - i);
                let mut window = max;
                for ahead in 1..max {
                    if AGILITY_NAMES
                        .iter()
                        .any(|other| *other != name && lines[i + ahead].contains(other))
                    {
                        window = ahead;
                        break;
                    }
                }
                let shas = hashes_near(&lines, i, window);
                if shas.is_empty() {
                    continue;
                }
                let at = match found.iter().position(|(have, _)| have == name) {
                    Some(at) => at,
                    None => {
                        found.push((name.to_string(), Vec::new()));
                        found.len() - 1
                    }
                };
                for sha in shas {
                    if !found[at].1.contains(&sha) {
                        found[at].1.push(sha);
                    }
                }
            }
        }
    }
    found
}

/// Every Agility SDK version string on a line: `1.<minor>.<patch>` with `minor` at
/// least 600 (the first version this NuGet package carries). A file version's fourth
/// part is dropped, and a plain number like `1.0.0` or a Windows build is ignored.
pub(crate) fn versions_in(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    for token in line.split(|c: char| c != '.' && !c.is_ascii_digit()) {
        let parts: Vec<&str> = token.split('.').collect();
        if parts.len() < 3 || parts[0] != "1" {
            continue;
        }
        let Ok(minor) = parts[1].parse::<u32>() else {
            continue;
        };
        if minor < 600 || parts[2].parse::<u32>().is_err() {
            continue;
        }
        let version = format!("1.{minor}.{}", parts[2]);
        if !found.contains(&version) {
            found.push(version);
        }
    }
    found
}

/// The Agility SDK package versions a project pins (e.g. `1.614.1`), in the order found.
/// Read only from lines that name the NuGet package or one of its DLLs, so an unrelated
/// `1.x.y` elsewhere in the repo is not taken for the pinned version. Trying these first
/// fetches the right package directly, rather than hunting Microsoft's list by hash.
pub(crate) fn pinned_versions(repo: &Path) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for path in project_text_files(repo) {
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if meta.len() > 2_000_000 {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for line in text.lines() {
            let names_package = line.to_ascii_lowercase().contains(PACKAGE_ID)
                || AGILITY_NAMES.iter().any(|name| line.contains(name));
            if !names_package {
                continue;
            }
            for version in versions_in(line) {
                if !found.contains(&version) {
                    found.push(version);
                }
            }
        }
    }
    found
}

/// Whether the program at `exe` exports the two symbols the D3D12 loader reads to find
/// the Agility SDK: `D3D12SDKVersion` and `D3D12SDKPath`. Without them the `D3D12\`
/// folder beside the program is ignored and the inbox D3D12 runtime is used instead.
///
/// This looks for both names as NUL-terminated strings, which is how the export table
/// stores them. A name that appears only as ordinary text would also pass, so a `true`
/// is strong evidence rather than proof; a `false` is reliable.
pub(crate) fn exe_names_agility(exe: &Path) -> bool {
    let Ok(bytes) = std::fs::read(exe) else {
        return false;
    };
    ["D3D12SDKVersion", "D3D12SDKPath"].iter().all(|name| {
        let mut needle = name.as_bytes().to_vec();
        needle.push(0);
        bytes
            .windows(needle.len())
            .any(|window| window == needle.as_slice())
    })
}

/// Microsoft's packages by the SDK version a program exports as `D3D12SDKVersion` (the middle
/// number: 614 for 1.614.x), newest patch of each: the package, D3D12Core.dll, d3d12SDKLayers.dll.
/// The D3D12 loader uses `D3D12\` only when its D3D12Core.dll is that exact SDK version, so
/// a program asking for 614 fails to load 1.620's (#269, #284: vesper).
pub(crate) const AGILITY_BY_SDK: &[(u32, &str, &str, &str)] = &[
    (
        608,
        "1.608.3",
        "76d7f037d3e1473881ca52a3e4678b0ebe81e753e81512711f7d2a0e61d70683",
        "6bb9830981a5d53e6002ed9efd80a3f83b00cc9498c1958b3b7101e1a3e5f4b7",
    ),
    (
        610,
        "1.610.5",
        "55f32e6e464cdb507059b052e2d0bf89caa0a6e6a522fff6a8e35babc7a43385",
        "429902beb81627e80180b6f023ff1dab91962e8581b7ef0c69f7577fbe43464a",
    ),
    (
        611,
        "1.611.2",
        "31f364f2b3aa1753e7ba9ff912d0721c8f424be5fa14503efddafbb30c635d3b",
        "5dfc320d5ee27190181b1a63e74eb481b07ea727513dbeb38a96db6157969d24",
    ),
    (
        613,
        "1.613.3",
        "25054b020e107b19bb8cceaa7d07f9f727e3c10d4b53ff992ff4e9591ba471f2",
        "9a7b9784a62736b16ddd468b66821960b3588130c7adb060319d734bb19ef72e",
    ),
    (
        614,
        "1.614.1",
        "8a23d826b25b4329522ff451cb52b7f2b34d7f2913cfeb878371ce8bd765fe2d",
        "10a1bb05c914ff8dcea45b50166759edb970677e9458c34a1a99f7e0aee7be87",
    ),
    (
        615,
        "1.615.1",
        "07d286c306f8117321422affd9e6388c12d0fb4be1c7fc689d9e899324feeb24",
        "ec8027b0183d79b9877715e1f482ec516c2b878d4281e391d8445215ac54de33",
    ),
    (
        616,
        "1.616.1",
        "9e47f236fd3244ad88443a61f7d549eced052b42cb9bd78bbeb35a5918c25bb9",
        "0840ff2fbb677fc0019200d85eaf4bfe401b37b151e38311090f8dda47ea9173",
    ),
    (
        618,
        "1.618.5",
        "560f9574372a52ab66ad95ee1222f1eb4c9f6161d8f6b7b025d89f684b07246c",
        "bcec9e1315fb4dbc767371926fb5eb8281de1b3ab1fb530a636b3c193a9a2bbd",
    ),
    (
        619,
        "1.619.6",
        "37fa14281a58cc834076971873006feb8a8d25cddc908d1a345bda1b149ffc7d",
        "7ab48d56d1c18708ebcf16c7c9259b2d783e2b935b85add4a244573b9f03cab4",
    ),
    (
        620,
        "1.620.2",
        "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0",
        "3140822f550003d322b0a0681e0c40af7364c561296a1d7eeb96b3258c9cd32d",
    ),
    (
        621,
        "1.621.0",
        "156098a8827828f378fc62d1a148b44cd062429e7dec14f109540f7b5b2048df",
        "c88965578df1e99c12beb178c77aee0c0359c85f0f50e506cb08afe12ec10cdd",
    ),
];

pub(crate) fn known_set(core: &str, layers: &str) -> Agility {
    vec![
        ("D3D12Core.dll".to_string(), vec![core.to_string()]),
        ("d3d12SDKLayers.dll".to_string(), vec![layers.to_string()]),
    ]
}

/// The Microsoft package a known set of files comes from: the launcher's pinned one, or the
/// one for an SDK version in [`AGILITY_BY_SDK`].
pub(crate) fn known_package(agility: &Agility) -> Option<&'static str> {
    let pinned = known_set(AGILITY_PINNED[0].1, AGILITY_PINNED[1].1);
    if *agility == pinned {
        return Some(PINNED_PACKAGE);
    }
    AGILITY_BY_SDK
        .iter()
        .find(|(_, _, core, layers)| *agility == known_set(core, layers))
        .map(|(_, package, _, _)| *package)
}

/// The value of a 32-bit data export of a Windows program (`D3D12SDKVersion`), read from its
/// export table. `None` for another kind of file, or one that does not export `name`.
pub(crate) fn pe_export_u32(bytes: &[u8], name: &str) -> Option<u32> {
    let u16_at = |at: usize| {
        bytes
            .get(at..at.checked_add(2)?)
            .map(|s| u16::from_le_bytes([s[0], s[1]]))
    };
    let u32_at = |at: usize| {
        bytes
            .get(at..at.checked_add(4)?)
            .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    };
    if bytes.get(0..2)? != b"MZ" {
        return None;
    }
    let pe = u32_at(0x3c)? as usize;
    if bytes.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let coff = pe + 4;
    let sections = usize::from(u16_at(coff + 2)?);
    let optional = coff + 20;
    let directories = match u16_at(optional)? {
        0x20b => optional + 112,
        0x10b => optional + 96,
        _ => return None,
    };
    let section_table = optional + usize::from(u16_at(coff + 16)?);
    let offset = |rva: u32| -> Option<usize> {
        (0..sections.min(96)).find_map(|i| {
            let at = section_table + i * 40;
            let size = u32_at(at + 8)?.max(u32_at(at + 16)?);
            let va = u32_at(at + 12)?;
            let raw = u32_at(at + 20)?;
            (rva >= va && u64::from(rva) < u64::from(va) + u64::from(size))
                .then(|| (rva - va) as usize + raw as usize)
        })
    };
    let exports = u32_at(directories)?;
    if exports == 0 {
        return None;
    }
    let table = offset(exports)?;
    let count = u32_at(table + 24)? as usize;
    let functions = offset(u32_at(table + 28)?)?;
    let names = offset(u32_at(table + 32)?)?;
    let ordinals = offset(u32_at(table + 36)?)?;
    for i in 0..count.min(1 << 16) {
        let at = offset(u32_at(names + i * 4)?)?;
        let end = at + name.len();
        if bytes.get(at..end)? == name.as_bytes() && bytes.get(end) == Some(&0) {
            let ordinal = usize::from(u16_at(ordinals + i * 2)?);
            return u32_at(offset(u32_at(functions + ordinal * 4)?)?);
        }
    }
    None
}

/// The Agility SDK version a program asks the D3D12 loader for (614 for 1.614.x).
pub(crate) fn exe_agility_sdk(exe: &Path) -> Option<u32> {
    pe_export_u32(&std::fs::read(exe).ok()?, "D3D12SDKVersion")
}

/// Whether the Agility SDK files beside `exe` are the ones it asks for, checked, and the
/// program exports `D3D12SDKVersion` and `D3D12SDKPath`, so the D3D12 loader uses them.
pub(crate) fn agility_ready(exe: &Path, repo: &Path) -> bool {
    cfg!(windows)
        && exe
            .parent()
            .is_some_and(|dir| agility_ok(dir, &agility_for_exe(exe, repo)))
        && exe_names_agility(exe)
}

/// The files to install: the project's own pinned set, else Microsoft's current one.
#[cfg(test)]
pub(crate) fn agility_for(repo: &Path) -> Agility {
    let own = agility_from_project(repo);
    if own.iter().any(|(name, _)| name == "D3D12Core.dll") {
        own
    } else {
        known_set(AGILITY_PINNED[0].1, AGILITY_PINNED[1].1)
    }
}

/// The files to install for the program `exe`: the project's own pinned set, else Microsoft's
/// package of the SDK version the program exports, else the launcher's pinned one.
pub(crate) fn agility_for_exe(exe: &Path, repo: &Path) -> Agility {
    let own = agility_from_project(repo);
    if own.iter().any(|(name, _)| name == "D3D12Core.dll") {
        return own;
    }
    exe_agility_sdk(exe)
        .and_then(|sdk| AGILITY_BY_SDK.iter().find(|(v, ..)| *v == sdk))
        .map(|(_, _, core, layers)| known_set(core, layers))
        .unwrap_or_else(|| known_set(AGILITY_PINNED[0].1, AGILITY_PINNED[1].1))
}

/// The Agility SDK package version beside `exe` now (`1.620.2`), when its files are the ones
/// [`agility_for`] accepts and the version is known: the project's pinned one for its own
/// files, else the launcher's. `None` off Windows, or when the files are missing or other.
pub(crate) fn agility_in_use(exe: &Path, repo: &Path) -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let agility = agility_for_exe(exe, repo);
    if !agility_ok(exe.parent()?, &agility) {
        return None;
    }
    let own = agility_from_project(repo)
        .iter()
        .any(|(name, _)| name == "D3D12Core.dll");
    if own {
        pinned_versions(repo).into_iter().next()
    } else {
        known_package(&agility).map(str::to_owned)
    }
}

pub(crate) fn package_url(version: &str) -> String {
    format!("https://api.nuget.org/v3-flatcontainer/{PACKAGE_ID}/{version}/{PACKAGE_ID}.{version}.nupkg")
}

pub(crate) fn download(url: &str) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(180))
        .user_agent(crate::core::brand::USER_AGENT)
        .build();
    let response = agent
        .get(url)
        .call()
        .map_err(|error| format!("Could not download {url}: {error}"))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Could not read {url}: {error}"))?;
    Ok(bytes)
}

/// Reads one entry from a package, or `None` when it has no such entry.
pub(crate) fn package_entry(package: &[u8], name: &str) -> Option<Vec<u8>> {
    let entry = format!("build/native/bin/x64/{name}");
    let mut archive = zip::ZipArchive::new(Cursor::new(package)).ok()?;
    let mut bytes = Vec::new();
    archive.by_name(&entry).ok()?.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The cached package marker: the core hash it belongs to.
pub(crate) fn cached_core(cache: &Path) -> Option<String> {
    std::fs::read_to_string(cache.join("package.txt"))
        .ok()?
        .lines()
        .next()
        .map(str::to_owned)
}

/// Every package version Microsoft lists, newest first.
pub(crate) fn package_versions() -> Result<Vec<String>, String> {
    let body = download(&format!(
        "https://api.nuget.org/v3-flatcontainer/{PACKAGE_ID}/index.json"
    ))?;
    let list: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|error| format!("NuGet's version list is not JSON: {error}"))?;
    let mut versions: Vec<String> = list["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    versions.reverse();
    Ok(versions)
}

/// A sentence for the fix's result when the program will not use the copied files.
pub(crate) fn agility_unused_note(exe: &Path) -> &'static str {
    if exe_names_agility(exe) {
        ""
    } else {
        " The program does not export D3D12SDKVersion and D3D12SDKPath, so it will not use these files; its build must add them."
    }
}
