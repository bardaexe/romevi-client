// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::platform::hide_window;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub fn metadata(workspace: &Path) -> Result<Value, String> {
    let mut command = crate::build::tools::cargo_for(workspace);
    command
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .current_dir(workspace);
    hide_window(&mut command);
    let output = command
        .output()
        .map_err(|error| format!("Could not run Cargo metadata: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Could not read Cargo metadata: {error}"))
}

fn binaries(package: &Value) -> impl Iterator<Item = &str> {
    package["targets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|target| {
            target["kind"]
                .as_array()?
                .iter()
                .any(|kind| kind == "bin")
                .then(|| target["name"].as_str())
                .flatten()
        })
}

/// The program of the workspace's `victory` package: the one the launcher builds by name
/// (`cargo build -p victory`). It is `victory`, or the package's only program when a fork
/// renamed it (Valhalla's `valhalla`) and kept the layer's own crates.
pub fn victory_program(metadata: &Value) -> Option<&str> {
    let packages = metadata["packages"].as_array()?;
    let package = packages
        .iter()
        .find(|package| package["name"] == "victory")?;
    if binaries(package).any(|name| name == "victory") {
        return Some("victory");
    }
    let mut programs = binaries(package);
    let only = programs.next()?;
    (programs.next().is_none() && has_layer_crates(packages)).then_some(only)
}

fn has_layer_crates(packages: &[Value]) -> bool {
    packages
        .iter()
        .any(|package| package["name"] == "victory-hle" || package["name"] == "victory-loader")
}

/// Windows' own libraries, as Cargo packages: a workspace that needs one on every target
/// calls Windows.
const WINDOWS_CRATES: [&str; 4] = ["windows-sys", "windows", "winapi", "windows-core"];

/// The VIctory layer's own crates. A workspace with one is built on the layer, which calls
/// Windows (AnyXboxX, #439: `victory-gpu` and `victory-pe` beside its own `anyxboxx`).
const LAYER_CRATES: [&str; 4] = ["victory-hle", "victory-loader", "victory-pe", "victory-gpu"];

/// Whether the workspace's own packages say its code is Windows-only, whatever its program is
/// called: one of them is a VIctory layer crate, or depends on a Windows library for every
/// target (a plain, non-optional dependency without a `target` such as `cfg(windows)`).
/// Dev and build dependencies do not count. Read from `cargo metadata --no-deps`.
pub fn windows_only(metadata: &Value) -> bool {
    let Some(packages) = metadata["packages"].as_array() else {
        return false;
    };
    packages.iter().any(|package| {
        package["name"]
            .as_str()
            .is_some_and(|name| LAYER_CRATES.contains(&name))
            || package["dependencies"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|dependency| {
                    dependency["name"]
                        .as_str()
                        .is_some_and(|name| WINDOWS_CRATES.contains(&name))
                        && dependency["kind"].is_null()
                        && dependency["target"].is_null()
                        && dependency["optional"] != true
                })
    })
}

/// Whether a custom project is a VIctory build: the program, plus the layer's own folders
/// or crates.
pub fn is_victory(workspace: &Path, metadata: &Value) -> bool {
    let Some(packages) = metadata["packages"].as_array() else {
        return false;
    };
    victory_program(metadata).is_some()
        && (["apps/victory", "crates/victory", "victory"]
            .iter()
            .any(|path| workspace.join(path).join("Cargo.toml").is_file())
            || has_layer_crates(packages))
}

pub fn select_executable<'a>(metadata: &Value, artifacts: &'a [Value]) -> Option<&'a str> {
    let packages = metadata["packages"].as_array()?;
    let defaults = metadata["workspace_default_members"].as_array()?;
    artifacts
        .iter()
        .filter_map(|artifact| {
            let id = &artifact["package_id"];
            let package = packages.iter().find(|package| package["id"] == *id)?;
            let name = artifact["target"]["name"].as_str()?;
            if !binaries(package).any(|bin| bin == name) {
                return None;
            }
            let executable = artifact["executable"].as_str()?;
            Some((
                !defaults.contains(id),
                package["default_run"] != name,
                package["name"] != name,
                name,
                executable,
            ))
        })
        .min()
        .map(|(_, _, _, _, executable)| executable)
}

