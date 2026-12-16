// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A project's own launcher: the app some projects ship beside their game program (Vesper's
//! `VesperLauncher.exe`, XSEmu's `XSEmuLauncher`) for what ROME VI does not offer, such as
//! the project's performance overlay, a cutscene skip or more graphics settings. It is found
//! in the installed files, or else in the project's latest GitHub release, and is fetched only
//! when the player asks to open it.

use crate::build::release::Asset;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The record of a launcher fetched from a release, in the project's target folder.
const RECORD: &str = "own-launcher.json";
/// The folder a launcher that comes as a ZIP is unpacked into, in the project's target folder.
const FOLDER: &str = "own-launcher";

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Record {
    /// The release it came from.
    tag: String,
    asset: String,
    /// The program, relative to the project's target folder.
    program: PathBuf,
}

/// Whether a file name is a launcher's: it says "launcher" and is not a setup, an uninstaller,
/// an updater or a crash reporter that only travels with one.
pub(crate) fn is_launcher_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains("launcher")
        && !["setup", "install", "update", "crash", "helper"]
            .iter()
            .any(|word| name.contains(word))
}

fn is_program(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
}

/// The launcher among the files the project installed under `target`, at most four folders
/// down: not `play`, the program Play starts (OpenScarlett's Play already is its launcher).
pub(crate) fn installed(target: &Path, play: Option<&Path>) -> Option<PathBuf> {
    if let Some(record) = read(target) {
        let program = target.join(&record.program);
        if program.is_file() {
            return Some(program);
        }
    }
    let same = |path: &Path| {
        play.is_some_and(|play| {
            let canon =
                |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            canon(play) == canon(path)
        })
    };
    let mut found: Vec<(usize, PathBuf)> = Vec::new();
    walk(target, 0, &mut |depth, path| {
        let named = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(is_launcher_name);
        if named && is_program(path) && !same(path) {
            found.push((depth, path.to_path_buf()));
        }
    });
    found.sort();
    found.into_iter().next().map(|(_, path)| path)
}

fn walk(dir: &Path, depth: usize, on_file: &mut dyn FnMut(usize, &Path)) {
    /// The deepest folder level looked in, below the build's folder.
    const DEEPEST: usize = 4;
    if depth > DEEPEST {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        match entry.file_type() {
            // Cargo's own folders hold build scripts and dependencies, never the project's app.
            Ok(kind) if kind.is_dir() => {
                if !matches!(
                    name.as_str(),
                    "build" | "deps" | "incremental" | ".fingerprint"
                ) {
                    walk(&path, depth + 1, on_file);
                }
            }
            Ok(_) => on_file(depth, &path),
            Err(_) => {}
        }
    }
}

/// The launcher in a project's release: a Windows program or ZIP named like a launcher, not
/// `installed_asset` (the file the project itself was installed from: AmericasLauncher's).
pub(crate) fn in_release<'a>(
    assets: &'a [Asset],
    installed_asset: Option<&str>,
) -> Option<&'a Asset> {
    assets
        .iter()
        .filter(|asset| Some(asset.name.as_str()) != installed_asset)
        .filter(|asset| is_launcher_name(&asset.name))
        .filter(|asset| {
            let name = asset.name.to_ascii_lowercase();
            let other_system = ["linux", "macos", "darwin", "osx", "arm64", "aarch64"]
                .iter()
                .any(|word| name.contains(word));
            (name.ends_with(".exe") || name.ends_with(".zip")) && !other_system
        })
        // A plain program before a ZIP: it sits beside the game program, as such launchers expect.
        .min_by_key(|asset| !asset.name.to_ascii_lowercase().ends_with(".exe"))
}

fn read(target: &Path) -> Option<Record> {
    serde_json::from_slice(&std::fs::read(target.join(RECORD)).ok()?).ok()
}

/// The release tag of the launcher fetched for the project under `target`, if one was.
pub(crate) fn fetched_tag(target: &Path) -> Option<String> {
    read(target).map(|record| record.tag)
}

/// Downloads `asset` from release `tag` and puts it in place: a program beside `beside` (the
/// folder of the program Play starts, where a launcher such as Vesper's looks for its game
/// program), a ZIP unpacked into its own folder under `target`. Returns the launcher.
pub(crate) fn fetch(
    asset: &Asset,
    tag: &str,
    target: &Path,
    beside: &Path,
    say: &dyn Fn(String),
) -> Result<PathBuf, String> {
    let partial = target.join(format!("{}.part", asset.name));
    std::fs::create_dir_all(target).map_err(|error| error.to_string())?;
    crate::build::release::download(asset, &partial, say)?;
    let result = place(asset, &partial, target, beside);
    let _ = std::fs::remove_file(&partial);
    let program = result?;
    let record = Record {
        tag: tag.to_owned(),
        asset: asset.name.clone(),
        program: program
            .strip_prefix(target)
            .map_err(|_| format!("{} is outside the project's folder.", program.display()))?
            .to_path_buf(),
    };
    let bytes = serde_json::to_vec(&record).map_err(|error| error.to_string())?;
    std::fs::write(target.join(RECORD), bytes)
        .map_err(|error| format!("Could not record the launcher: {error}"))?;
    Ok(program)
}

