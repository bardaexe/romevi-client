// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Developer mode's agent runner (Settings › Developer › Agent runner). The player picks an agent
//! on the PATH (Claude Code, Codex CLI or Gemini CLI) and describes a problem with a project; the
//! launcher runs that agent without a terminal, in the project's clone, with ROME VI's MCP
//! server (the agent kit's `romevi-mcp.mjs`) connected, and shows what it does.
//!
//! Every changing tool waits for the player: the MCP server gets `ROMEVI_APPROVALS`, a folder
//! of this run, and writes `<id>.request.json` there instead of running; the launcher shows the
//! request with Approve and Deny and writes `<id>.response.json`. One run at a time, on its own
//! threads. The agent's output is parsed into a few kinds of events, the newest [`KEEP`] kept in
//! memory, and the whole stream is kept, scrubbed, in `logs/agent-runs/<slug>-<stamp>.jsonl`.
//!
//! - [`parse`]: reading an agent's output.
//! - [`plan`]: setting up a run.
//! - [`view`]: what the window shows.

pub(crate) mod parse;
pub(crate) mod plan;
pub(crate) mod view;

pub(crate) use parse::*;
pub(crate) use plan::*;
pub(crate) use view::*;

use crate::core::notify::Ctx;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// The longest request id the MCP server makes, in bytes.
const REQUEST_ID_MAX_LEN: usize = 64;
/// The most characters of a request's summary kept.
const SUMMARY_MAX: usize = 1_000;
/// How often the run's approval folder is looked at.
const APPROVALS_POLL: Duration = Duration::from_millis(400);
/// How many of the agent's last error lines a run keeps.
const STDERR_TAIL_LINES: usize = 15;
/// The most characters of one kept error line.
const STDERR_LINE_MAX: usize = 500;

/// An agent the runner can start.
pub(crate) struct Agent {
    /// The same id as the agent's entry in Settings › Developer › Tools (dev_tools.rs).
    pub(crate) id: &'static str,
    /// The product's own name.
    pub(crate) name: &'static str,
    program: &'static str,
}

pub(crate) const AGENTS: [Agent; 3] = [
    Agent {
        id: "claude",
        name: "Claude Code",
        program: "claude",
    },
    Agent {
        id: "codex",
        name: "Codex CLI",
        program: "codex",
    },
    Agent {
        id: "gemini",
        name: "Gemini CLI",
        program: "gemini",
    },
];

/// Events kept in memory for the window; the transcript file has them all.
const KEEP: usize = 300;
/// The longest text, tool arguments and tool result an event keeps (characters).
const TEXT_MAX: usize = 20_000;
const ARGS_MAX: usize = 2_000;
const RESULT_MAX: usize = 4_000;
const DETAIL_MAX: usize = 24_000;
/// How long the MCP server may take over one tool: an approval waits up to 10 minutes, and Fix
/// rebuilds the project after it.
const TOOL_TIMEOUT_SECS: u64 = 3_600;

/// The agents on the PATH, in the order of [`AGENTS`].
pub(crate) fn installed() -> Vec<&'static Agent> {
    let found = crate::dev::kit::found_any(AGENTS.iter().map(|a| a.program));
    AGENTS
        .iter()
        .filter(|a| found.iter().any(|f| f == a.program))
        .collect()
}

/// The agent the runner uses: the player's choice when it is installed, else the first one there.
pub(crate) fn chosen(saved: Option<&str>) -> Option<&'static Agent> {
    let there = installed();
    saved
        .and_then(|id| there.iter().copied().find(|a| a.id == id))
        .or_else(|| there.first().copied())
}

/// What the agent did, as the window shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Event {
    /// The agent's own words.
    Text {
        text: String,
    },
    /// A tool it called, with its arguments as compact JSON (or a command line).
    Tool {
        name: String,
        args: String,
    },
    /// What a tool answered.
    Result {
        text: String,
        error: bool,
    },
    /// A changing tool waits for the player (the MCP server's request).
    Approval {
        id: String,
        tool: String,
        args: String,
        summary: String,
        detail: Option<String>,
    },
    /// The player's answer, or `approved: false` with a note when the request lapsed.
    Answer {
        id: String,
        approved: bool,
        note: Option<String>,
    },
    Error {
        text: String,
    },
    /// The agent's process ended.
    Done {
        code: Option<i32>,
        stopped: bool,
    },
}

/// One parsed line: an event, or a piece of streamed text to join with the next pieces.
#[derive(Debug, PartialEq)]
pub(crate) enum Step {
    Event(Event),
    Delta(String),
}

