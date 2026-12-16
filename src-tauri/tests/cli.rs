// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `romevi cli`, run as the agent tool and the MCP server run it: each command's exit code and
//! the keys of the JSON it prints (stdout when it answers, stderr when it refuses). Each run has
//! a settings and install folder of its own, empty, so the player's own are never read.
//!
//! The commands that wait for the project list (`status`, `projects`, `project`, `snapshot`,
//! `deps <repo>`) ask the network for it and are not run here.

use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

/// The CLI's exit code when the command did what it was asked.
const EXIT_OK: i32 = 0;
/// The CLI's exit code when it refused the command.
const EXIT_REFUSED: i32 = 1;
/// The CLI's exit code for a command line it did not understand.
const EXIT_USAGE: i32 = 2;

/// A folder of its own for one run, emptied first.
fn home(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("romevi-cli-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs `romevi <args>` with empty folders; answers the exit code and the JSON it printed.
fn run(name: &str, args: &[&str]) -> (i32, Value) {
    let dir = home(name);
    let output = Command::new(env!("CARGO_BIN_EXE_romevi"))
        .args(args)
        .env("APPDATA", dir.join("roaming"))
        .env("LOCALAPPDATA", dir.join("local"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("HOME", &dir)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let code = output.status.code().unwrap();
    let text = if code == 0 {
        output.stdout
    } else {
        output.stderr
    };
    let text = String::from_utf8_lossy(&text);
    let json = serde_json::from_str(text.trim())
        .unwrap_or_else(|error| panic!("{args:?}: not JSON ({error}): {text}"));
    (code, json)
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

const REFUSAL: &[&str] = &["error", "kind", "ok"];

#[test]
fn help_lists_the_commands() {
    let (code, json) = run("help", &["cli", "help", "--json"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(keys(&json), ["help", "ok"]);
}

#[test]
fn version_answers_the_version() {
    let (code, json) = run("version", &["cli", "version", "--json"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(keys(&json), ["ok", "version"]);
    assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
}

#[test]
fn settings_answers_the_developer_options() {
    let (code, json) = run("settings", &["cli", "settings", "--json"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        keys(&json),
        [
            "agent_access",
            "developer_mode",
            "diagnostics_builds",
            "keep_log_history",
            "ok",
            "verbose_builds"
        ]
    );
    assert_eq!(json["developer_mode"], false);
}

#[test]
fn logs_says_when_there_is_no_log_yet() {
    let (code, json) = run("logs", &["cli", "logs", "x/y", "--json"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(keys(&json), ["lines", "ok", "repo"]);
    assert!(json["lines"].is_null());
}

#[test]
fn deps_answers_what_builds_need_on_this_pc() {
    let (code, json) = run("deps", &["cli", "deps", "--json"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        keys(&json),
        [
            "deps",
            "libraries",
            "notes",
            "ok",
            "program",
            "program_kind",
            "system"
        ]
    );
}

#[test]
fn the_changing_commands_are_refused_without_developer_mode() {
    for (name, args) in [
        ("install", &["cli", "install", "x/y", "--json"][..]),
        ("update", &["cli", "update", "x/y", "--json"]),
        ("play", &["cli", "play", "x/y", "--json"]),
        ("fix", &["cli", "fix", "x/y", "--json"]),
        ("dev-run", &["cli", "dev-run", "x/y", "--json"]),
        ("set", &["cli", "set", "verbose_builds", "true", "--json"]),
    ] {
        let (code, json) = run(name, args);
        assert_eq!(code, EXIT_REFUSED, "{name}");
        assert_eq!(keys(&json), REFUSAL, "{name}");
        assert_eq!(json["kind"], "refused", "{name}");
    }
}

#[test]
fn the_harness_commands_are_refused_while_the_harness_is_off() {
    for (name, args) in [
        ("harness", &["cli", "harness", "x/y", "--json"][..]),
        ("harness-list", &["cli", "harness-list", "x/y", "--json"]),
        (
            "harness-results",
            &["cli", "harness-results", "x/y", "--json"],
        ),
    ] {
        let (code, json) = run(name, args);
        assert_eq!(code, EXIT_REFUSED, "{name}");
        assert_eq!(keys(&json), REFUSAL, "{name}");
    }
}

#[test]
fn a_command_line_not_understood_is_a_usage_error() {
    for (name, args) in [
        ("unknown", &["cli", "no-such-command", "--json"][..]),
        ("no-repo", &["cli", "install", "--json"]),
        ("tail", &["cli", "logs", "x/y", "--tail", "--json"]),
    ] {
        let (code, json) = run(name, args);
        assert_eq!(code, EXIT_USAGE, "{name}");
        assert_eq!(keys(&json), REFUSAL, "{name}");
        assert_eq!(json["kind"], "usage", "{name}");
    }
}

#[test]
fn the_old_fix_flag_is_refused_without_developer_mode() {
    let dir = home("old-fix");
    let output = Command::new(env!("CARGO_BIN_EXE_romevi"))
        .args(["--fix", "x/y"])
        .env("APPDATA", dir.join("roaming"))
        .env("LOCALAPPDATA", dir.join("local"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("HOME", &dir)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("refused: "));
}