/// The target a Windows-only project is built for on Linux: Windows, linked by MinGW (#401).
pub const WINDOWS_GNU: &str = "x86_64-pc-windows-gnu";

/// MinGW's linker for [`WINDOWS_GNU`], which Rust calls by this name off Windows.
pub const MINGW_LINKER: &str = "x86_64-w64-mingw32-gcc";

/// Why a Windows-only project cannot be built for Windows on Linux yet: MinGW is missing.
pub const MINGW_MISSING: &str = msg_str!("Building this project for Windows needs the MinGW cross linker (x86_64-w64-mingw32-gcc), which is not installed. Install it with your system's packages, then press Install again: gcc-mingw-w64-x86-64 on Debian and Ubuntu, mingw-w64-gcc on Arch, mingw64-gcc on Fedora, mingw64-cross-gcc on openSUSE.");

/// The target a Windows-only project (`windows_only`) is built for on `os` (Rust's
/// `std::env::consts::OS`): Windows with MinGW on Linux, to play through Proton. None
/// elsewhere: Windows builds it as it is, and macOS does not build it.
pub fn cross_target(os: &str, windows_only: bool) -> Option<&'static str> {
    (windows_only && os == "linux").then_some(WINDOWS_GNU)
}

/// Where Cargo leaves `program` built for `triple` with `--target`:
/// `<target>/<triple>/<profile>/<program>.exe`.
pub fn cross_program(target: &Path, triple: &str, profile: &str, program: &str) -> PathBuf {
    target
        .join(triple)
        .join(profile)
        .join(format!("{program}.exe"))
}

/// Why the build for Windows cannot start: MinGW's linker is not on `path`. None when it is.
pub fn cross_linker_problem(path: Option<&std::ffi::OsStr>) -> Option<&'static str> {
    crate::play::proton::on_path(MINGW_LINKER, path)
        .is_none()
        .then_some(MINGW_MISSING)
}

/// Folders Cargo itself keeps in a target folder, beside one per build profile and per target.
const CARGO_FOLDERS: &[&str] = &["doc", "package", "tmp", "debug", "release"];

/// Whether `dir`, a folder in a target folder, is Cargo's own: a profile's build (its
/// `.fingerprint`, `deps` or `build`), a target triple's (one of those a level down), or one
/// of [`CARGO_FOLDERS`].
fn cargo_folder(dir: &Path) -> bool {
    let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let profile = |dir: &Path| {
        [".fingerprint", "deps", "build"]
            .iter()
            .any(|folder| dir.join(folder).is_dir())
    };
    name.starts_with('.')
        || CARGO_FOLDERS.contains(&name)
        || profile(dir)
        || std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.path().is_dir() && profile(&e.path()))
}

/// Copies what a project's build scripts wrote into the workspace's own `target` folder
/// (`own_target`) to the target folder the launcher builds into (`target`), and returns the
/// names of the folders it changed.
///
/// The launcher builds with `--target-dir` outside the source, but a build script that
/// writes beside Cargo's output (`CARGO_MANIFEST_DIR/../../target/<folder>`) still writes
/// into the source's own `target`, and its program looks for that folder from its own place
/// (`<target>\release\program.exe`, two folders up): CNF's compiled replacement shaders,
/// `target\shader-replace` (#375). Every folder that is not Cargo's own is copied to
/// `<target>\<folder>`; a file is copied when it is missing there or differs in size or
/// time, and one that is gone from the source is removed.
pub fn place_build_outputs(own_target: &Path, target: &Path) -> std::io::Result<Vec<String>> {
    let Ok(entries) = std::fs::read_dir(own_target) else {
        return Ok(Vec::new());
    };
    let mut changed = Vec::new();
    let mut dirs: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|d| d.is_dir() && !cargo_folder(d))
        .collect();
    dirs.sort();
    for dir in dirs {
        let name = dir.file_name().unwrap_or_default().to_os_string();
        if sync_folder(&dir, &target.join(&name))? {
            changed.push(name.to_string_lossy().into_owned());
        }
    }
    Ok(changed)
}

