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

use crate::api::actions::DeveloperAction;
use crate::api::actions::FixAction;
use crate::api::actions::InstallAction;
use crate::api::actions::PlayAction;
use crate::api::{Action, Outcome, SaveChoice};
use crate::app::App;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

const OK: i32 = 0;
const REFUSED: i32 = 1;
const USAGE: i32 = 2;
const FAILURE: i32 = 3;
/// `harness`: the run went, and its verdict is fail.
const VERDICT_FAIL: i32 = 4;

/// A job the CLI can start for one project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JobKind {
    Install,
    Update,
    Play,
    Fix,
    DevRun,
}

impl JobKind {
    fn word(self) -> &'static str {
        match self {
            JobKind::Install => "install",
            JobKind::Update => "update",
            JobKind::Play => "play",
            JobKind::Fix => "fix",
            JobKind::DevRun => "dev-run",
        }
    }
}

/// The Developer options `set` may change. Developer mode and agent access are not among
/// them: those need the warning in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DevKey {
    KeepLogHistory,
    VerboseBuilds,
    DiagnosticsBuilds,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Cmd {
    Help,
    Version,
    Status,
    Projects {
        installed: bool,
    },
    Project {
        repo: String,
    },
    Logs {
        repo: String,
        tail: Option<usize>,
    },
    Deps {
        repo: Option<String>,
    },
    Snapshot,
    Settings,
    Job {
        kind: JobKind,
        repo: String,
    },
    Set {
        key: DevKey,
        value: bool,
    },
    /// The test harness (harness.rs): one run under a scenario (`boot` when none is named).
    Harness {
        repo: String,
        scenario: Option<String>,
        minutes: Option<u32>,
    },
    HarnessList {
        repo: String,
    },
    HarnessResults {
        repo: String,
        last: Option<usize>,
    },
}

impl Cmd {
    /// Whether the command changes anything (and so needs Developer mode and agent access).
    fn changes(&self) -> bool {
        matches!(
            self,
            Cmd::Job { .. } | Cmd::Set { .. } | Cmd::Harness { .. }
        )
    }