struct Run {
    id: String,
    repo: String,
    agent: &'static str,
    events: Vec<Event>,
    omitted: usize,
    running: bool,
    stopped: bool,
    pid: Option<u32>,
    approvals: PathBuf,
    /// Requests already shown, and those still waiting for the player.
    seen: HashSet<String>,
    pending: Vec<String>,
    /// Streamed text not yet shown (Gemini sends its words in pieces).
    partial: String,
    stderr_tail: VecDeque<String>,
    transcript: Option<std::fs::File>,
    private: Vec<String>,
    ctx: Ctx,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);

/// The player turned on "Approve every step automatically", and agent access and Developer mode
/// are on: the watcher answers each request itself. Set by the launcher (Saved::agent_gates_changed).
static AUTO_APPROVE: AtomicBool = AtomicBool::new(false);

/// Whether the runner approves requests on its own: only with every gate on.
pub(crate) fn auto_approves(auto_on: bool, developer: bool, agent_access: bool) -> bool {
    auto_on && developer && agent_access
}

pub(crate) fn set_auto_approve(on: bool) {
    AUTO_APPROVE.store(on, Ordering::Relaxed);
}

/// The note an automatic yes carries, in the response file and in the stream.
const AUTO_NOTE: &str = "auto";

impl Run {
    fn push(&mut self, step: Step) {
        match step {
            Step::Delta(piece) => {
                self.partial.push_str(&piece);
                // Whole lines go out as they come; the rest waits for more.
                if let Some(end) = self.partial.rfind('\n') {
                    let text: String = self.partial.drain(..=end).collect();
                    self.add(Event::Text {
                        text: text.trim_end().to_string(),
                    });
                }
            }
            Step::Event(event) => {
                self.flush_partial();
                self.add(event);
            }
        }
    }

    fn flush_partial(&mut self) {
        if !self.partial.trim().is_empty() {
            let text = std::mem::take(&mut self.partial);
            self.add(Event::Text {
                text: text.trim_end().to_string(),
            });
        }
        self.partial.clear();
    }

    fn add(&mut self, event: Event) {
        if matches!(&event, Event::Text { text } if text.trim().is_empty()) {
            return;
        }
        self.events.push(event);
        if self.events.len() > KEEP {
            let extra = self.events.len() - KEEP;
            self.events.drain(..extra);
            self.omitted += extra;
        }
        self.ctx.request_repaint();
    }

    fn record(&mut self, line: &Value) {
        if let Some(file) = self.transcript.as_mut() {
            let _ = writeln!(file, "{line}");
        }
    }
}

/// Runs `f` on the run `id` if it is still the current one.
fn with_run<T>(id: &str, change: impl FnOnce(&mut Run) -> T) -> Option<T> {
    RUN.lock()
        .unwrap()
        .as_mut()
        .filter(|r| r.id == id)
        .map(change)
}

pub(crate) fn running() -> bool {
    RUN.lock().unwrap().as_ref().is_some_and(|r| r.running)
}

/// What a run needs from the launcher.
pub(crate) struct Start<'a> {
    pub(crate) agent: Option<&'a str>,
    pub(crate) repo: &'a str,
    pub(crate) prompt: &'a str,
    pub(crate) workspace: &'a Path,
    /// The project's clone, `<workspace>/repos/<slug>`: the agent's working folder.
    pub(crate) clone: PathBuf,
    pub(crate) slug: String,
    /// What to scrub from the transcript and the events (crate::fix::report::private_text).
    pub(crate) private: Vec<String>,
    pub(crate) ctx: Ctx,
}

