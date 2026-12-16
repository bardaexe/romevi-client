// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's command line: `romevi cli <command> [args] [--json]`, without a window.
//! The read-only commands always run; the changing ones (jobs and `set`) need Developer mode,
//! AI agent access and no other ROME VI window, the same rule `--fix` always had.
//!
//! The old flags stay as aliases (scripts/romevi-agent.mjs runs them): `--fix <repo>`,
//! `--dev-run <repo>`, `--runtime-deps [<repo>]` and `--dump-snapshot`.
//!
//! Exit codes: 0 ok, 1 refused, 2 usage, 3 failure. Errors go to stderr. Everything printed
//! is scrubbed of the player's name and folders, as the job log is.
//!
//! - [`parse`]: the command line: the commands, their words and flags, and the old flags.
//! - [`rules`]: what a changing command needs, and what a job's answer means for the CLI.
//! - [`read`]: the commands that need the launcher: reading its state, `set`, and the harness lists.
//! - [`jobs`]: jobs from the command line: install, update, play, fix, dev-run and the harness run.

use crate::app::App;
use serde_json::{json, Value};
use std::io::Write;

mod jobs;
mod parse;
mod read;
mod rules;
#[cfg(test)]
mod tests;

pub(crate) use jobs::*;
pub(crate) use parse::*;
pub(crate) use read::*;
pub(crate) use rules::*;

pub(crate) const OK: i32 = 0;

pub(crate) const REFUSED: i32 = 1;

pub(crate) const USAGE: i32 = 2;

pub(crate) const FAILURE: i32 = 3;

/// `harness`: the run went, and its verdict is fail.
pub(crate) const VERDICT_FAIL: i32 = 4;

/// Runs a CLI command when the process was started as one, then exits. Returns when the
/// window should start.
pub(crate) fn run_if_asked() {
    let args: Vec<String> = std::env::args().collect();
    let Some(parsed) = from_process_args(&args) else {
        return;
    };
    crate::platform::attach_console();
    let json = args.iter().any(|a| a == "--json") || matches!(&parsed, Ok(command) if command.json);
    let code = match parsed {
        Ok(parsed) => run(parsed),
        Err(ParseError::Usage(text)) => fail(USAGE, &text, json),
        Err(ParseError::Refused(text)) => fail(REFUSED, &text, json),
    };
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}

pub(crate) fn fail(code: i32, text: &str, json: bool) -> i32 {
    let kind = match code {
        USAGE => "usage",
        REFUSED => "refused",
        _ => "error",
    };
    if json {
        eprintln!("{}", json!({ "ok": false, "kind": kind, "error": text }));
    } else {
        eprintln!("{kind}: {text}");
    }
    code
}

/// Scrubs every string in a JSON value of the player's name and folders.
pub(crate) fn scrub_value(value: &mut Value, private: &[String]) {
    match value {
        Value::String(text) => *text = crate::fix::report::scrub(text, private),
        Value::Array(items) => items.iter_mut().for_each(|v| scrub_value(v, private)),
        Value::Object(map) => map.values_mut().for_each(|v| scrub_value(v, private)),
        _ => {}
    }
}

/// Prints the result: the JSON object, or the human lines. Both scrubbed.
pub(crate) fn out(json: bool, mut data: Value, lines: Vec<String>, private: &[String]) {
    if json {
        scrub_value(&mut data, private);
        println!(
            "{}",
            serde_json::to_string_pretty(&data).unwrap_or_default()
        );
    } else {
        for line in lines {
            println!("{}", crate::fix::report::scrub(&line, private));
        }
    }
}

pub(crate) fn new_app() -> App {
    App::new(
        crate::core::notify::Ctx::new(|| {}),
        crate::settings::store::load(),
    )
}

pub(crate) fn settings_json() -> Value {
    std::fs::read_to_string(crate::settings::store::file())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

pub(crate) fn on(settings: &Value, key: &str) -> bool {
    settings.get(key) == Some(&Value::Bool(true))
}

pub(crate) fn run(parsed: Parsed) -> i32 {
    let json = parsed.json;
    if parsed.cmd.harness() && !on(&settings_json(), "harness_on") {
        return fail(
            REFUSED,
            "The test harness is off. Ask the player to turn on Settings > Developer > Test harness in ROME VI. Nothing was run.",
            json,
        );
    }
    if parsed.cmd.changes() {
        let other = match crate::platform::other_launcher_running(std::process::id()) {
            Ok(other) => other,
            Err(error) => return fail(FAILURE, &error, json),
        };
        if let Err(reason) = change_allowed(&settings_json(), other) {
            return fail(REFUSED, &reason, json);
        }
    }
    match parsed.cmd {
        Cmd::Help => {
            if json {
                println!(
                    "{}",
                    json!({ "ok": true, "help": HELP.lines().collect::<Vec<_>>() })
                );
            } else {
                println!("{HELP}");
            }
            OK
        }
        Cmd::Version => {
            let version = env!("CARGO_PKG_VERSION");
            out(
                json,
                json!({ "ok": true, "version": version }),
                vec![format!("ROME VI {version}")],
                &[],
            );
            OK
        }
        Cmd::Settings => {
            let settings = settings_json();
            let developer = on(&settings, "developer_mode") || on(&settings, "agent_access");
            let data = json!({
                "ok": true,
                "developer_mode": developer,
                "agent_access": on(&settings, "agent_access"),
                "keep_log_history": on(&settings, "keep_log_history"),
                "verbose_builds": on(&settings, "verbose_builds"),
                "diagnostics_builds": on(&settings, "diagnostics_builds"),
            });
            let lines = data
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, _)| *k != "ok")
                .map(|(k, v)| format!("{k:<20} {v}"))
                .collect();
            out(json, data, lines, &[]);
            OK
        }
        cmd => with_app(cmd, json),
    }
}
