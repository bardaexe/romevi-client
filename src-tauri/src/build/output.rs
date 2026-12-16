// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a build made: the program, the workspace and flavour it came from, and its profile.

use crate::app::job::Job;
use crate::core::dirs::repo_dir;
use crate::core::dirs::target_dir;
use crate::play::standalone::standalone_program;
use crate::projects::installed::installed_exe;
use crate::projects::Project;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
/// Puts what the build scripts of a build made here left in the source's own `target` folder
/// where its program looks for it, beside the launcher's target folder (rust_project.rs,
/// `place_build_outputs`; CNF's replacement shaders, #375). After every build, and before
/// Play and warm-up, so a build made before this existed plays too. Nothing for a program the
/// player chose or a maker's release.
pub(crate) fn place_build_outputs(job: &Arc<Mutex<Job>>, project: &Project) {
    if !project.is_git()
        || crate::build::release::read(&target_dir(&project.repo))
            .is_some_and(|record| record.kind != crate::build::release::Kind::Repo)
    {
        return;
    }
    let root = repo_dir(&project.repo);
    let Ok(workspace) = cargo_workspace(&root) else {
        return;
    };
    let line = match crate::build::rust_project::place_build_outputs(
        &workspace.join("target"),
        &target_dir(&project.repo),
    ) {
        Ok(names) if names.is_empty() => return,
        Ok(names) => format!(
            "Put the build's {} folder beside its program's target folder.",
            names.join(", ")
        ),
        Err(error) => {
            format!("Could not put the build's own files beside its program: {error}")
        }
    };
    job.lock().unwrap().state.log.push(line);
}

pub(crate) fn built_exe(repo: &str) -> PathBuf {
    let dir = repo_dir(repo);
    let workspace = cargo_workspace(&dir).unwrap_or_else(|_| dir.clone());
    let target = target_dir(repo);
    let executable = victory_program(&target.join(detect_build_profile(&workspace)));
    let previous = victory_program(&target.join("release"));
    if workspace != dir && !executable.is_file() && previous.is_file() {
        return previous;
    }
    executable
}

/// The program a victory build leaves in `dir`: the native name (`victory`),
/// else the `.exe` a Windows build made, else the native name for the error.
pub(crate) fn victory_program(dir: &Path) -> PathBuf {
    let native = dir.join(crate::platform::exe_name("victory"));
    if native.is_file() {
        return native;
    }
    #[cfg(not(windows))]
    {
        let windows = dir.join("victory.exe");
        if windows.is_file() {
            return windows;
        }
    }
    native
}

/// Most projects build at the root. Some wrap a Cargo workspace one level down.
pub(crate) fn cargo_workspace(repo: &Path) -> Result<PathBuf, String> {
    if repo.join("Cargo.toml").is_file() {
        return Ok(repo.to_owned());
    }
    let candidates = nested_workspaces(repo)?;
    match candidates.as_slice() {
        [workspace] => Ok(workspace.clone()),
        [] => Err(format!(
            "No Cargo.toml found at {} or one folder down. The launcher builds Rust source only. This repo has no Rust source, so it cannot be built here: it may ship ready-made programs instead. Ask its maker for the source.",
            repo.display()
        )),
        _ => Err(format!("Multiple nested Cargo projects found in {}. Put a workspace manifest at the repository root.", repo.display())),
    }
}

/// Cargo workspaces one folder down, the ones with a victory app first (only those, if any).
pub(crate) fn nested_workspaces(repo: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = std::fs::read_dir(repo)
        .map_err(|error| format!("Could not inspect {}: {error}", repo.display()))?;
    let mut nested = Vec::new();
    let mut victory = Vec::new();
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("Could not inspect {}: {error}", repo.display()))?;
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) && path.join("Cargo.toml").is_file() {
            if path.join("apps/victory/Cargo.toml").is_file() {
                victory.push(path.clone());
            }
            nested.push(path);
        }
    }
    let mut out = if victory.is_empty() { nested } else { victory };
    out.sort();
    Ok(out)
}

