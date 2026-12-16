// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The command line: the commands, their words and flags, and the old flags.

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
    pub(crate) fn word(self) -> &'static str {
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
    pub(crate) fn changes(&self) -> bool {
        matches!(
            self,
            Cmd::Job { .. } | Cmd::Set { .. } | Cmd::Harness { .. }
        )
    }

    /// Whether the command is the test harness's, which needs it on.
    pub(crate) fn harness(&self) -> bool {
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

pub(crate) const HELP: &str = "\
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
                let Some(lines) = args.get(i + 1).and_then(|word| word.parse::<usize>().ok())
                else {
                    return usage("--tail needs a number".into());
                };
                tail = Some(lines);
                i += 1;
            }
            "--scenario" => {
                let Some(name) = args.get(i + 1).filter(|word| !word.starts_with('-')) else {
                    return usage("--scenario needs a name".into());
                };
                scenario = Some(name.clone());
                i += 1;
            }
            "--minutes" | "--last" => {
                let Some(number) = args
                    .get(i + 1)
                    .and_then(|word| word.parse::<u32>().ok())
                    .filter(|number| *number > 0)
                else {
                    return usage(format!("{arg} needs a number"));
                };
                if arg == "--minutes" {
                    minutes = Some(number);
                } else {
                    last = Some(number as usize);
                }
                i += 1;
            }
            "--help" | "-h" => words.insert(0, "help"),
            option if option.starts_with("--") => return usage(format!("unknown option {option}")),
            word => words.push(word),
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
                    .map(|count| count.to_string())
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
                repo: rest.first().map(|repo| repo.to_string()),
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
    let at = |flag: &str| args.iter().position(|arg| arg == flag);
    let next = |at: usize| {
        args.get(at + 1)
            .filter(|arg| !arg.starts_with("--"))
            .cloned()
    };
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
