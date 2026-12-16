// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::process::Command;

// Shared with the launcher: the scan for its English messages.
#[allow(dead_code)]
#[path = "src/core/i18n/scan.rs"]
mod i18n_scan;

fn main() {
    pad_bridge();
    english_messages();
    // The exe's icon (icons/icon.ico) is embedded by tauri_build: a new icon needs a new build.
    println!(
        "cargo:rerun-if-changed={}",
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("icons")
            .display()
    );
    tauri_build::build()
}

/// Writes the launcher's English messages (core/i18n/scan.rs) to `OUT_DIR/english-messages.json`,
/// for a language pack's template (core/i18n/pack.rs). A message the scan can't read stops the
/// build: the tests would refuse it anyway.
fn english_messages() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    for path in ["src", "known-problems/known-problems.json", "addons"] {
        println!("cargo:rerun-if-changed={}", dir.join(path).display());
    }
    let messages = i18n_scan::marked_messages(dir).unwrap_or_else(|error| panic!("{error}"));
    let list: Vec<&String> = messages.keys().filter(|m| !m.is_empty()).collect();
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(
        out.join("english-messages.json"),
        serde_json::to_vec(&list).expect("a list of strings serializes"),
    )
    .expect("write english-messages.json");
}

/// Builds `pad-bridge` (the xinput1_4.dll for PS4 and PS5 pads, play/pad_bridge.rs) for a Windows
/// launcher and hands its path to `include_bytes!` as `PAD_BRIDGE_DLL`: it ships inside
/// the launcher's exe, so the in-app update, which replaces only the exe, brings it too. Other
/// systems get an empty file and no bridge.
fn pad_bridge() {
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pad-bridge");
    for path in ["src", "Cargo.toml", "Cargo.lock", "build.rs"] {
        println!("cargo:rerun-if-changed={}", source.join(path).display());
    }
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let dll = if windows {
        build_pad_bridge(&source, &out)
    } else {
        let empty = out.join("pad_bridge.dll");
        std::fs::write(&empty, []).expect("write the empty pad bridge");
        empty
    };
    println!("cargo:rustc-env=PAD_BRIDGE_DLL={}", dll.display());
}

/// How many folders up from OUT_DIR the build's profile folder (`<target>/<profile>`) is.
const OUT_DIR_TO_PROFILE: usize = 4;

fn build_pad_bridge(source: &Path, out: &Path) -> PathBuf {
    let target = std::env::var("TARGET").expect("TARGET");
    let host = std::env::var("HOST").expect("HOST");
    // Its own target folder near the top of the launcher's (OUT_DIR is `<target>/<profile>/build/
    // <crate>-<hash>/out`, or `.../<crate>/<hash>/out` on newer Cargo): the linker fails on paths
    // over 260 characters, and the folders a build inside OUT_DIR makes are long.
    let target_dir = out
        .ancestors()
        .nth(OUT_DIR_TO_PROFILE)
        .unwrap_or(out)
        .join("pad-bridge");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut command = Command::new(cargo);
    command
        .args(["build", "--release", "--locked", "--target-dir"])
        .arg(&target_dir)
        .arg("--manifest-path")
        .arg(source.join("Cargo.toml"));
    if target != host {
        command.args(["--target", &target]);
    }
    // The launcher's own build settings are not the DLL's; the C runtime goes inside it so
    // it loads in any game's folder.
    for var in [
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTFLAGS",
        "CARGO_MAKEFLAGS",
        "CARGO_PRIMARY_PACKAGE",
    ] {
        command.env_remove(var);
    }
    command.env("CARGO_ENCODED_RUSTFLAGS", "-Ctarget-feature=+crt-static");
    let status = command.status().expect("run cargo for pad-bridge");
    assert!(status.success(), "building pad-bridge failed");
    let release = if target != host {
        target_dir.join(&target).join("release")
    } else {
        target_dir.join("release")
    };
    release.join("pad_bridge.dll")
}