/// Starts a run on its own threads. Refuses while one runs.
pub(crate) fn start(request: Start) -> Result<(), String> {
    if running() {
        return Err(msg_str!("An agent is already running. Stop it first.").into());
    }
    let agent = chosen(request.agent).ok_or(msg_str!(
        "No agent is installed. Install Claude Code, Codex CLI or Gemini CLI in Developer tools."
    ))?;
    let prompt = request.prompt.trim();
    if prompt.is_empty() {
        return Err(msg_str!("Describe the problem first.").into());
    }
    if !request.clone.join(".git").exists() {
        return Err(msg_str!("Install the project first: the agent works in its clone.").into());
    }
    let program = which(agent.program).ok_or(msg_str!(
        "No agent is installed. Install Claude Code, Codex CLI or Gemini CLI in Developer tools."
    ))?;
    let kit = crate::dev::kit::write(request.workspace)?;
    let id = run_id();
    let approvals = kit.join("approvals").join(&id);
    // Outside the workspace: the agent tool writes patches only there (never beside the saves).
    let scratch = std::env::temp_dir().join(format!("romevi-agent-{id}"));
    let patches = scratch.join("patches");
    for dir in [&approvals, &patches] {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let paths = Paths {
        mcp: kit.join("romevi-mcp.mjs"),
        approvals: approvals.clone(),
        scratch: scratch.clone(),
        clone: request.clone.clone(),
    };
    let system = system_prompt(request.repo, &request.clone, &patches, agent.id);
    let plan = plan(agent.id, &paths, &system, prompt);
    for (path, text) in &plan.files {
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }

    let logs = request.workspace.join("logs").join("agent-runs");
    let _ = std::fs::create_dir_all(&logs);
    let stamp = crate::job::log::history_stamp(SystemTime::now());
    let transcript = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs.join(format!("{}-{stamp}.jsonl", request.slug)))
        .ok();

    let mut command = Command::new(&program);
    command
        .args(&plan.args)
        .current_dir(&request.clone)
        .env("ROMEVI_APPROVALS", &approvals)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in &plan.env {
        command.env(key, value);
    }
    crate::platform::own_process_group(&mut command);
    let mut child = command.spawn().map_err(|error| {
        let name = agent.name;
        msg!("Could not start {name}: {e}", e = error)
    })?;

    let mut run = Run {
        id: id.clone(),
        repo: request.repo.to_string(),
        agent: agent.id,
        events: Vec::new(),
        omitted: 0,
        running: true,
        stopped: false,
        pid: Some(child.id()),
        approvals: approvals.clone(),
        seen: HashSet::new(),
        pending: Vec::new(),
        partial: String::new(),
        stderr_tail: VecDeque::new(),
        transcript,
        private: request.private.clone(),
        ctx: request.ctx.clone(),
    };
    run.record(&json!({
        "type": "romevi.start",
        "agent": agent.id,
        "repo": request.repo,
        "prompt": crate::fix::report::scrub(prompt, &request.private),
    }));
    *RUN.lock().unwrap() = Some(run);
    request.ctx.request_repaint();

    // The prompt goes in on stdin, never on the command line (a .cmd shim would read it).
    if let Some(mut stdin) = child.stdin.take() {
        let text = plan.stdin;
        std::thread::spawn(move || {
            let _ = stdin.write_all(text.as_bytes());
        });
    }
    let out = child.stdout.take().map(|stdout| {
        let (id, kind) = (id.clone(), agent.id);
        std::thread::spawn(move || read_stdout(&id, kind, stdout))
    });
    let err = child.stderr.take().map(|stderr| {
        let id = id.clone();
        std::thread::spawn(move || read_stderr(&id, stderr))
    });
    {
        let id = id.clone();
        std::thread::spawn(move || watch_approvals(&id));
    }
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|status| status.code());
        for reader in [out, err].into_iter().flatten() {
            let _ = reader.join();
        }
        with_run(&id, |run| {
            run.flush_partial();
            run.running = false;
            run.pid = None;
            // A request nobody answered lapses with the agent.
            for pending in std::mem::take(&mut run.pending) {
                run.add(Event::Answer {
                    id: pending,
                    approved: false,
                    note: Some("ended".into()),
                });
            }
            if code != Some(0) && !run.stopped && !run.stderr_tail.is_empty() {
                let text = run
                    .stderr_tail
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n");
                run.add(Event::Error { text });
            }
            let stopped = run.stopped;
            run.add(Event::Done { code, stopped });
            run.record(&json!({ "type": "romevi.done", "code": code, "stopped": stopped }));
            run.transcript = None;
            let _ = std::fs::remove_dir_all(&run.approvals);
        });
    });
    Ok(())
}

/// Stops the run: the agent and every program it started.
pub(crate) fn stop() -> Result<(), String> {
    let mut guard = RUN.lock().unwrap();
    let Some(run) = guard.as_mut().filter(|r| r.running) else {
        return Ok(());
    };
    run.stopped = true;
    if let Some(pid) = run.pid {
        crate::platform::stop_tree(pid);
    }
    run.ctx.request_repaint();
    Ok(())
}

/// The player's answer to a request: written where the MCP server waits for it.
pub(crate) fn answer(id: &str, approved: bool) -> Result<(), String> {
    let mut guard = RUN.lock().unwrap();
    let run = guard
        .as_mut()
        .filter(|r| r.pending.iter().any(|p| p == id))
        .ok_or(msg_str!("That request is no longer waiting."))?;
    let note = (!approved).then(|| "the player denied it".to_string());
    write_response(&run.approvals, id, approved, note.as_deref())?;
    run.pending.retain(|p| p != id);
    run.add(Event::Answer {
        id: id.to_string(),
        approved,
        note,
    });
    run.record(&json!({ "type": "romevi.answer", "id": id, "approved": approved }));
    Ok(())
}