    /// Whether the command is the test harness's, which needs it on.
    fn harness(&self) -> bool {
        matches!(
            self,
            Cmd::Harness { .. } | Cmd::HarnessList { .. } | Cmd::HarnessResults { .. }
        )
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Parsed {
    pub(crate) cmd: Cmd,
    pub(crate) json: bool,
}

/// Why a command line was not understood (exit 2), or a refusal (exit 1).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ParseError {
    Usage(String),
    Refused(String),
}

const HELP: &str = "\
Usage: romevi cli <command> [arguments] [--json]

Read-only, always allowed:
  help                          this list
  version                       the launcher's version
  status                        version, Developer mode, agent access, workspace kind, job, projects
  projects [--installed]        repo, name, installed, version, kind
  project <repo>                one project as the window sees it
  logs <repo> [--tail N]        the last job's log (logs/<slug>.log)
  deps [<repo>]                 what builds need on this PC, and a build's libraries
  snapshot                      the launcher's whole state, as JSON
  settings                      the Developer settings
  harness-list <repo>           the test harness scenarios a project can run (harness on)
  harness-results <repo> [--last N]
                                the newest test harness verdicts (harness on)

Changing (Developer mode and AI agent access on, no ROME VI window running):
  install <repo>                install a project
  update <repo>                 update an installed project
  play <repo>                   play, continuing the build's saves
  fix <repo>                    Fix and verify
  dev-run <repo>                one developer run, output kept in logs/devrun/
  set <option> <true|false>     keep_log_history, verbose_builds or diagnostics_builds
  harness <repo> [--scenario X] [--minutes N]
                                one test harness run (boot by default), its verdict in
                                logs/harness/; the harness must be on. Exit 0 pass, 4 fail, 3 error

Jobs print their log as it comes and end with a STAGE line.
--json prints one JSON object at the end instead.
Exit codes: 0 ok, 1 refused, 2 usage error, 3 failure. Errors go to stderr.";

/// The arguments after `cli`.
pub(crate) fn parse(args: &[String]) -> Result<Parsed, ParseError> {
    let usage = |text: String| Err(ParseError::Usage(text));
    let mut json = false;
    let mut installed = false;
    let mut tail = None;
    let mut scenario: Option<String> = None;
    let mut minutes = None;
    let mut last = None;
    let mut words: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--json" => json = true,
            "--installed" => installed = true,
            "--tail" => {
                let Some(n) = args.get(i + 1).and_then(|n| n.parse::<usize>().ok()) else {
                    return usage("--tail needs a number".into());
                };
                tail = Some(n);
                i += 1;
            }
            "--scenario" => {
                let Some(name) = args.get(i + 1).filter(|n| !n.starts_with('-')) else {
                    return usage("--scenario needs a name".into());
                };
                scenario = Some(name.clone());
                i += 1;
            }
            "--minutes" | "--last" => {
                let Some(n) = args
                    .get(i + 1)
                    .and_then(|n| n.parse::<u32>().ok())
                    .filter(|n| *n > 0)
                else {
                    return usage(format!("{arg} needs a number"));
                };
                if arg == "--minutes" {
                    minutes = Some(n);
                } else {
                    last = Some(n as usize);
                }
                i += 1;
            }
            "--help" | "-h" => words.insert(0, "help"),
            a if a.starts_with("--") => return usage(format!("unknown option {a}")),
            a => words.push(a),
        }
        i += 1;
    }
    let (name, rest) = match words.split_first() {
        Some((name, rest)) => (*name, rest),
        None => ("help", &[][..]),
    };
    let count = |allowed: &[usize]| -> Result<(), ParseError> {
        if allowed.contains(&rest.len()) {
            Ok(())
        } else {
            Err(ParseError::Usage(format!(
                "{name} takes {} argument(s). Run: romevi cli help",
                allowed
                    .iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(" or ")
            )))
        }
    };
    let repo = || rest[0].to_string();
    if installed && name != "projects" {
        return usage(format!("{name} does not take --installed"));
    }
    if tail.is_some() && name != "logs" {
        return usage(format!("{name} does not take --tail"));
    }
    if (scenario.is_some() || minutes.is_some()) && name != "harness" {
        return usage(format!("{name} does not take --scenario or --minutes"));
    }
    if last.is_some() && name != "harness-results" {
        return usage(format!("{name} does not take --last"));
    }
    let cmd = match name {
        "help" => {
            count(&[0])?;
            Cmd::Help
        }
        "version" => {
            count(&[0])?;
            Cmd::Version
        }
        "status" => {
            count(&[0])?;
            Cmd::Status
        }
        "projects" => {
            count(&[0])?;
            Cmd::Projects { installed }
        }
        "project" => {
            count(&[1])?;
            Cmd::Project { repo: repo() }
        }
        "logs" => {
            count(&[1])?;
            Cmd::Logs { repo: repo(), tail }
        }
        "deps" => {
            count(&[0, 1])?;
            Cmd::Deps {
                repo: rest.first().map(|r| r.to_string()),
            }
        }
        "snapshot" => {
            count(&[0])?;
            Cmd::Snapshot
        }
        "settings" => {
            count(&[0])?;
            Cmd::Settings
        }
        "install" | "update" | "play" | "fix" | "dev-run" => {
            count(&[1])?;
            let kind = match name {
                "install" => JobKind::Install,
                "update" => JobKind::Update,
                "play" => JobKind::Play,
                "fix" => JobKind::Fix,
                _ => JobKind::DevRun,
            };
            Cmd::Job { kind, repo: repo() }
        }
        "set" => {
            count(&[2])?;
            let key = match rest[0] {
                "keep_log_history" => DevKey::KeepLogHistory,
                "verbose_builds" => DevKey::VerboseBuilds,
                "diagnostics_builds" => DevKey::DiagnosticsBuilds,
                "developer_mode" | "agent_access" => {
                    return Err(ParseError::Refused(format!(
                        "{} can only be changed in the window, after its warning.",
                        rest[0]
                    )))
                }
                other => {
                    return usage(format!(
                        "unknown option {other}: keep_log_history, verbose_builds or diagnostics_builds"
                    ))
                }
            };
            let value = match rest[1] {
                "true" | "on" => true,
                "false" | "off" => false,
                other => return usage(format!("{other} is not true or false")),
            };
            Cmd::Set { key, value }
        }
        "harness" => {
            count(&[1])?;
            Cmd::Harness {
                repo: repo(),
                scenario,
                minutes,
            }
        }
        "harness-list" => {
            count(&[1])?;
            Cmd::HarnessList { repo: repo() }
        }
        "harness-results" => {
            count(&[1])?;
            Cmd::HarnessResults { repo: repo(), last }
        }
        other => return usage(format!("unknown command \"{other}\". Run: romevi cli help")),
    };
    Ok(Parsed { cmd, json })
}