/// For a repo that ships one folder per graphics card maker (`Whiplash-NVIDIA`,
/// `Whiplash-AMD`, ...), the folder for this PC's card. None when the repo builds at its root
/// or has a single workspace. An error names the flavours when none fits the card.
pub(crate) fn pick_flavour(
    repo: &Path,
    gpu_vendor: Option<&str>,
) -> Result<Option<String>, String> {
    if repo.join("Cargo.toml").is_file() {
        return Ok(None);
    }
    let candidates = nested_workspaces(repo)?;
    if candidates.len() < 2 {
        return Ok(None);
    }
    let names: Vec<String> = candidates
        .iter()
        .filter_map(|path| path.file_name()?.to_str().map(str::to_owned))
        .collect();
    let words: &[&str] = match gpu_vendor {
        Some("nvidia") => &["nvidia", "geforce", "rtx"],
        Some("amd") => &["amd", "radeon"],
        Some("intel") => &["intel", "arc"],
        _ => &[],
    };
    let fits = |name: &str| {
        name.to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|part| words.contains(&part))
    };
    let matching: Vec<&String> = names.iter().filter(|name| fits(name)).collect();
    match matching.as_slice() {
        [one] => Ok(Some((*one).clone())),
        _ => Err(format!(
            "This repo has one folder per version ({}), and none is clearly for this PC's graphics card. Add the link to the folder you want instead, for example the repo's link followed by /src/branch/main/{} on Codeberg or /tree/main/{} on GitHub.",
            names.join(", "),
            names[0],
            names[0]
        )),
    }
}

pub(crate) fn documented_scarlet_script(root: &Path) -> Option<&'static str> {
    let readme = std::fs::read_to_string(root.join("README.md"))
        .ok()?
        .to_ascii_lowercase()
        .replace('/', "\\");
    if !readme
        .lines()
        .any(|line| line.trim() == "cargo build --release --bin victory")
    {
        return None;
    }
    ["scarlet-fps", "play-3070"].into_iter().find(|stem| {
        let argument = format!(".\\scripts\\{stem}.ps1");
        root.join("scripts").join(format!("{stem}.ps1")).is_file()
            && readme.lines().any(|line| {
                let mut words = line.split_whitespace();
                matches!(words.next(), Some("powershell" | "powershell.exe" | "pwsh"))
                    && words.any(|word| word.trim_matches(['"', '\'']) == argument)
            })
    })
}

/// Chooses the project's build profile, honoring a documented Scarlet release build.
/// The Cargo profile of a project's diagnostics build (Developer mode).
pub(crate) const DIAGNOSTICS_PROFILE: &str = "diag";

/// The workspace has a diagnostics build: a `[profile.diag]` in its Cargo.toml and a
/// `diagnostics` feature on its `victory` package (VIctory-NVIDIA and forks such as blackbebecomp).
pub(crate) fn has_diagnostics_build(workspace: &Path, metadata: &serde_json::Value) -> bool {
    let profile = std::fs::read_to_string(workspace.join("Cargo.toml"))
        .is_ok_and(|text| text.lines().any(|line| line.trim() == "[profile.diag]"));
    profile && diagnostics_feature(metadata)
}

/// The `victory` package of `cargo metadata` has a `diagnostics` feature.
pub(crate) fn diagnostics_feature(metadata: &serde_json::Value) -> bool {
    metadata["packages"].as_array().is_some_and(|packages| {
        packages.iter().any(|package| {
            package["name"] == "victory" && package["features"].get("diagnostics").is_some()
        })
    })
}

pub(crate) fn detect_build_profile(repo_dir: &Path) -> &'static str {
    // Players get the plain release build. A project's `diag` profile is its development
    // build (slower, with diagnostics) and is not what a player should run by default.
    let _ = repo_dir;
    "release"
}

/// Reads VICTORY_* environment variables from a project's scripts/play.ps1.
pub(crate) fn detect_launch_env(repo_dir: &Path) -> Vec<(String, String)> {
    let script = repo_dir.join("scripts").join("play.ps1");
    let Ok(text) = std::fs::read_to_string(&script) else {
        return Vec::new();
    };
    // Only what the script sets when run with no arguments: not both sides of `if ($Safe)`,
    // and never a value it fills from a variable (`VICTORY_GAME_DIR = $Game`).
    crate::play::script_preset::default_settings(&text)
}

