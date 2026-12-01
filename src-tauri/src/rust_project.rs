use crate::{hide_window, tools};
use serde_json::Value;
use std::path::Path;

pub fn metadata(workspace: &Path) -> Result<Value, String> {
    let mut command = tools::cargo_for(workspace);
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