/// Makes `to` a copy of `from`; whether anything changed.
fn sync_folder(from: &Path, to: &Path) -> std::io::Result<bool> {
    let stamp = |m: &std::fs::Metadata| (m.len(), m.modified().ok());
    std::fs::create_dir_all(to)?;
    let mut changed = false;
    let mut kept = std::collections::HashSet::new();
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let source = entry.path();
        let dest = to.join(entry.file_name());
        kept.insert(entry.file_name());
        if entry.file_type()?.is_dir() {
            changed |= sync_folder(&source, &dest)?;
            continue;
        }
        let meta = entry.metadata()?;
        let current = std::fs::metadata(&dest).ok();
        if current.as_ref().map(stamp) == Some(stamp(&meta)) {
            continue;
        }
        std::fs::copy(&source, &dest)?;
        // The copy keeps the source's time, so the next look finds it the same.
        if let Ok(time) = meta.modified() {
            let _ = std::fs::File::options()
                .write(true)
                .open(&dest)
                .and_then(|f| f.set_modified(time));
        }
        changed = true;
    }
    for entry in std::fs::read_dir(to)?.flatten() {
        if !kept.contains(&entry.file_name()) {
            let path = entry.path();
            if path.is_dir() {
                std::fs::remove_dir_all(&path)?;
            } else {
                std::fs::remove_file(&path)?;
            }
            changed = true;
        }
    }
    Ok(changed)
}