/// The program the installed build runs: a Rust project's recorded exe, else victory.exe.
/// The program a project's build runs, for Developer mode's dependency check: a local or
/// downloaded program, else the installed build's. None when nothing is installed.
pub(crate) fn dev_program(project: &Project) -> Option<PathBuf> {
    standalone_program(project)
        .ok()
        .or_else(|| Some(installed_exe(&project.repo)))
        .filter(|exe| exe.is_file())
        .map(|exe| crate::platform::program_for(&exe).0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::victory::is_victory_fork;

    #[test]
    fn a_repo_with_no_rust_source_says_so() {
        // A repo that ships only ready-made programs has no Cargo.toml to build.
        let root = std::env::temp_dir().join(format!("vl-no-cargo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("program.exe"), b"MZ").unwrap();
        let error = cargo_workspace(&root).unwrap_err();
        assert!(error.contains("no Rust source"), "{error}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_program_without_victory_symbols_is_not_a_victory_fork() {
        // RAZDA4A_XEN.exe exports D3D12SDKVersion and D3D12SDKPath and has a `run` command; a
        // program without them (or one that is not a program at all) is run as it always was.
        let root = std::env::temp_dir().join(format!("vl-fork-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let plain = root.join("game.exe");
        std::fs::write(&plain, b"MZ\x90\x00 no symbols").unwrap();
        assert!(!is_victory_fork(&plain));
        let symbols = root.join("fork.exe");
        std::fs::write(&symbols, b"MZ\x90\x00D3D12SDKVersion\0D3D12SDKPath\0").unwrap();
        assert!(!is_victory_fork(&symbols));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn picks_the_flavour_for_the_graphics_card() {
        let root = std::env::temp_dir().join(format!("romevi-flavours-{}", std::process::id()));
        for folder in ["Whiplash-NVIDIA", "Whiplash-AMD"] {
            std::fs::create_dir_all(root.join(folder).join("apps/victory")).unwrap();
            std::fs::write(root.join(folder).join("Cargo.toml"), "").unwrap();
            std::fs::write(root.join(folder).join("apps/victory/Cargo.toml"), "").unwrap();
        }
        std::fs::create_dir_all(root.join("Whiplash-Launcher")).unwrap();
        assert_eq!(
            pick_flavour(&root, Some("nvidia")).unwrap().as_deref(),
            Some("Whiplash-NVIDIA")
        );
        assert_eq!(
            pick_flavour(&root, Some("amd")).unwrap().as_deref(),
            Some("Whiplash-AMD")
        );
        assert!(pick_flavour(&root, Some("intel")).is_err());
        assert!(pick_flavour(&root, None).is_err());
        std::fs::remove_dir_all(root.join("Whiplash-AMD")).unwrap();
        assert_eq!(pick_flavour(&root, Some("amd")).unwrap(), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn finds_a_unique_nested_victory_workspace_and_prefers_the_root() {
        let root = std::env::temp_dir().join(format!("romevi-workspace-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let nested = root.join("cool_fox");
        std::fs::create_dir_all(nested.join("apps/victory")).unwrap();
        std::fs::write(nested.join("Cargo.toml"), "[profile.diag]").unwrap();
        std::fs::write(nested.join("apps/victory/Cargo.toml"), "").unwrap();
        assert_eq!(cargo_workspace(&root).unwrap(), nested);
        assert_eq!(detect_build_profile(&nested), "release");
        let other = root.join("other");
        std::fs::create_dir_all(other.join("apps/victory")).unwrap();
        std::fs::write(other.join("Cargo.toml"), "").unwrap();
        std::fs::write(other.join("apps/victory/Cargo.toml"), "").unwrap();
        assert!(cargo_workspace(&root).is_err());
        std::fs::write(root.join("Cargo.toml"), "").unwrap();
        assert_eq!(cargo_workspace(&root).unwrap(), root);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_diagnostics_build_needs_the_victory_feature() {
        let with =
            serde_json::json!({"packages": [{"name": "victory", "features": {"diagnostics": []}}]});
        let other =
            serde_json::json!({"packages": [{"name": "tool", "features": {"diagnostics": []}}]});
        assert!(diagnostics_feature(&with));
        assert!(!diagnostics_feature(&other));
        assert!(!diagnostics_feature(&serde_json::json!({})));
    }
}