/// `<dir>/<id>.response.json`, written beside it first so the MCP server never reads half of it.
fn write_response(dir: &Path, id: &str, approved: bool, note: Option<&str>) -> Result<(), String> {
    if !valid_id(id) {
        return Err("bad request id".into());
    }
    let body = json!({ "approved": approved, "note": note.unwrap_or("") }).to_string();
    let path = dir.join(format!("{id}.response.json"));
    let temp = dir.join(format!("{id}.response.json.tmp"));
    std::fs::write(&temp, body).map_err(|e| format!("{}: {e}", temp.display()))?;
    std::fs::rename(&temp, &path).map_err(|e| format!("{}: {e}", path.display()))
}

/// A request id as the MCP server makes them: letters, digits and dashes.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= REQUEST_ID_MAX_LEN
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A request read from `<dir>/<id>.request.json`, as an event.
fn read_request(dir: &Path, id: &str) -> Option<Event> {
    let text = std::fs::read_to_string(dir.join(format!("{id}.request.json"))).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let tool = value["tool"].as_str()?.to_string();
    Some(Event::Approval {
        id: id.to_string(),
        tool,
        args: compact(&value["args"], ARGS_MAX),
        summary: cap(value["summary"].as_str().unwrap_or_default(), SUMMARY_MAX),
        detail: value["detail"].as_str().map(|d| cap(d, DETAIL_MAX)),
    })
}

/// The ids of the requests in `dir`.
fn request_ids(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|name| name.strip_suffix(".request.json").map(str::to_string))
        .filter(|id| valid_id(id))
        .collect();
    ids.sort();
    ids
}

/// Looks at the run's approval folder until the run ends: new requests become events, and a
/// request the MCP server took back (its 10 minutes ran out) lapses.
fn watch_approvals(id: &str) {
    loop {
        std::thread::sleep(APPROVALS_POLL);
        let Some(dir) = with_run(id, |r| r.running.then(|| r.approvals.clone())).flatten() else {
            return;
        };
        let there = request_ids(&dir);
        with_run(id, |run| {
            for request in &there {
                if run.seen.contains(request) {
                    continue;
                }
                // Unreadable now (still being written): looked at again next time.
                let Some(mut event) = read_request(&dir, request) else {
                    continue;
                };
                if let Event::Approval {
                    summary, detail, ..
                } = &mut event
                {
                    *summary = crate::fix::report::scrub(summary, &run.private);
                    if let Some(detail) = detail {
                        *detail = crate::fix::report::scrub(detail, &run.private);
                    }
                }
                run.seen.insert(request.clone());
                let line = serde_json::to_value(&event).unwrap_or_default();
                run.record(&json!({ "type": "romevi.request", "request": line }));
                run.flush_partial();
                run.add(event);
                let auto = AUTO_APPROVE.load(Ordering::Relaxed)
                    && write_response(&dir, request, true, Some(AUTO_NOTE)).is_ok();
                if auto {
                    run.record(&json!({ "type": "romevi.answer", "id": request, "approved": true, "note": AUTO_NOTE }));
                    run.add(Event::Answer {
                        id: request.clone(),
                        approved: true,
                        note: Some(AUTO_NOTE.into()),
                    });
                } else {
                    run.pending.push(request.clone());
                }
            }
            let lapsed: Vec<String> = run
                .pending
                .iter()
                .filter(|p| !there.contains(p))
                .cloned()
                .collect();
            for request in lapsed {
                run.pending.retain(|p| *p != request);
                run.add(Event::Answer {
                    id: request,
                    approved: false,
                    note: Some("no answer in time".into()),
                });
            }
        });
    }
}

fn read_stdout(id: &str, agent: &'static str, stdout: impl Read) {
    for line in lines(stdout) {
        let Some(private) = with_run(id, |r| r.private.clone()) else {
            return;
        };
        let parsed = serde_json::from_str::<Value>(&line).ok().map(|mut value| {
            scrub_value(&mut value, &private);
            value
        });
        let steps = match &parsed {
            Some(value) => parse(agent, value),
            None => vec![Step::Event(Event::Text {
                text: cap(&crate::fix::report::scrub(&line, &private), TEXT_MAX),
            })],
        };
        let record = parsed.unwrap_or_else(
            || json!({ "type": "romevi.stdout", "line": crate::fix::report::scrub(&line, &private) }),
        );
        with_run(id, |run| {
            run.record(&record);
            for step in steps {
                run.push(step);
            }
        });
    }
}

fn read_stderr(id: &str, stderr: impl Read) {
    for line in lines(stderr) {
        with_run(id, |run| {
            let line = crate::fix::report::scrub(&line, &run.private);
            run.record(&json!({ "type": "romevi.stderr", "line": line }));
            if run.stderr_tail.len() == STDERR_TAIL_LINES {
                run.stderr_tail.pop_front();
            }
            run.stderr_tail.push_back(cap(&line, STDERR_LINE_MAX));
        });
    }
}

#[cfg(test)]
mod tests;
