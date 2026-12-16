// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use std::path::Path;

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

fn cmd(line: &str) -> Cmd {
    parse(&args(line)).unwrap().cmd
}

#[test]
fn parses_read_only_commands() {
    assert_eq!(cmd(""), Cmd::Help);
    assert_eq!(cmd("--help"), Cmd::Help);
    assert_eq!(cmd("status"), Cmd::Status);
    assert_eq!(cmd("projects"), Cmd::Projects { installed: false });
    assert_eq!(
        cmd("projects --installed"),
        Cmd::Projects { installed: true }
    );
    assert_eq!(
        cmd("logs a/b --tail 20"),
        Cmd::Logs {
            repo: "a/b".into(),
            tail: Some(20)
        }
    );
    assert_eq!(cmd("deps"), Cmd::Deps { repo: None });
    assert_eq!(
        cmd("deps a/b"),
        Cmd::Deps {
            repo: Some("a/b".into())
        }
    );
    let parsed = parse(&args("snapshot --json")).unwrap();
    assert!(parsed.json);
    assert_eq!(parsed.cmd, Cmd::Snapshot);
}

#[test]
fn parses_changing_commands() {
    assert_eq!(
        cmd("dev-run a/b"),
        Cmd::Job {
            kind: JobKind::DevRun,
            repo: "a/b".into()
        }
    );
    assert_eq!(
        cmd("set verbose_builds true"),
        Cmd::Set {
            key: DevKey::VerboseBuilds,
            value: true
        }
    );
    assert!(cmd("fix a/b").changes());
    assert!(!cmd("status").changes());
}

#[test]
fn parses_harness_commands() {
    assert_eq!(
        cmd("harness a/b --scenario soak --minutes 3"),
        Cmd::Harness {
            repo: "a/b".into(),
            scenario: Some("soak".into()),
            minutes: Some(3)
        }
    );
    assert!(cmd("harness a/b").changes());
    assert!(cmd("harness a/b").harness());
    assert!(!cmd("harness-list a/b").changes());
    assert!(cmd("harness-list a/b").harness());
    assert_eq!(
        cmd("harness-results a/b --last 5"),
        Cmd::HarnessResults {
            repo: "a/b".into(),
            last: Some(5)
        }
    );
    for line in [
        "harness",
        "harness a/b --scenario",
        "harness a/b --minutes 0",
        "harness a/b --last 2",
        "harness-results a/b --scenario boot",
        "status --last 3",
    ] {
        assert!(
            matches!(parse(&args(line)), Err(ParseError::Usage(_))),
            "{line}"
        );
    }
}

#[test]
fn usage_errors() {
    for line in [
        "nope",
        "fix",
        "fix a b",
        "status extra",
        "logs a/b --tail",
        "logs a/b --tail x",
        "status --tail 3",
        "status --installed",
        "status --bogus",
        "set verbose_builds maybe",
        "set colour true",
    ] {
        assert!(
            matches!(parse(&args(line)), Err(ParseError::Usage(_))),
            "{line}"
        );
    }
}

#[test]
fn set_refuses_the_warned_switches() {
    for line in ["set developer_mode true", "set agent_access false"] {
        assert!(
            matches!(parse(&args(line)), Err(ParseError::Refused(_))),
            "{line}"
        );
    }
}

#[test]
fn old_flags_are_aliases() {
    let run = |line: &str| from_process_args(&args(&format!("romevi {line}")));
    assert!(run("").is_none());
    assert_eq!(
        run("--fix a/b").unwrap().unwrap().cmd,
        Cmd::Job {
            kind: JobKind::Fix,
            repo: "a/b".into()
        }
    );
    assert!(matches!(run("--fix"), Some(Err(ParseError::Usage(_)))));
    let deps = run("--runtime-deps").unwrap().unwrap();
    assert_eq!(deps.cmd, Cmd::Deps { repo: None });
    assert!(deps.json);
    assert_eq!(run("--dump-snapshot").unwrap().unwrap().cmd, Cmd::Snapshot);
    assert_eq!(run("cli status --json").unwrap().unwrap().cmd, Cmd::Status);
}

#[test]
fn changes_need_developer_mode_agent_access_and_no_window() {
    let settings = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    assert!(change_allowed(&Value::Null, false)
        .unwrap_err()
        .contains("Developer mode is off"));
    assert!(
        change_allowed(&settings(r#"{"developer_mode":true}"#), false)
            .unwrap_err()
            .contains("agent access is off")
    );
    assert!(change_allowed(
        &settings(r#"{"developer_mode":true,"agent_access":true}"#),
        true
    )
    .unwrap_err()
    .contains("is running"));
    assert!(change_allowed(
        &settings(r#"{"developer_mode":true,"agent_access":true}"#),
        false
    )
    .is_ok());
    // Agent access from before Developer mode existed counts as Developer mode.
    assert!(change_allowed(&settings(r#"{"agent_access":true}"#), false).is_ok());
    assert!(change_allowed(&settings(r#"{"agent_access":"yes"}"#), false).is_err());
}

#[test]
fn job_prechecks() {
    let project = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    let fresh = project(r#"{"repo":"a/b","installed":false,"kind":"git","custom":false}"#);
    assert!(job_precheck(JobKind::Install, &fresh, &[]).is_err());
    assert!(job_precheck(JobKind::Install, &fresh, &["a/b".into()]).is_ok());
    assert!(job_precheck(JobKind::Update, &fresh, &["a/b".into()]).is_err());
    assert!(job_precheck(JobKind::Fix, &fresh, &[]).is_err());
    let zip = project(r#"{"repo":"a/z","installed":false,"kind":"zip","custom":false}"#);
    assert!(job_precheck(JobKind::Install, &zip, &[]).is_ok());
    // ROME VI's own channels are never asked about.
    let channel =
        project(r#"{"repo":"romevi://beta","installed":false,"kind":"git","custom":false}"#);
    assert!(job_precheck(JobKind::Install, &channel, &[]).is_ok());
    let built = project(r#"{"repo":"a/b","installed":true,"kind":"git","runnable":true}"#);
    assert!(job_precheck(JobKind::Install, &built, &[]).is_err());
    assert!(job_precheck(JobKind::Update, &built, &[]).is_ok());
    assert!(job_precheck(JobKind::Play, &built, &[]).is_ok());
    let idle = project(r#"{"repo":"a/b","installed":true,"kind":"git","runnable":false}"#);
    assert!(job_precheck(JobKind::Play, &idle, &[]).is_err());
    assert!(job_precheck(JobKind::Fix, &idle, &[]).is_ok());
}

#[test]
fn play_answers() {
    assert_eq!(play_next(&json!({"next":"started"})), PlayNext::Started);
    assert_eq!(play_next(&json!({"next":"saves"})), PlayNext::Saves);
    assert!(matches!(
        play_next(&json!({"next":"presets"})),
        PlayNext::Refuse(_)
    ));
    assert!(matches!(play_next(&Value::Null), PlayNext::Refuse(_)));
}

#[test]
fn shims_run_cli() {
    let shims = shims(Path::new("/opt/romevi/romevi"));
    assert_eq!(shims.len(), 1);
    let (name, text) = &shims[0];
    assert!(text.contains(" cli "));
    if cfg!(windows) {
        assert_eq!(*name, "romevi.cmd");
        assert!(text.contains("%*"));
    } else {
        assert_eq!(*name, "romevi");
        assert!(text.starts_with("#!/bin/sh\n"));
        assert!(text.contains("'/opt/romevi/romevi' cli \"$@\""));
    }
}