/// The process's arguments as a CLI run: `cli ...`, or one of the old flags. None: the window.
pub(crate) fn from_process_args(args: &[String]) -> Option<Result<Parsed, ParseError>> {
    if args.get(1).map(String::as_str) == Some("cli") {
        return Some(parse(&args[2..]));
    }
    let at = |flag: &str| args.iter().position(|a| a == flag);
    let next = |at: usize| args.get(at + 1).filter(|a| !a.starts_with("--")).cloned();
    for (flag, kind) in [("--fix", JobKind::Fix), ("--dev-run", JobKind::DevRun)] {
        if let Some(at) = at(flag) {
            return Some(match next(at) {
                Some(repo) => Ok(Parsed {
                    cmd: Cmd::Job { kind, repo },
                    json: false,
                }),
                None => Err(ParseError::Usage(format!("{flag} needs a repo"))),
            });
        }
    }
    // The agent tool reads the report as JSON.
    if let Some(at) = at("--runtime-deps") {
        return Some(Ok(Parsed {
            cmd: Cmd::Deps { repo: next(at) },
            json: true,
        }));
    }
    if at("--dump-snapshot").is_some() {
        return Some(Ok(Parsed {
            cmd: Cmd::Snapshot,
            json: false,
        }));
    }
    None
}

/// Whether a changing command may run, from settings.json as read and whether another
/// ROME VI runs: Developer mode on, AI agent access on, and no window.
pub(crate) fn change_allowed(settings: &Value, other_running: bool) -> Result<(), String> {
    let on = |key: &str| settings.get(key) == Some(&Value::Bool(true));
    if !crate::online::channels::developer_role() {
        return Err(format!(
            "{} Nothing was changed.",
            crate::online::channels::NEEDS_ROLE
        ));
    }
    // Agent access from before Developer mode existed counts as Developer mode (Saved::developer).
    if !on("developer_mode") && !on("agent_access") {
        return Err("Developer mode is off. Ask the player to turn on Developer mode and 'AI agent access' in ROME VI Settings. Nothing was changed.".into());
    }
    if !on("agent_access") {
        return Err("AI agent access is off. Ask the player to turn on 'AI agent access' in ROME VI Settings. Nothing was changed.".into());
    }
    if other_running {
        return Err(
            "ROME VI is running. Close it first: it may hold the files, and it would overwrite the settings."
                .into(),
        );
    }
    Ok(())
}

/// Whether a job may start for this project as the snapshot shows it, before asking the launcher.
pub(crate) fn job_precheck(
    kind: JobKind,
    project: &Value,
    trusted: &[String],
) -> Result<(), String> {
    let installed = project["installed"] == Value::Bool(true);
    let repo = project["repo"].as_str().unwrap_or_default();
    match kind {
        JobKind::Install if installed => Err(format!(
            "{repo} is installed already. To get its newest version: update {repo}"
        )),
        JobKind::Install => {
            // The window asks once before a listed Git project's first install (trust-dialog.tsx);
            // ROME VI's own channels are never asked about.
            let custom = project["custom"] == Value::Bool(true);
            let git = project["kind"] == "git";
            let channel = crate::online::channels::of(repo).is_some();
            if git && !custom && !channel && !trusted.iter().any(|t| t == repo) {
                Err(format!("{repo} was never trusted on this PC. Install it once in the window, which asks whether you trust its author."))
            } else {
                Ok(())
            }
        }
        _ if !installed => Err(format!("{repo} is not installed.")),
        JobKind::Play | JobKind::DevRun if project["runnable"] == Value::Bool(false) => {
            Err(format!("{repo} has no program to start."))
        }
        _ => Ok(()),
    }
}

/// What Play answered: start the game with the build's saves, the game started already, or a
/// refusal when the window has to ask once.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PlayNext {
    Started,
    Saves,
    Refuse(String),
}

pub(crate) fn play_next(answer: &Value) -> PlayNext {
    match answer["next"].as_str() {
        Some("started") => PlayNext::Started,
        Some("saves") => PlayNext::Saves,
        Some("presets") => PlayNext::Refuse(
            "This project asks which launch preset to use. Pick it in the window once, then play from here.".into(),
        ),
        _ => PlayNext::Refuse("Play asked something the command line cannot answer. Play it in the window once.".into()),
    }
}

/// Command shims for the agent kit: `romevi` runs the launcher's `cli` with its arguments.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn shims(exe: &Path) -> Vec<(&'static str, String)> {
    let exe = exe.display().to_string();
    if cfg!(windows) {
        // A batch file waits for the (GUI-subsystem) launcher and passes its exit code on.
        vec![(
            "romevi.cmd",
            format!("@echo off\r\n\"{exe}\" cli %*\r\nexit /b %ERRORLEVEL%\r\n"),
        )]
    } else {
        let quoted = format!("'{}'", exe.replace('\'', r"'\''"));
        vec![("romevi", format!("#!/bin/sh\nexec {quoted} cli \"$@\"\n"))]
    }
}