#[cfg(test)]
#[test]
fn a_build_scripts_folder_in_the_sources_target_goes_beside_the_program() {
    let root = std::env::temp_dir().join(format!("vil-build-outputs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let own = root.join("repo").join("target");
    let target = root.join("target");
    // CNF's build script output, and Cargo's own folders that must stay where they are.
    std::fs::create_dir_all(own.join("shader-replace")).unwrap();
    std::fs::write(own.join("shader-replace").join("a.compute.dxil"), b"one").unwrap();
    std::fs::create_dir_all(own.join("release").join("deps")).unwrap();
    std::fs::create_dir_all(own.join("diag").join(".fingerprint")).unwrap();
    std::fs::create_dir_all(
        own.join("x86_64-pc-windows-msvc")
            .join("release")
            .join("build"),
    )
    .unwrap();
    std::fs::create_dir_all(own.join("doc")).unwrap();
    assert_eq!(
        place_build_outputs(&own, &target).unwrap(),
        vec!["shader-replace".to_owned()]
    );
    assert_eq!(
        std::fs::read(target.join("shader-replace").join("a.compute.dxil")).unwrap(),
        b"one"
    );
    for cargo in ["release", "diag", "x86_64-pc-windows-msvc", "doc"] {
        assert!(!target.join(cargo).exists(), "{cargo} was copied");
    }
    // Nothing new: nothing copied.
    assert!(place_build_outputs(&own, &target).unwrap().is_empty());
    // A rebuild that changed a file and dropped another.
    std::fs::write(own.join("shader-replace").join("a.compute.dxil"), b"two!").unwrap();
    std::fs::write(target.join("shader-replace").join("old.dxil"), b"old").unwrap();
    assert_eq!(
        place_build_outputs(&own, &target).unwrap(),
        vec!["shader-replace".to_owned()]
    );
    assert_eq!(
        std::fs::read(target.join("shader-replace").join("a.compute.dxil")).unwrap(),
        b"two!"
    );
    assert!(!target.join("shader-replace").join("old.dxil").exists());
    // No target folder in the source: nothing to do.
    assert!(place_build_outputs(&root.join("none"), &target)
        .unwrap()
        .is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(test)]
#[test]
fn a_listed_project_without_the_victory_package_is_not_built_by_name() {
    // AnyXboxX: a VIctory-based workspace whose programs are not called `victory`.
    let without = serde_json::json!({
        "packages": [{
            "name": "victory-pe",
            "targets": [{ "kind": ["lib"], "name": "victory_pe" }]
        }, {
            "name": "anyxboxx",
            "targets": [{ "kind": ["bin"], "name": "anyxboxx" }]
        }]
    });
    assert_eq!(victory_program(&without), None);
    let with = serde_json::json!({
        "packages": [{
            "name": "victory",
            "targets": [{ "kind": ["bin"], "name": "victory" }]
        }]
    });
    assert_eq!(victory_program(&with), Some("victory"));
}

/// AnyXboxX's shape (#439): no `victory` package, a `victory-gpu` library, and its own
/// program `anyxboxx`. `gpu_windows` is the `victory-gpu` library's `windows-sys` dependency.
#[cfg(test)]
fn anyxboxx(gpu_windows: Value) -> Value {
    serde_json::json!({
        "workspace_default_members": ["anyxboxx 0.1.0", "gpu 0.1.0"],
        "packages": [{
            "id": "gpu 0.1.0",
            "name": "victory-gpu",
            "targets": [{ "kind": ["lib"], "name": "victory_gpu" }],
            "dependencies": [gpu_windows, {
                "name": "bytemuck", "kind": null, "target": null, "optional": false
            }]
        }, {
            "id": "anyxboxx 0.1.0",
            "name": "anyxboxx",
            "targets": [{ "kind": ["bin"], "name": "anyxboxx" }],
            "dependencies": [{
                "name": "victory-gpu", "kind": null, "target": null, "optional": false
            }]
        }]
    })
}

#[cfg(test)]
#[test]
fn a_workspace_that_needs_windows_on_every_target_is_windows_only() {
    let plain = serde_json::json!({
        "name": "windows-sys", "kind": null, "target": null, "optional": false
    });
    let unconditional = anyxboxx(plain.clone());
    assert_eq!(victory_program(&unconditional), None);
    assert!(windows_only(&unconditional));
    // On Linux it is built for Windows, whole: its program is the `.exe` under the triple.
    assert_eq!(
        cross_target("linux", windows_only(&unconditional)),
        Some(WINDOWS_GNU)
    );
    let exe = "/w/target/a/x86_64-pc-windows-gnu/release/anyxboxx.exe";
    let artifacts = [serde_json::json!({
        "package_id": "anyxboxx 0.1.0",
        "target": { "name": "anyxboxx" },
        "executable": exe
    })];
    assert_eq!(select_executable(&unconditional, &artifacts), Some(exe));
    // Each of Windows' libraries counts, under its Cargo name.
    for name in ["windows-sys", "windows", "winapi", "windows-core"] {
        let mut dependency = plain.clone();
        dependency["name"] = name.into();
        let mut renamed = anyxboxx(dependency);
        renamed["packages"][0]["name"] = "gpu".into();
        assert!(windows_only(&renamed), "{name}");
    }
}

#[cfg(test)]
#[test]
fn a_windows_library_for_windows_only_or_for_tests_does_not_make_it_windows_only() {
    let with = |dependency: Value| {
        let mut metadata = anyxboxx(dependency);
        // Without the layer's name, only the dependency decides.
        metadata["packages"][0]["name"] = "gpu".into();
        windows_only(&metadata)
    };
    for (kind, target, optional) in [
        (Value::Null, "cfg(windows)".into(), false),
        (Value::Null, "cfg(target_os = \"windows\")".into(), false),
        ("dev".into(), Value::Null, false),
        ("build".into(), Value::Null, false),
        (Value::Null, Value::Null, true),
    ] {
        let dependency = serde_json::json!({
            "name": "windows-sys", "kind": kind, "target": target, "optional": optional
        });
        assert!(!with(dependency.clone()), "{dependency}");
    }
    let similar = serde_json::json!({
        "name": "windows-shim", "kind": null, "target": null, "optional": false
    });
    assert!(!with(similar));
    assert!(!windows_only(&serde_json::json!({ "packages": [] })));
    assert!(!windows_only(&serde_json::json!({})));
    // A VIctory layer crate is Windows-only by itself, whatever its dependencies say.
    let gated = serde_json::json!({
        "name": "windows-sys", "kind": null, "target": "cfg(windows)", "optional": false
    });
    assert!(windows_only(&anyxboxx(gated)));
}

#[cfg(test)]
#[test]
fn a_renamed_victory_program_is_still_the_victory_package() {
    // SlaktarnVI (#69, #88): the `victory` package's only program is `valhalla`.
    let hle = serde_json::json!({
        "name": "victory-hle", "targets": [{ "kind": ["lib"], "name": "victory_hle" }]
    });
    let app = |bins: &[&str]| {
        let targets: Vec<_> = bins
            .iter()
            .map(|name| serde_json::json!({ "kind": ["bin"], "name": name }))
            .collect();
        serde_json::json!({ "name": "victory", "targets": targets })
    };
    let workspace = |packages: &[&Value]| serde_json::json!({ "packages": packages });
    let renamed = workspace(&[&app(&["valhalla"]), &hle]);
    assert_eq!(victory_program(&renamed), Some("valhalla"));
    // Its own name wins; another package called victory, or one of several programs, is no guess.
    let both = workspace(&[&app(&["other", "victory"]), &hle]);
    assert_eq!(victory_program(&both), Some("victory"));
    assert_eq!(victory_program(&workspace(&[&app(&["valhalla"])])), None);
    assert_eq!(
        victory_program(&workspace(&[&app(&["a", "b"]), &hle])),
        None
    );
    assert_eq!(victory_program(&workspace(&[&app(&[]), &hle])), None);
}

#[test]
fn chooses_default_run_from_workspace_artifacts() {
    let metadata = serde_json::json!({
        "workspace_default_members": ["app"],
        "packages": [
            {"id": "app", "name": "app", "default_run": "runner", "targets": [
                {"name": "app", "kind": ["bin"]}, {"name": "runner", "kind": ["bin"]}
            ]},
            {"id": "helper", "name": "helper", "targets": [{"name": "helper", "kind": ["bin"]}]}
        ]
    });
    let artifacts = [
        serde_json::json!({"package_id": "helper", "target": {"name": "helper"}, "executable": "helper.exe"}),
        serde_json::json!({"package_id": "app", "target": {"name": "app"}, "executable": "app.exe"}),
        serde_json::json!({"package_id": "app", "target": {"name": "runner"}, "executable": "runner.exe"}),
    ];
    assert_eq!(select_executable(&metadata, &artifacts), Some("runner.exe"));
    assert_eq!(select_executable(&metadata, &[]), None);
}

#[cfg(test)]
#[test]
fn a_windows_only_project_is_built_for_windows_on_linux_only() {
    assert_eq!(cross_target("linux", true), Some("x86_64-pc-windows-gnu"));
    assert_eq!(cross_target("linux", false), None);
    assert_eq!(cross_target("windows", true), None);
    assert_eq!(cross_target("macos", true), None);
    assert_eq!(
        cross_program(
            Path::new("/w/target/a_b"),
            WINDOWS_GNU,
            "release",
            "victory"
        ),
        Path::new("/w/target/a_b/x86_64-pc-windows-gnu/release/victory.exe")
    );
    assert_eq!(
        cross_program(Path::new("/w/target/a_b"), WINDOWS_GNU, "diag", "valhalla"),
        Path::new("/w/target/a_b/x86_64-pc-windows-gnu/diag/valhalla.exe")
    );
}

#[cfg(test)]
#[test]
fn without_mingw_the_message_names_each_systems_package() {
    let dir = std::env::temp_dir().join(format!("vil-mingw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.clone().into_os_string();
    let problem = cross_linker_problem(Some(&path)).unwrap();
    assert_eq!(problem, MINGW_MISSING);
    for package in [
        "x86_64-w64-mingw32-gcc",
        "gcc-mingw-w64-x86-64",
        "mingw-w64-gcc",
        "mingw64-gcc",
        "mingw64-cross-gcc",
    ] {
        assert!(problem.contains(package), "{package}");
    }
    assert_eq!(cross_linker_problem(None), Some(MINGW_MISSING));
    std::fs::write(dir.join(MINGW_LINKER), b"").unwrap();
    assert_eq!(cross_linker_problem(Some(&path)), None);
    std::fs::remove_dir_all(&dir).unwrap();
}
