// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Microsoft's Agility SDK package: its versions, its download from NuGet, checked, and the copy
//! the fix uses.

use crate::fix::diagnose::agility_folder_ok;
use crate::fix::diagnose::agility_for_exe;
use crate::fix::diagnose::agility_ok;
use crate::fix::diagnose::agility_unused_note;
use crate::fix::diagnose::cached_core;
use crate::fix::diagnose::download;
use crate::fix::diagnose::find_agility_build;
use crate::fix::diagnose::known_package;
use crate::fix::diagnose::package_entry;
use crate::fix::diagnose::package_url;
use crate::fix::diagnose::package_versions;
use crate::fix::diagnose::pinned_versions;
use crate::fix::diagnose::sha256;
use crate::fix::diagnose::sha256_hex;
use crate::fix::diagnose::write_verified;
use crate::fix::diagnose::Agility;
use std::path::Path;
use std::path::PathBuf;

/// Characters of a SHA-256 shown when no package matches it.
const SHORT_SHA_CHARS: usize = 12;
/// How many folders deep the build's own `D3D12` folder is looked for.
const BUILD_SEARCH_DEPTH: u32 = 6;

/// The version whose files match `agility`, from the cache, a version the project pins,
/// else Microsoft's list. Returns the folder and the files' actual hashes.
pub(crate) fn resolve_package(
    agility: &Agility,
    versions_hint: &[String],
    cache: &Path,
    log: &dyn Fn(String),
) -> Result<(PathBuf, Agility), String> {
    let core_shas = &agility
        .iter()
        .find(|(name, _)| name == "D3D12Core.dll")
        .ok_or("The expected Agility files name no D3D12Core.dll.")?
        .1;
    let dir = cache.join("D3D12");
    if cached_core(cache).is_some_and(|cached| core_shas.contains(&cached))
        && agility_folder_ok(&dir, agility)
    {
        log(format!("Using the checked copy in {}.", dir.display()));
        let actual = agility
            .iter()
            .map(|(name, _)| {
                (
                    name.clone(),
                    vec![sha256_hex(&dir.join(name)).unwrap_or_default()],
                )
            })
            .collect();
        return Ok((dir, actual));
    }
    let known = known_package(agility);
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;

    // Download one version, keep it only when its D3D12Core.dll is a hash the project
    // named. `Ok(None)` means "not this one, try the next"; an `Err` is a hard failure.
    let attempt = |version: &str| -> Result<Option<(PathBuf, Agility)>, String> {
        log(format!("Trying Microsoft's {version} package."));
        let package = match download(&package_url(version)) {
            Ok(package) => package,
            Err(error) => {
                log(error);
                return Ok(None);
            }
        };
        let Some(core) = package_entry(&package, "D3D12Core.dll") else {
            return Ok(None);
        };
        let core_hash = sha256(&core);
        if !core_shas.contains(&core_hash) {
            return Ok(None);
        }
        log(format!(
            "Microsoft's {version} holds the project's D3D12Core.dll."
        ));
        let mut actual = Agility::new();
        for (name, expected) in agility {
            let Some(bytes) = package_entry(&package, name) else {
                return Err(format!("Microsoft's {version} has no {name}."));
            };
            let got = sha256(&bytes);
            if !expected.is_empty() && !expected.contains(&got) {
                log(format!(
                    "Microsoft's {version} {name} is {got}, not {}.",
                    expected.join(" or ")
                ));
            }
            actual.push((name.clone(), vec![got]));
            write_verified(&dir.join(name), &bytes, &sha256(&bytes), log)?;
        }
        std::fs::write(
            cache.join("package.txt"),
            format!("{core_hash}\n{version}\n"),
        )
        .map_err(|error| format!("Could not record the package: {error}"))?;
        if !agility_folder_ok(&dir, &actual) {
            return Err("The downloaded D3D12 Agility SDK files did not pass the check.".into());
        }
        Ok(Some((dir.clone(), actual)))
    };

    if let Some(package) = known {
        return match attempt(package)? {
            Some(result) => Ok(result),
            None => Err(format!(
                "Microsoft's {package} package did not hold the expected files."
            )),
        };
    }

    // The version the project pins is tried first, so the right package is fetched
    // directly instead of hunting Microsoft's list and depending on the target being
    // among the newest few.
    let mut tried: Vec<String> = Vec::new();
    for version in versions_hint {
        if version.is_empty() || tried.contains(version) {
            continue;
        }
        tried.push(version.clone());
        if let Some(result) = attempt(version)? {
            return Ok(result);
        }
    }

    // Fall back to Microsoft's list, newest first, when the project named no version
    // or the one it named is gone. Every version is tried: the project's hash may belong
    // to an older package than the newest few.
    log("Reading Microsoft's package versions for the project's files.".to_string());
    for version in package_versions()? {
        if version.is_empty() || tried.contains(&version) {
            continue;
        }
        tried.push(version.clone());
        if let Some(result) = attempt(&version)? {
            return Ok(result);
        }
    }
    let wanted: Vec<String> = core_shas
        .iter()
        .map(|sha| sha.chars().take(SHORT_SHA_CHARS).collect())
        .collect();
    Err(format!(
        "No Microsoft D3D12 Agility SDK package among the {} tried has a D3D12Core.dll \
         matching the project's hash ({}). The project's build may name a version the \
         launcher cannot read; ask its maker for the Microsoft.Direct3D.D3D12 version.",
        tried.len(),
        wanted.join(" or ")
    ))
}