/// Runs a CLI command when the process was started as one, then exits. Returns when the
/// window should start.
pub(crate) fn run_if_asked() {
    let args: Vec<String> = std::env::args().collect();
    let Some(parsed) = from_process_args(&args) else {
        return;
    };
    crate::platform::attach_console();
    let json = args.iter().any(|a| a == "--json") || matches!(&parsed, Ok(p) if p.json);
    let code = match parsed {
        Ok(parsed) => run(parsed),
        Err(ParseError::Usage(text)) => fail(USAGE, &text, json),
        Err(ParseError::Refused(text)) => fail(REFUSED, &text, json),
    };
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}

fn fail(code: i32, text: &str, json: bool) -> i32 {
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
fn scrub_value(value: &mut Value, private: &[String]) {
    match value {
        Value::String(s) => *s = crate::fix::report::scrub(s, private),
        Value::Array(items) => items.iter_mut().for_each(|v| scrub_value(v, private)),
        Value::Object(map) => map.values_mut().for_each(|v| scrub_value(v, private)),
        _ => {}
    }
}

/// Prints the result: the JSON object, or the human lines. Both scrubbed.
fn out(json: bool, mut data: Value, lines: Vec<String>, private: &[String]) {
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

fn new_app() -> App {
    App::new(
        crate::core::notify::Ctx::new(|| {}),
        crate::settings::store::load(),
    )
}

fn settings_json() -> Value {
    std::fs::read_to_string(crate::settings::store::file())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

/// A snapshot once the project list arrived (or after 20 s); with `system`, also the PC's look.
fn wait_snapshot(app: &mut App, system: bool) -> Value {
    let mut snapshot = Value::Null;
    for tries in 0..80 {
        let ready = app.list_ready();
        snapshot = serde_json::to_value(app.snapshot()).unwrap_or(Value::Null);
        if ready && !system {
            break;
        }
        if snapshot["list"]["status"] != "loading"
            && (!system || !snapshot["system"].is_null() || tries >= 76)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    snapshot
}

/// Every project the snapshot knows: the list's and the player's own.
fn all_projects(snapshot: &Value) -> Vec<&Value> {
    let list = snapshot["list"]["items"].as_array().into_iter().flatten();
    let custom = snapshot["custom"].as_array().into_iter().flatten();
    list.chain(custom).collect()
}

fn find_project<'a>(snapshot: &'a Value, repo: &str) -> Option<&'a Value> {
    let all = all_projects(snapshot);
    all.iter()
        .find(|p| p["repo"] == repo)
        .or_else(|| {
            all.iter().find(|p| {
                p["repo"]
                    .as_str()
                    .is_some_and(|r| r.eq_ignore_ascii_case(repo))
            })
        })
        .copied()
}

fn version_of(project: &Value) -> Option<String> {
    if let Some(tag) = project["release"]["tag"].as_str() {
        return Some(tag.to_string());
    }
    project["built"]
        .as_str()
        .map(|c| c.chars().take(10).collect())
}

fn on(settings: &Value, key: &str) -> bool {
    settings.get(key) == Some(&Value::Bool(true))
}

fn run(parsed: Parsed) -> i32 {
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
            let s = settings_json();
            let developer = on(&s, "developer_mode") || on(&s, "agent_access");
            let data = json!({
                "ok": true,
                "developer_mode": developer,
                "agent_access": on(&s, "agent_access"),
                "keep_log_history": on(&s, "keep_log_history"),
                "verbose_builds": on(&s, "verbose_builds"),
                "diagnostics_builds": on(&s, "diagnostics_builds"),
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

/// The commands that need the launcher itself.
fn with_app(cmd: Cmd, json: bool) -> i32 {
    let mut app = new_app();
    let private = app.private_text();
    match cmd {
        Cmd::Status => {
            let s = settings_json();
            let snap = wait_snapshot(&mut app, false);
            let projects = all_projects(&snap);
            let installed = projects.iter().filter(|p| p["installed"] == true).count();
            let (running, stage) = app.job_running();
            let job = json!({
                "running": running,
                "repo": snap["job"]["repo"],
                "stage": stage,
                "failed": snap["job"]["failed"],
                "active_builds": snap["active_builds"],
            });
            let workspace = if snap["settings"]["install_dir_custom"] == true {
                "custom"
            } else {
                "default"
            };
            let data = json!({
                "ok": true,
                "version": env!("CARGO_PKG_VERSION"),
                "developer_mode": on(&s, "developer_mode") || on(&s, "agent_access"),
                "agent_access": on(&s, "agent_access"),
                "workspace": workspace,
                "list": snap["list"]["status"],
                "job": job,
                "projects": projects.len(),
                "installed": installed,
            });
            let lines = vec![
                format!("ROME VI {}", data["version"].as_str().unwrap_or_default()),
                format!(
                    "Developer mode:  {}",
                    yes_no(data["developer_mode"] == true)
                ),
                format!("Agent access:    {}", yes_no(data["agent_access"] == true)),
                format!(
                    "Workspace:       {}",
                    data["workspace"].as_str().unwrap_or_default()
                ),
                format!(
                    "Job:             {}",
                    if running {
                        format!(
                            "{} ({})",
                            stage,
                            snap["job"]["repo"].as_str().unwrap_or("a build")
                        )
                    } else {
                        "none running".into()
                    }
                ),
                format!(
                    "Projects:        {} ({} installed, list {})",
                    projects.len(),
                    installed,
                    data["list"].as_str().unwrap_or("unknown")
                ),
            ];
            out(json, data, lines, &private);
            OK
        }
        Cmd::Projects { installed } => {
            let snap = wait_snapshot(&mut app, false);
            let rows: Vec<Value> = all_projects(&snap)
                .into_iter()
                .filter(|p| !installed || p["installed"] == true)
                .map(|p| {
                    json!({
                        "repo": p["repo"],
                        "name": p["name"],
                        "installed": p["installed"],
                        "version": version_of(p),
                        "kind": p["kind"],
                    })
                })
                .collect();
            let lines = rows
                .iter()
                .map(|r| {
                    format!(
                        "{:<44} {:<5} {:<12} {:<6} {}",
                        r["repo"].as_str().unwrap_or_default(),
                        if r["installed"] == true { "yes" } else { "no" },
                        r["version"].as_str().unwrap_or("-"),
                        r["kind"].as_str().unwrap_or_default(),
                        r["name"].as_str().unwrap_or_default(),
                    )
                })
                .collect();
            out(
                json,
                json!({ "ok": true, "projects": rows }),
                lines,
                &private,
            );
            OK
        }
        Cmd::Project { repo } => {
            let snap = wait_snapshot(&mut app, false);
            let Some(project) = find_project(&snap, &repo) else {
                return fail(FAILURE, &format!("no project {repo} in the list"), json);
            };
            let mut data = json!({ "ok": true, "project": project });
            scrub_value(&mut data, &private);
            if json {
                out(json, data, Vec::new(), &private);
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&data["project"]).unwrap_or_default()
                );
            }
            OK
        }
        Cmd::Logs { repo, tail } => {
            let lines = crate::job::log::read_tail(
                &crate::core::dirs::workspace(),
                &crate::core::text::slug(&repo),
                tail.unwrap_or(usize::MAX),
            );
            match lines {
                Some(lines) => {
                    out(
                        json,
                        json!({ "ok": true, "repo": repo, "lines": lines }),
                        lines.clone(),
                        &private,
                    );
                    OK
                }
                None => {
                    out(
                        json,
                        json!({ "ok": true, "repo": repo, "lines": null }),
                        vec![format!("No job log for {repo} yet.")],
                        &private,
                    );
                    OK
                }
            }
        }
        Cmd::Deps { repo } => {
            if repo.is_some() {
                wait_snapshot(&mut app, false);
            }
            match app.act(Action::Developer(DeveloperAction::RuntimeDeps { repo })) {
                Ok(Outcome::Value(mut report)) => {
                    if let Value::Object(map) = &mut report {
                        map.insert("ok".into(), Value::Bool(true));
                    }
                    let lines = deps_lines(&report);
                    out(json, report, lines, &private);
                    OK
                }
                Ok(_) => OK,
                Err(error) => fail(FAILURE, &crate::fix::report::scrub(&error, &private), json),
            }
        }
        Cmd::Snapshot => {
            let mut snap = wait_snapshot(&mut app, true);
            if snap["list"]["status"] == "loading" {
                return fail(FAILURE, "the project list did not arrive in 20 s", json);
            }
            scrub_value(&mut snap, &private);
            println!(
                "{}",
                serde_json::to_string_pretty(&snap).unwrap_or_default()
            );
            OK
        }
        Cmd::Set { key, value } => {
            let (keep, verbose, diag) = match key {
                DevKey::KeepLogHistory => (Some(value), None, None),
                DevKey::VerboseBuilds => (None, Some(value), None),
                DevKey::DiagnosticsBuilds => (None, None, Some(value)),
            };
            if let Err(error) = app.act(Action::Developer(DeveloperAction::SetDeveloper {
                developer_mode: None,
                keep_log_history: keep,
                verbose_builds: verbose,
                diagnostics_builds: diag,
            })) {
                return fail(FAILURE, &error, json);
            }
            crate::settings::store::save(&app.settings.saved, &mut String::new());
            let name = match key {
                DevKey::KeepLogHistory => "keep_log_history",
                DevKey::VerboseBuilds => "verbose_builds",
                DevKey::DiagnosticsBuilds => "diagnostics_builds",
            };
            let mut data = json!({ "ok": true });
            data[name] = Value::Bool(value);
            out(
                json,
                data,
                vec![format!("{name} is now {value}.")],
                &private,
            );
            OK
        }
        Cmd::Job { kind, repo } => run_job(&mut app, kind, &repo, json, &private),
        Cmd::Harness {
            repo,
            scenario,
            minutes,
        } => run_harness(&mut app, &repo, scenario, minutes, json, &private),
        Cmd::HarnessList { repo } => {
            wait_snapshot(&mut app, false);
            match app.act(Action::Developer(DeveloperAction::HarnessScenarios {
                repo: repo.clone(),
            })) {
                Ok(Outcome::Value(mut found)) => {
                    let mut lines = vec![format!("Test harness scenarios for {repo}:")];
                    for s in found["scenarios"].as_array().into_iter().flatten() {
                        lines.push(format!(
                            "  {:<16} {:<9} {:>6} s  {}",
                            s["name"].as_str().unwrap_or_default(),
                            s["source"].as_str().unwrap_or_default(),
                            s["timeout_s"],
                            s["description"].as_str().unwrap_or_default()
                        ));
                    }
                    for problem in found["problems"].as_array().into_iter().flatten() {
                        lines.push(format!("Skipped: {}", problem.as_str().unwrap_or_default()));
                    }
                    found["ok"] = Value::Bool(true);
                    found["repo"] = Value::String(repo);
                    out(json, found, lines, &private);
                    OK
                }
                Ok(_) => OK,
                Err(error) => fail(FAILURE, &crate::fix::report::scrub(&error, &private), json),
            }
        }
        Cmd::HarnessResults { repo, last } => {
            wait_snapshot(&mut app, false);
            match app.act(Action::Developer(DeveloperAction::HarnessResults {
                repo: Some(repo.clone()),
                last: Some(last.unwrap_or(10)),
            })) {
                Ok(Outcome::Value(list)) => {
                    let items = list.as_array().cloned().unwrap_or_default();
                    let mut lines = vec![if items.is_empty() {
                        format!("No test harness verdicts for {repo} yet.")
                    } else {
                        format!("Test harness verdicts for {repo} (newest first):")
                    }];
                    for v in &items {
                        lines.push(format!(
                            "  {:<5} {:<16} {:>7} s  {}",
                            v["result"].as_str().unwrap_or_default().to_uppercase(),
                            v["scenario"].as_str().unwrap_or_default(),
                            v["duration_s"],
                            v["file"].as_str().unwrap_or_default()
                        ));
                    }
                    out(
                        json,
                        json!({ "ok": true, "repo": repo, "verdicts": items }),
                        lines,
                        &private,
                    );
                    OK
                }
                Ok(_) => OK,
                Err(error) => fail(FAILURE, &crate::fix::report::scrub(&error, &private), json),
            }
        }
        Cmd::Help | Cmd::Version | Cmd::Settings => OK,
    }
}

fn yes_no(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

fn deps_lines(report: &Value) -> Vec<String> {
    let mut lines = vec![format!(
        "Runtime on this PC ({}):",
        report["system"].as_str().unwrap_or("unknown")
    )];
    for d in report["deps"].as_array().into_iter().flatten() {
        let mark = if d["found"] == true {
            "ok     "
        } else if d["required"] == true {
            "MISSING"
        } else {
            "absent "
        };
        let detail = d["detail"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(|s| format!("  ({s})"))
            .unwrap_or_default();
        lines.push(format!(
            "  {mark} {}{detail}",
            d["name"].as_str().unwrap_or_default()
        ));
    }
    if let Some(program) = report["program"].as_str() {
        lines.push(format!(
            "Program: {program} ({})",
            report["program_kind"].as_str().unwrap_or("unknown")
        ));
        for l in report["libraries"].as_array().into_iter().flatten() {
            let found = l["path"].as_str().is_some();
            lines.push(format!(
                "  {} {}",
                if found { "ok     " } else { "MISSING" },
                l["name"].as_str().unwrap_or_default()
            ));
        }
    }
    for note in report["notes"].as_array().into_iter().flatten() {
        lines.push(format!("Note: {}", note.as_str().unwrap_or_default()));
    }
    lines
}

/// Starts a job, prints its log as it comes, and ends with its stage.
fn run_job(app: &mut App, kind: JobKind, repo: &str, json: bool, private: &[String]) -> i32 {
    let snap = wait_snapshot(app, false);
    let Some(project) = find_project(&snap, repo) else {
        return fail(REFUSED, &format!("no project {repo} in the list"), json);
    };
    let repo = project["repo"].as_str().unwrap_or(repo).to_string();
    if snap["notice_accepted"] != true {
        return fail(
            REFUSED,
            "The legal notice was not accepted yet. Open ROME VI once and accept it.",
            json,
        );
    }
    let trusted: Vec<String> = snap["settings"]["trusted"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(str::to_owned))
        .collect();
    if let Err(reason) = job_precheck(kind, project, &trusted) {
        return fail(REFUSED, &reason, json);
    }
    if app.job_running().0 {
        return fail(REFUSED, "Wait for the current job to finish.", json);
    }
    let started = match kind {
        JobKind::Install | JobKind::Update => app.act(Action::Install(InstallAction::Install {
            repo: repo.clone(),
        })),
        JobKind::Fix => app.act(Action::Fix(FixAction::Fix { repo: repo.clone() })),
        JobKind::DevRun => app.act(Action::Developer(DeveloperAction::DevRun {
            repo: repo.clone(),
        })),
        JobKind::Play => match app.act(Action::Play(PlayAction::Play { repo: repo.clone() })) {
            Ok(Outcome::Value(answer)) => match play_next(&answer) {
                PlayNext::Started => Ok(Outcome::Value(Value::Null)),
                PlayNext::Saves => app.act(Action::Play(PlayAction::StartWithSave {
                    repo: repo.clone(),
                    choice: SaveChoice::Continue,
                })),
                PlayNext::Refuse(reason) => return fail(REFUSED, &reason, json),
            },
            other => other,
        },
    };
    if let Err(error) = started {
        return fail(REFUSED, &crate::fix::report::scrub(&error, private), json);
    }
    let mut from = 0;
    let mut log = Vec::new();
    let mut seen_running = false;
    let (stage, failed) = loop {
        let _ = app.snapshot();
        let state = app.project_job_state(&repo);
        // An install runs as one of the parallel builds; every other job is the launcher's own.
        let view = if matches!(kind, JobKind::Install | JobKind::Update) {
            app.project_log_from(Some(&repo), from)
        } else {
            app.log_from(from)
        };
        from = view.from + view.lines.len();
        for line in view.lines {
            let line = crate::fix::report::scrub(&line, private);
            if !json {
                println!("{line}");
            }
            log.push(line);
        }
        let _ = std::io::stdout().flush();
        match state {
            Some((true, _, _)) => seen_running = true,
            Some((false, stage, failed)) => break (stage, failed),
            // Not started (another job held the launcher): nothing ran.
            None if !seen_running => break (String::new(), true),
            None => break (String::new(), false),
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let _ = app.snapshot();
    crate::settings::store::save(&app.settings.saved, &mut String::new());
    let stage = crate::fix::report::scrub(&stage, private);
    let failed = failed || stage.to_ascii_lowercase().contains("fail");
    if json {
        let keep = log.len().saturating_sub(400);
        out(
            true,
            json!({
                "ok": !failed,
                "command": kind.word(),
                "repo": repo,
                "stage": stage,
                "failed": failed,
                "log": &log[keep..],
            }),
            Vec::new(),
            private,
        );
    } else {
        println!("STAGE: {stage}");
    }
    if failed {
        FAILURE
    } else {
        OK
    }
}

/// One test harness run: started like dev-run, followed until it ends, then its verdict.
/// Exit 0 pass, 4 fail, 3 error (or no verdict).
fn run_harness(
    app: &mut App,
    repo: &str,
    scenario: Option<String>,
    minutes: Option<u32>,
    json: bool,
    private: &[String],
) -> i32 {
    let snap = wait_snapshot(app, false);
    let Some(project) = find_project(&snap, repo) else {
        return fail(REFUSED, &format!("no project {repo} in the list"), json);
    };
    let repo = project["repo"].as_str().unwrap_or(repo).to_string();
    if snap["notice_accepted"] != true {
        return fail(
            REFUSED,
            "The legal notice was not accepted yet. Open ROME VI once and accept it.",
            json,
        );
    }
    if let Err(reason) = job_precheck(JobKind::DevRun, project, &[]) {
        return fail(REFUSED, &reason, json);
    }
    if app.job_running().0 {
        return fail(REFUSED, "Wait for the current job to finish.", json);
    }
    let started = app.act(Action::Developer(DeveloperAction::HarnessRun {
        repo: repo.clone(),
        scenario: scenario.unwrap_or_else(|| "boot".into()),
        minutes,
    }));
    if let Err(error) = started {
        return fail(REFUSED, &crate::fix::report::scrub(&error, private), json);
    }
    let mut from = 0;
    let mut log = Vec::new();
    loop {
        let _ = app.snapshot();
        let state = app.project_job_state(&repo);
        let view = app.log_from(from);
        from = view.from + view.lines.len();
        for line in view.lines {
            let line = crate::fix::report::scrub(&line, private);
            if !json {
                println!("{line}");
            }
            log.push(line);
        }
        let _ = std::io::stdout().flush();
        if !matches!(state, Some((true, _, _))) {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = app.snapshot();
    let Some((verdict, file)) = app.harness_verdict() else {
        return fail(
            FAILURE,
            "The run ended without a verdict (see the log).",
            json,
        );
    };
    let code = match verdict.result {
        crate::dev::harness::Outcome::Pass => OK,
        crate::dev::harness::Outcome::Fail => VERDICT_FAIL,
        crate::dev::harness::Outcome::Error => FAILURE,
    };
    let file = file.map(|f| f.display().to_string());
    let mut lines = vec![format!(
        "VERDICT: {} ({}, {} s)",
        verdict.result.word().to_uppercase(),
        verdict.scenario,
        verdict.duration_s
    )];
    lines.extend(verdict.reasons.iter().map(|r| format!("  {r}")));
    if let Some(file) = &file {
        lines.push(format!("Verdict file: {file}"));
    }
    let keep = log.len().saturating_sub(200);
    out(
        json,
        json!({
            "ok": code == OK,
            "command": "harness",
            "repo": repo,
            "result": verdict.result.word(),
            "verdict": verdict,
            "file": file,
            "log": &log[keep..],
        }),
        lines,
        private,
    );
    code
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let s = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        assert!(change_allowed(&Value::Null, false)
            .unwrap_err()
            .contains("Developer mode is off"));
        assert!(change_allowed(&s(r#"{"developer_mode":true}"#), false)
            .unwrap_err()
            .contains("agent access is off"));
        assert!(
            change_allowed(&s(r#"{"developer_mode":true,"agent_access":true}"#), true)
                .unwrap_err()
                .contains("is running")
        );
        assert!(
            change_allowed(&s(r#"{"developer_mode":true,"agent_access":true}"#), false).is_ok()
        );
        // Agent access from before Developer mode existed counts as Developer mode.
        assert!(change_allowed(&s(r#"{"agent_access":true}"#), false).is_ok());
        assert!(change_allowed(&s(r#"{"agent_access":"yes"}"#), false).is_err());
    }

    #[test]
    fn job_prechecks() {
        let p = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        let fresh = p(r#"{"repo":"a/b","installed":false,"kind":"git","custom":false}"#);
        assert!(job_precheck(JobKind::Install, &fresh, &[]).is_err());
        assert!(job_precheck(JobKind::Install, &fresh, &["a/b".into()]).is_ok());
        assert!(job_precheck(JobKind::Update, &fresh, &["a/b".into()]).is_err());
        assert!(job_precheck(JobKind::Fix, &fresh, &[]).is_err());
        let zip = p(r#"{"repo":"a/z","installed":false,"kind":"zip","custom":false}"#);
        assert!(job_precheck(JobKind::Install, &zip, &[]).is_ok());
        // ROME VI's own channels are never asked about.
        let channel =
            p(r#"{"repo":"romevi://beta","installed":false,"kind":"git","custom":false}"#);
        assert!(job_precheck(JobKind::Install, &channel, &[]).is_ok());
        let built = p(r#"{"repo":"a/b","installed":true,"kind":"git","runnable":true}"#);
        assert!(job_precheck(JobKind::Install, &built, &[]).is_err());
        assert!(job_precheck(JobKind::Update, &built, &[]).is_ok());
        assert!(job_precheck(JobKind::Play, &built, &[]).is_ok());
        let idle = p(r#"{"repo":"a/b","installed":true,"kind":"git","runnable":false}"#);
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
}