fn place(asset: &Asset, file: &Path, target: &Path, beside: &Path) -> Result<PathBuf, String> {
    if asset.name.to_ascii_lowercase().ends_with(".exe") {
        if !crate::build::zip::valid_component(&asset.name) {
            return Err(format!("{} is not a safe file name.", asset.name));
        }
        let to = beside.join(&asset.name);
        std::fs::copy(file, &to)
            .map_err(|error| format!("Could not put {} in place: {error}", asset.name))?;
        return Ok(to);
    }
    let folder = target.join(FOLDER);
    if folder.exists() {
        std::fs::remove_dir_all(&folder)
            .map_err(|error| format!("Could not replace the old launcher: {error}"))?;
    }
    let stem = asset.name.trim_end_matches(".zip").trim_end_matches(".ZIP");
    match crate::build::zip::extract(file, &folder, &[stem])? {
        crate::build::zip::Extracted::Program(program) => Ok(program),
        crate::build::zip::Extracted::Source => {
            let _ = std::fs::remove_dir_all(&folder);
            Err(format!("{} holds source code, not a launcher.", asset.name))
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

    #[test]
    fn a_release_offers_its_launcher_but_not_the_project_itself() {
        // Vesper v0.9.1: the game program and its launcher, each also in the ZIP.
        let vesper = [
            asset("SHA256SUMS.txt"),
            asset("Vesper-v0.9.1-win64.zip"),
            asset("vesper.exe"),
            asset("VesperLauncher.exe"),
        ];
        assert_eq!(
            in_release(&vesper, None).unwrap().name,
            "VesperLauncher.exe"
        );
        // XSEmu v0.2.5: the launcher only as a ZIP.
        let xsemu = [
            asset("xsemu-manifest.json"),
            asset("XSEmu.exe"),
            asset("XSEmuCore-windows.zip"),
            asset("XSEmuLauncher-windows.zip"),
        ];
        assert_eq!(
            in_release(&xsemu, None).unwrap().name,
            "XSEmuLauncher-windows.zip"
        );
        // A project that is itself a launcher, installed from that very file.
        let americas = [asset("AmericasLauncher-v2.0.6-win-x64.zip")];
        assert!(in_release(&americas, Some("AmericasLauncher-v2.0.6-win-x64.zip")).is_none());
        // Setups, other systems and other files are not a launcher to open.
        let others = [
            asset("Launcher-Setup.exe"),
            asset("launcher-linux.zip"),
            asset("launcher-macos-arm64.zip"),
            asset("launcher.json"),
            asset("FurrVI_1.0.18_x64-setup.exe"),
        ];
        assert!(in_release(&others, None).is_none());
    }

    #[test]
    fn the_installed_launcher_is_found_but_not_the_program_play_starts() {
        let root = std::env::temp_dir().join(format!("vil-own-launcher-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let release = root.join("release");
        std::fs::create_dir_all(release.join("build").join("x")).unwrap();
        std::fs::write(release.join("vesper.exe"), b"MZ").unwrap();
        // A build script's folder is not the project's app.
        std::fs::write(release.join("build").join("x").join("launcher.exe"), b"MZ").unwrap();
        assert_eq!(installed(&root, Some(&release.join("vesper.exe"))), None);
        std::fs::write(release.join("VesperLauncher.exe"), b"MZ").unwrap();
        assert_eq!(
            installed(&root, Some(&release.join("vesper.exe"))),
            Some(release.join("VesperLauncher.exe"))
        );
        // OpenScarlett: Play already starts its launcher, so there is no other to open.
        let app = root.join("from-release").join("app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::remove_file(release.join("VesperLauncher.exe")).unwrap();
        std::fs::write(app.join("OpenScarlettLauncher.exe"), b"MZ").unwrap();
        assert_eq!(
            installed(&root, Some(&app.join("OpenScarlettLauncher.exe"))),
            None
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_fetched_launcher_is_found_through_its_record() {
        let root = std::env::temp_dir().join(format!("vil-own-record-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join(FOLDER).join("XSEmuLauncher").join("bin");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("XSEmuLauncher.exe"), b"MZ").unwrap();
        let record = Record {
            tag: "v0.2.5".into(),
            asset: "XSEmuLauncher-windows.zip".into(),
            program: PathBuf::from(FOLDER).join("XSEmuLauncher/bin/XSEmuLauncher.exe"),
        };
        std::fs::write(root.join(RECORD), serde_json::to_vec(&record).unwrap()).unwrap();
        assert_eq!(
            installed(&root, None),
            Some(folder.join("XSEmuLauncher.exe"))
        );
        assert_eq!(fetched_tag(&root).as_deref(), Some("v0.2.5"));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Online: fetches Vesper's launcher from its latest release, as Open does.
    #[test]
    #[ignore = "downloads from GitHub"]
    fn vesper_s_launcher_is_fetched_beside_its_program() {
        let latest = crate::build::release::latest("monte-alt/vesper")
            .unwrap()
            .unwrap();
        let asset = in_release(&latest.assets, None).unwrap();
        let root = std::env::temp_dir().join(format!("vil-own-fetch-{}", std::process::id()));
        let beside = root.join("release");
        std::fs::create_dir_all(&beside).unwrap();
        let program = fetch(asset, &latest.tag, &root, &beside, &|_| {}).unwrap();
        assert_eq!(program, beside.join("VesperLauncher.exe"));
        assert_eq!(std::fs::read(&program).unwrap()[..2], *b"MZ");
        assert_eq!(installed(&root, None), Some(program));
        assert_eq!(fetched_tag(&root), Some(latest.tag));
        std::fs::remove_dir_all(root).unwrap();
    }
}