/// Finds a checked copy of the Agility files: in the build, in the cache, else from Microsoft.
pub(crate) fn agility_source(
    exe: &Path,
    repo: &Path,
    cache: &Path,
    log: &dyn Fn(String),
) -> Result<(PathBuf, Agility), String> {
    let agility = agility_for_exe(exe, repo);
    if let Some(dir) = exe.parent() {
        log(format!(
            "Looking for the build's D3D12 files under {}.",
            dir.join("build").display()
        ));
        if let Some(found) = find_agility_build(&dir.join("build"), BUILD_SEARCH_DEPTH) {
            if agility_folder_ok(&found, &agility) {
                log(format!(
                    "The build left checked files in {}.",
                    found.display()
                ));
                return Ok((found, agility));
            }
            log(format!(
                "The build's {} are the wrong version; Microsoft's are used instead.",
                found.display()
            ));
        } else {
            log("The build did not leave any D3D12 files.".to_string());
        }
    }
    let source = resolve_package(&agility, &pinned_versions(repo), cache, log)?;
    Ok((source.0, source.1))
}

/// Copies the Agility files next to the exe, where they are missing or wrong, and checks them.
pub(crate) fn fix_agility(
    exe: &Path,
    repo: &Path,
    cache: &Path,
    log: &dyn Fn(String),
) -> Result<String, String> {
    let dir = exe.parent().ok_or("The game has no folder.")?;
    let agility = agility_for_exe(exe, repo);
    let dest = dir.join("D3D12");
    if agility_ok(dir, &agility) {
        log(format!(
            "{} already holds both files at the expected version.",
            dest.display()
        ));
        return Ok(format!(
            "The D3D12 Agility SDK files were already in place.{}",
            agility_unused_note(exe)
        ));
    }
    let (source, agility) = agility_source(exe, repo, cache, log)?;
    std::fs::create_dir_all(&dest)
        .map_err(|error| format!("Could not create {}: {error}", dest.display()))?;
    let mut copied = Vec::new();
    for (name, shas) in &agility {
        let to = dest.join(name);
        if sha256_hex(&to).is_some_and(|got| shas.contains(&got)) {
            log(format!("{} is already correct.", to.display()));
            continue;
        }
        let from = source.join(name);
        if !sha256_hex(&from).is_some_and(|got| shas.contains(&got)) {
            return Err(format!(
                "{name} from {} is not the expected Microsoft file, so it was not used.",
                source.display()
            ));
        }
        let bytes =
            std::fs::read(&from).map_err(|error| format!("Could not read {name}: {error}"))?;
        write_verified(&to, &bytes, &sha256(&bytes), log)?;
        copied.push(name.clone());
    }
    if !agility_ok(dir, &agility) {
        return Err("The copied D3D12 Agility SDK files did not pass the check.".into());
    }
    log(format!(
        "{} holds both files and both hashes match.",
        dest.display()
    ));
    Ok(format!(
        "Copied {} and checked them.{}",
        copied.join(", "),
        agility_unused_note(exe)
    ))
}
