//! Developer mode's agent runner (Settings › Developer › Agent runner). The player picks an agent
//! on the PATH (Claude Code, Codex CLI or Gemini CLI) and describes a problem with a project; the
//! launcher runs that agent without a terminal, in the project's clone, with VILauncher's MCP
//! server (the agent kit's `vilauncher-mcp.mjs`) connected, and shows what it does.
//!
//! Every changing tool waits for the player: the MCP server gets `VILAUNCHER_APPROVALS`, a folder
//! of this run, and writes `<id>.request.json` there instead of running; the launcher shows the
//! request with Approve and Deny and writes `<id>.response.json`. One run at a time, on its own
//! threads. The agent's output is parsed into a few kinds of events, the newest [`KEEP`] kept in
//! memory, and the whole stream is kept, scrubbed, in `logs/agent-runs/<slug>-<stamp>.jsonl`.

use crate::notify::Ctx;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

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
    let found = crate::dev_kit::found_any(AGENTS.iter().map(|a| a.program));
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
enum Step {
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
fn with_run<T>(id: &str, f: impl FnOnce(&mut Run) -> T) -> Option<T> {
    RUN.lock().unwrap().as_mut().filter(|r| r.id == id).map(f)
}

/// The runner as Settings shows it.
#[derive(Serialize)]
pub(crate) struct RunnerView {
    on: bool,
    /// The agent a run uses (the choice when installed, else the first installed one).
    agent: Option<&'static str>,
    /// The agents on the PATH.
    agents: Vec<AgentView>,
    run: Option<RunView>,
    /// Every changing step is approved without asking.
    auto_approve: bool,
}

#[derive(Serialize)]
struct AgentView {
    id: &'static str,
    name: &'static str,
}

#[derive(Serialize)]
struct RunView {
    repo: String,
    agent: &'static str,
    running: bool,
    /// Every event so far, counting those dropped from memory: the window asks for the new ones.
    events: usize,
    /// Approval requests waiting for the player, by id.
    pending: Vec<String>,
}

/// The runner for Settings; `auto_approve` (every gate on) also goes to the watcher.
pub(crate) fn view(on: bool, saved_agent: Option<&str>, auto_approve: bool) -> RunnerView {
    set_auto_approve(auto_approve);
    let run = RUN.lock().unwrap();
    RunnerView {
        on,
        agent: chosen(saved_agent).map(|a| a.id),
        agents: installed()
            .into_iter()
            .map(|a| AgentView {
                id: a.id,
                name: a.name,
            })
            .collect(),
        auto_approve,
        run: run.as_ref().map(|r| RunView {
            repo: r.repo.clone(),
            agent: r.agent,
            running: r.running,
            events: r.omitted + r.events.len(),
            pending: r.pending.clone(),
        }),
    }
}

/// The run's events from number `from` on (those dropped from memory are skipped).
#[derive(Serialize)]
pub(crate) struct EventsView {
    from: usize,
    events: Vec<Event>,
    omitted: usize,
}

pub(crate) fn events_from(from: usize) -> EventsView {
    let run = RUN.lock().unwrap();
    let Some(r) = run.as_ref() else {
        return EventsView {
            from: 0,
            events: Vec::new(),
            omitted: 0,
        };
    };
    let start = from.max(r.omitted);
    EventsView {
        from: start,
        events: r.events.iter().skip(start - r.omitted).cloned().collect(),
        omitted: r.omitted,
    }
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
    /// What to scrub from the transcript and the events (report::private_text).
    pub(crate) private: Vec<String>,
    pub(crate) ctx: Ctx,
}

/// Starts a run on its own threads. Refuses while one runs.
pub(crate) fn start(s: Start) -> Result<(), String> {
    if running() {
        return Err(msg_str!("An agent is already running. Stop it first.").into());
    }
    let agent = chosen(s.agent).ok_or(msg_str!(
        "No agent is installed. Install Claude Code, Codex CLI or Gemini CLI in Developer tools."
    ))?;
    let prompt = s.prompt.trim();
    if prompt.is_empty() {
        return Err(msg_str!("Describe the problem first.").into());
    }
    if !s.clone.join(".git").exists() {
        return Err(msg_str!("Install the project first: the agent works in its clone.").into());
    }
    let program = which(agent.program).ok_or(msg_str!(
        "No agent is installed. Install Claude Code, Codex CLI or Gemini CLI in Developer tools."
    ))?;
    let kit = crate::dev_kit::write(s.workspace)?;
    let id = run_id();
    let approvals = kit.join("approvals").join(&id);
    // Outside the workspace: the agent tool writes patches only there (never beside the saves).
    let scratch = std::env::temp_dir().join(format!("vilauncher-agent-{id}"));
    let patches = scratch.join("patches");
    for dir in [&approvals, &patches] {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let paths = Paths {
        mcp: kit.join("vilauncher-mcp.mjs"),
        approvals: approvals.clone(),
        scratch: scratch.clone(),
        clone: s.clone.clone(),
    };
    let system = system_prompt(s.repo, &s.clone, &patches, agent.id);
    let plan = plan(agent.id, &paths, &system, prompt);
    for (path, text) in &plan.files {
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }

    let logs = s.workspace.join("logs").join("agent-runs");
    let _ = std::fs::create_dir_all(&logs);
    let stamp = crate::job_log::history_stamp(SystemTime::now());
    let transcript = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs.join(format!("{}-{stamp}.jsonl", s.slug)))
        .ok();

    let mut command = Command::new(&program);
    command
        .args(&plan.args)
        .current_dir(&s.clone)
        .env("VILAUNCHER_APPROVALS", &approvals)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in &plan.env {
        command.env(key, value);
    }
    crate::platform::own_process_group(&mut command);
    let mut child = command.spawn().map_err(|e| {
        let name = agent.name;
        msg!("Could not start {name}: {e}")
    })?;

    let mut run = Run {
        id: id.clone(),
        repo: s.repo.to_string(),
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
        private: s.private.clone(),
        ctx: s.ctx.clone(),
    };
    run.record(&json!({
        "type": "vilauncher.start",
        "agent": agent.id,
        "repo": s.repo,
        "prompt": crate::report::scrub(prompt, &s.private),
    }));
    *RUN.lock().unwrap() = Some(run);
    s.ctx.request_repaint();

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
        with_run(&id, |r| {
            r.flush_partial();
            r.running = false;
            r.pid = None;
            // A request nobody answered lapses with the agent.
            for pending in std::mem::take(&mut r.pending) {
                r.add(Event::Answer {
                    id: pending,
                    approved: false,
                    note: Some("ended".into()),
                });
            }
            if code != Some(0) && !r.stopped && !r.stderr_tail.is_empty() {
                let text = r.stderr_tail.iter().cloned().collect::<Vec<_>>().join("\n");
                r.add(Event::Error { text });
            }
            let stopped = r.stopped;
            r.add(Event::Done { code, stopped });
            r.record(&json!({ "type": "vilauncher.done", "code": code, "stopped": stopped }));
            r.transcript = None;
            let _ = std::fs::remove_dir_all(&r.approvals);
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
    run.record(&json!({ "type": "vilauncher.answer", "id": id, "approved": approved }));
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
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A request read from `<dir>/<id>.request.json`, as an event.
fn read_request(dir: &Path, id: &str) -> Option<Event> {
    let text = std::fs::read_to_string(dir.join(format!("{id}.request.json"))).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let tool = v["tool"].as_str()?.to_string();
    Some(Event::Approval {
        id: id.to_string(),
        tool,
        args: compact(&v["args"], ARGS_MAX),
        summary: cap(v["summary"].as_str().unwrap_or_default(), 1_000),
        detail: v["detail"].as_str().map(|d| cap(d, DETAIL_MAX)),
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
        std::thread::sleep(Duration::from_millis(400));
        let Some(dir) = with_run(id, |r| r.running.then(|| r.approvals.clone())).flatten() else {
            return;
        };
        let there = request_ids(&dir);
        with_run(id, |r| {
            for request in &there {
                if r.seen.contains(request) {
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
                    *summary = crate::report::scrub(summary, &r.private);
                    if let Some(detail) = detail {
                        *detail = crate::report::scrub(detail, &r.private);
                    }
                }
                r.seen.insert(request.clone());
                let line = serde_json::to_value(&event).unwrap_or_default();
                r.record(&json!({ "type": "vilauncher.request", "request": line }));
                r.flush_partial();
                r.add(event);
                let auto = AUTO_APPROVE.load(Ordering::Relaxed)
                    && write_response(&dir, request, true, Some(AUTO_NOTE)).is_ok();
                if auto {
                    r.record(&json!({ "type": "vilauncher.answer", "id": request, "approved": true, "note": AUTO_NOTE }));
                    r.add(Event::Answer {
                        id: request.clone(),
                        approved: true,
                        note: Some(AUTO_NOTE.into()),
                    });
                } else {
                    r.pending.push(request.clone());
                }
            }
            let lapsed: Vec<String> = r
                .pending
                .iter()
                .filter(|p| !there.contains(p))
                .cloned()
                .collect();
            for request in lapsed {
                r.pending.retain(|p| *p != request);
                r.add(Event::Answer {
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
        let parsed = serde_json::from_str::<Value>(&line).ok().map(|mut v| {
            scrub_value(&mut v, &private);
            v
        });
        let steps = match &parsed {
            Some(v) => parse(agent, v),
            None => vec![Step::Event(Event::Text {
                text: cap(&crate::report::scrub(&line, &private), TEXT_MAX),
            })],
        };
        let record = parsed.unwrap_or_else(
            || json!({ "type": "vilauncher.stdout", "line": crate::report::scrub(&line, &private) }),
        );
        with_run(id, |r| {
            r.record(&record);
            for step in steps {
                r.push(step);
            }
        });
    }
}

fn read_stderr(id: &str, stderr: impl Read) {
    for line in lines(stderr) {
        with_run(id, |r| {
            let line = crate::report::scrub(&line, &r.private);
            r.record(&json!({ "type": "vilauncher.stderr", "line": line }));
            if r.stderr_tail.len() == 15 {
                r.stderr_tail.pop_front();
            }
            r.stderr_tail.push_back(cap(&line, 500));
        });
    }
}

/// Lines of a stream, invalid UTF-8 replaced, without their line ends.
fn lines(stream: impl Read) -> impl Iterator<Item = String> {
    let mut reader = BufReader::new(stream);
    std::iter::from_fn(move || {
        let mut bytes = Vec::new();
        match reader.read_until(b'\n', &mut bytes) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(
                String::from_utf8_lossy(&bytes)
                    .trim_end_matches(['\r', '\n'])
                    .to_string(),
            ),
        }
    })
    .filter(|line| !line.trim().is_empty())
}

/// Every string in `v` scrubbed of the player's name and folders.
fn scrub_value(v: &mut Value, private: &[String]) {
    match v {
        Value::String(s) => *s = crate::report::scrub(s, private),
        Value::Array(items) => items.iter_mut().for_each(|i| scrub_value(i, private)),
        Value::Object(map) => map.values_mut().for_each(|i| scrub_value(i, private)),
        _ => {}
    }
}

fn cap(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_string(),
    }
}

/// A value as one short line: a string as it is, anything else as compact JSON.
fn compact(v: &Value, max: usize) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => cap(s, max),
        other => cap(&other.to_string(), max),
    }
}

/// One line of an agent's JSON stream as events.
fn parse(agent: &str, v: &Value) -> Vec<Step> {
    match agent {
        "claude" => parse_claude(v),
        "codex" => parse_codex(v),
        _ => parse_gemini(v),
    }
}

fn text(t: &str) -> Step {
    Step::Event(Event::Text {
        text: cap(t, TEXT_MAX),
    })
}

fn error(t: &str) -> Step {
    Step::Event(Event::Error {
        text: cap(t, RESULT_MAX),
    })
}

/// An MCP tool's name the same way for every agent: `vilauncher.status`.
fn tool_name(name: &str) -> String {
    match name
        .strip_prefix("mcp__")
        .and_then(|rest| rest.split_once("__"))
    {
        Some((server, tool)) => format!("{server}.{tool}"),
        None => name.to_string(),
    }
}

/// Claude Code's `--output-format stream-json`: assistant and user messages with content
/// blocks, and a closing `result`.
fn parse_claude(v: &Value) -> Vec<Step> {
    let blocks = || {
        v["message"]["content"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    match v["type"].as_str() {
        Some("assistant") => blocks()
            .iter()
            .filter_map(|b| match b["type"].as_str() {
                Some("text") => Some(text(b["text"].as_str().unwrap_or_default())),
                Some("tool_use") => Some(Step::Event(Event::Tool {
                    name: tool_name(b["name"].as_str().unwrap_or("tool")),
                    args: compact(&b["input"], ARGS_MAX),
                })),
                _ => None,
            })
            .collect(),
        Some("user") => blocks()
            .iter()
            .filter(|b| b["type"] == "tool_result")
            .map(|b| {
                let content = match &b["content"] {
                    Value::Array(parts) => parts
                        .iter()
                        .filter_map(|p| p["text"].as_str())
                        .collect::<Vec<_>>()
                        .join("\n"),
                    other => compact(other, usize::MAX),
                };
                Step::Event(Event::Result {
                    text: cap(&content, RESULT_MAX),
                    error: b["is_error"].as_bool().unwrap_or(false),
                })
            })
            .collect(),
        Some("result") if v["is_error"].as_bool() == Some(true) => {
            let why = v["result"]
                .as_str()
                .or(v["subtype"].as_str())
                .unwrap_or("failed");
            vec![error(why)]
        }
        _ => Vec::new(),
    }
}

/// Codex's `exec --json`: items (agent messages, MCP tool calls, commands, file changes) that
/// start and complete, and turn failures.
fn parse_codex(v: &Value) -> Vec<Step> {
    let item = &v["item"];
    match (v["type"].as_str(), item["type"].as_str()) {
        (Some("item.started"), Some("mcp_tool_call")) => vec![Step::Event(Event::Tool {
            name: format!(
                "{}.{}",
                item["server"].as_str().unwrap_or("mcp"),
                item["tool"].as_str().unwrap_or("tool")
            ),
            args: compact(&item["arguments"], ARGS_MAX),
        })],
        (Some("item.started"), Some("command_execution")) => vec![Step::Event(Event::Tool {
            name: "shell".into(),
            args: compact(&item["command"], ARGS_MAX),
        })],
        (Some("item.completed"), Some("agent_message")) => {
            vec![text(item["text"].as_str().unwrap_or_default())]
        }
        (Some("item.completed"), Some("mcp_tool_call")) => {
            let failed = item["status"] == "failed" || !item["error"].is_null();
            let content = if failed {
                item["error"]["message"]
                    .as_str()
                    .unwrap_or("failed")
                    .to_string()
            } else {
                item["result"]["content"]
                    .as_array()
                    .map(|parts| {
                        parts
                            .iter()
                            .filter_map(|p| p["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default()
            };
            vec![Step::Event(Event::Result {
                text: cap(&content, RESULT_MAX),
                error: failed,
            })]
        }
        (Some("item.completed"), Some("command_execution")) => vec![Step::Event(Event::Result {
            text: cap(
                item["aggregated_output"].as_str().unwrap_or_default(),
                RESULT_MAX,
            ),
            error: item["exit_code"].as_i64().is_some_and(|c| c != 0),
        })],
        (Some("item.completed"), Some("file_change")) => {
            let files: Vec<&str> = item["changes"]
                .as_array()
                .map(|c| c.iter().filter_map(|c| c["path"].as_str()).collect())
                .unwrap_or_default();
            vec![Step::Event(Event::Tool {
                name: "edit".into(),
                args: cap(&files.join(", "), ARGS_MAX),
            })]
        }
        (Some("item.completed"), Some("error")) => {
            vec![error(item["message"].as_str().unwrap_or("error"))]
        }
        (Some("turn.failed"), _) => vec![error(
            v["error"]["message"].as_str().unwrap_or("the turn failed"),
        )],
        (Some("error"), _) => vec![error(v["message"].as_str().unwrap_or("error"))],
        _ => Vec::new(),
    }
}

/// Gemini CLI's `--output-format stream-json`: assistant messages (in pieces when `delta`),
/// tool uses and results, errors and a closing `result`.
fn parse_gemini(v: &Value) -> Vec<Step> {
    match v["type"].as_str() {
        Some("message") if v["role"] == "assistant" => {
            let content = v["content"].as_str().unwrap_or_default();
            if v["delta"].as_bool() == Some(true) {
                vec![Step::Delta(content.to_string())]
            } else {
                vec![text(content)]
            }
        }
        Some("tool_use") => vec![Step::Event(Event::Tool {
            name: tool_name(v["tool_name"].as_str().unwrap_or("tool")),
            args: compact(&v["parameters"], ARGS_MAX),
        })],
        Some("tool_result") => {
            let ok = v["status"] == "success";
            let content = if ok {
                compact(&v["output"], RESULT_MAX)
            } else {
                v["error"]["message"]
                    .as_str()
                    .unwrap_or("failed")
                    .to_string()
            };
            vec![Step::Event(Event::Result {
                text: cap(&content, RESULT_MAX),
                error: !ok,
            })]
        }
        Some("error") => vec![error(v["message"].as_str().unwrap_or("error"))],
        Some("result") if v["status"] != "success" => vec![error(
            v["error"]["message"].as_str().unwrap_or("the run failed"),
        )],
        _ => Vec::new(),
    }
}

/// Where a run's files are.
struct Paths {
    /// The agent kit's MCP server.
    mcp: PathBuf,
    approvals: PathBuf,
    /// The run's own folder outside the workspace (configs, the prompt, patches).
    scratch: PathBuf,
    clone: PathBuf,
}

/// How an agent is started: its arguments, its environment, the files it reads and its stdin.
struct Plan {
    args: Vec<String>,
    env: Vec<(String, String)>,
    files: Vec<(PathBuf, String)>,
    stdin: String,
}

/// The MCP server's entry, as Claude Code and Gemini CLI read it.
fn mcp_server(paths: &Paths) -> Value {
    json!({
        "command": "node",
        "args": [paths.mcp.display().to_string()],
        "env": { "VILAUNCHER_APPROVALS": paths.approvals.display().to_string() },
    })
}

/// The tools Claude Code may use without asking: VILauncher's, reading and editing files in the
/// clone, and Git commands that only look or make a branch. Anything else is refused in `-p`.
const CLAUDE_TOOLS: &str = "mcp__vilauncher__*,Read,Glob,Grep,Edit,Write,Bash(git status),Bash(git status *),Bash(git diff),Bash(git diff *),Bash(git log *),Bash(git show *),Bash(git branch),Bash(git switch *)";

fn plan(agent: &str, paths: &Paths, system: &str, prompt: &str) -> Plan {
    let path = |p: &Path| p.display().to_string();
    let request = format!("{system}\n\n## The player's request\n\n{prompt}\n");
    match agent {
        "claude" => {
            let config = paths.scratch.join("mcp.json");
            let system_file = paths.scratch.join("system-prompt.md");
            Plan {
                args: [
                    "-p",
                    "--output-format",
                    "stream-json",
                    "--verbose",
                    "--mcp-config",
                    &path(&config),
                    "--strict-mcp-config",
                    "--append-system-prompt-file",
                    &path(&system_file),
                    "--permission-mode",
                    "acceptEdits",
                    "--allowedTools",
                    CLAUDE_TOOLS,
                ]
                .map(str::to_string)
                .to_vec(),
                env: vec![(
                    "MCP_TOOL_TIMEOUT".into(),
                    (TOOL_TIMEOUT_SECS * 1000).to_string(),
                )],
                files: vec![
                    (
                        config,
                        json!({ "mcpServers": { "vilauncher": mcp_server(paths) } }).to_string(),
                    ),
                    (system_file, system.to_string()),
                ],
                stdin: prompt.to_string(),
            }
        }
        "codex" => {
            // TOML values: a JSON string is a TOML basic string.
            let quoted = |p: &Path| Value::String(path(p)).to_string();
            Plan {
                args: vec![
                    "exec".into(),
                    "--json".into(),
                    "--color".into(),
                    "never".into(),
                    "-C".into(),
                    path(&paths.clone),
                    "-s".into(),
                    "workspace-write".into(),
                    "-c".into(),
                    "approval_policy=\"never\"".into(),
                    "-c".into(),
                    "mcp_servers.vilauncher.command=\"node\"".into(),
                    "-c".into(),
                    format!("mcp_servers.vilauncher.args=[{}]", quoted(&paths.mcp)),
                    "-c".into(),
                    format!(
                        "mcp_servers.vilauncher.env={{VILAUNCHER_APPROVALS={}}}",
                        quoted(&paths.approvals)
                    ),
                    "-c".into(),
                    format!("mcp_servers.vilauncher.tool_timeout_sec={TOOL_TIMEOUT_SECS}"),
                    "-".into(),
                ],
                env: Vec::new(),
                files: Vec::new(),
                stdin: request,
            }
        }
        _ => {
            let settings = paths.scratch.join("gemini-settings.json");
            let mut server = mcp_server(paths);
            // The launcher asks the player for every changing tool, so Gemini need not.
            server["trust"] = json!(true);
            server["timeout"] = json!(TOOL_TIMEOUT_SECS * 1000);
            Plan {
                args: [
                    "-p",
                    "Do the task given on standard input.",
                    "--output-format",
                    "stream-json",
                    "--approval-mode",
                    "auto_edit",
                    "--allowed-mcp-server-names",
                    "vilauncher",
                ]
                .map(str::to_string)
                .to_vec(),
                env: vec![("GEMINI_CLI_SYSTEM_SETTINGS_PATH".into(), path(&settings))],
                files: vec![(
                    settings,
                    json!({ "mcpServers": { "vilauncher": server } }).to_string(),
                )],
                stdin: request,
            }
        }
    }
}

/// What the agent is told besides the player's words: the project, its clone, how approvals
/// work, the rules, and the skill (its text when Claude Code does not have it installed).
fn system_prompt(repo: &str, clone: &Path, patches: &Path, agent: &str) -> String {
    let skill = if agent == "claude" && crate::dev_kit::skill_installed() {
        "The `vilauncher` skill is installed: follow it.".to_string()
    } else {
        format!(
            "The `vilauncher` skill follows. Follow it.\n\n{}",
            crate::dev_kit::skill_text()
        )
    };
    format!(
        "# VILauncher agent runner\n\n\
You were started by the player from VILauncher's window, which shows them everything you do. \
Nobody can answer questions while you run: do the work, then end with a short summary for the \
player (what you found, what you changed, what is left for them).\n\n\
- Project: `{repo}` (pass it as `repo` to the tools).\n\
- Its Git clone, your working folder: `{clone}`.\n\
- Write patch files (patch_export and report's `out`) in `{patches}`.\n\n\
Use the `vilauncher` MCP tools for everything that touches the launcher or the build: status, \
patch_status, log, game_logs, deps, run_log, patch_export, report, and the changing ones \
patch_apply, fix, test and dev_run. The changing tools wait while the player approves or denies \
them in the launcher's window (they see the patch, or the clone's changes, first); you do not \
pass `confirm`. A denial is final: do not call the same tool the same way again.\n\n\
Rules: never read or write the launcher's `data/` folder (saves); change code only on a branch \
in the clone (`git switch -c fix/<name>`); never commit, push or change Git config; keep \
changes small; leave the player's name and folders out of what you write.\n\n\
Workflow: status, patch_status, then the logs (log, run_log, game_logs, deps); change the code \
on a branch; patch_export to show the diff; fix to rebuild; test; then the summary.\n\n{skill}\n",
        clone = clone.display(),
        patches = patches.display(),
    )
}

/// A run's id: the time in milliseconds, in base 36, and the launcher's process id.
fn run_id() -> String {
    let millis = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let mut n = millis;
    let mut out = Vec::new();
    while n > 0 {
        out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    format!("{}-{}", String::from_utf8_lossy(&out), std::process::id())
}

/// The program `name` on the PATH, with the system's program extensions on Windows (an npm
/// install is `claude.cmd`, which Command::new("claude") would not find).
fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let extensions: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT".into())
            .split(';')
            .filter(|e| !e.is_empty())
            .map(|e| e.to_ascii_lowercase())
            .collect()
    } else {
        vec![String::new()]
    };
    std::env::split_paths(&path).find_map(|dir| {
        extensions
            .iter()
            .map(|ext| dir.join(format!("{name}{ext}")))
            .find(|p| p.is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    fn events(steps: Vec<Step>) -> Vec<Event> {
        steps
            .into_iter()
            .map(|s| match s {
                Step::Event(e) => e,
                Step::Delta(t) => Event::Text { text: t },
            })
            .collect()
    }

    #[test]
    fn claude_lines_become_events() {
        let v = line(
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Looking at the log."},{"type":"tool_use","id":"t1","name":"mcp__vilauncher__log","input":{"repo":"a/b"}}]}}"#,
        );
        assert_eq!(
            events(parse("claude", &v)),
            vec![
                Event::Text {
                    text: "Looking at the log.".into()
                },
                Event::Tool {
                    name: "vilauncher.log".into(),
                    args: r#"{"repo":"a/b"}"#.into()
                },
            ]
        );
        let v = line(
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"no log yet"}],"is_error":true}]}}"#,
        );
        assert_eq!(
            events(parse("claude", &v)),
            vec![Event::Result {
                text: "no log yet".into(),
                error: true
            }]
        );
        let v = line(r#"{"type":"result","subtype":"success","is_error":false,"result":"done"}"#);
        assert!(parse("claude", &v).is_empty());
        let v = line(r#"{"type":"result","subtype":"error_max_turns","is_error":true}"#);
        assert_eq!(
            events(parse("claude", &v)),
            vec![Event::Error {
                text: "error_max_turns".into()
            }]
        );
        assert!(parse("claude", &line(r#"{"type":"system","subtype":"init"}"#)).is_empty());
    }

    #[test]
    fn codex_lines_become_events() {
        let v = line(
            r#"{"type":"item.started","item":{"id":"i1","type":"mcp_tool_call","server":"vilauncher","tool":"status","arguments":{},"status":"in_progress"}}"#,
        );
        assert_eq!(
            events(parse("codex", &v)),
            vec![Event::Tool {
                name: "vilauncher.status".into(),
                args: "{}".into()
            }]
        );
        let v = line(
            r#"{"type":"item.completed","item":{"id":"i1","type":"mcp_tool_call","server":"vilauncher","tool":"status","status":"completed","error":null,"result":{"content":[{"type":"text","text":"ok"}]}}}"#,
        );
        assert_eq!(
            events(parse("codex", &v)),
            vec![Event::Result {
                text: "ok".into(),
                error: false
            }]
        );
        let v = line(
            r#"{"type":"item.completed","item":{"id":"i2","type":"command_execution","command":"git status","aggregated_output":"fatal","exit_code":128,"status":"failed"}}"#,
        );
        assert_eq!(
            events(parse("codex", &v)),
            vec![Event::Result {
                text: "fatal".into(),
                error: true
            }]
        );
        let v = line(
            r#"{"type":"item.completed","item":{"id":"i3","type":"agent_message","text":"All done."}}"#,
        );
        assert_eq!(
            events(parse("codex", &v)),
            vec![Event::Text {
                text: "All done.".into()
            }]
        );
        let v = line(r#"{"type":"turn.failed","error":{"message":"not logged in"}}"#);
        assert_eq!(
            events(parse("codex", &v)),
            vec![Event::Error {
                text: "not logged in".into()
            }]
        );
        assert!(parse("codex", &line(r#"{"type":"turn.started"}"#)).is_empty());
    }

    #[test]
    fn gemini_lines_become_events() {
        let v = line(r#"{"type":"message","role":"assistant","content":"Hel","delta":true}"#);
        assert_eq!(parse("gemini", &v), vec![Step::Delta("Hel".into())]);
        assert!(parse(
            "gemini",
            &line(r#"{"type":"message","role":"user","content":"x"}"#)
        )
        .is_empty());
        let v = line(
            r#"{"type":"tool_use","tool_name":"patch_status","tool_id":"t","parameters":{"repo":"a/b"}}"#,
        );
        assert_eq!(
            events(parse("gemini", &v)),
            vec![Event::Tool {
                name: "patch_status".into(),
                args: r#"{"repo":"a/b"}"#.into()
            }]
        );
        let v = line(
            r#"{"type":"tool_result","tool_id":"t","status":"error","error":{"type":"x","message":"denied"}}"#,
        );
        assert_eq!(
            events(parse("gemini", &v)),
            vec![Event::Result {
                text: "denied".into(),
                error: true
            }]
        );
        let v = line(r#"{"type":"result","status":"error","error":{"message":"quota"}}"#);
        assert_eq!(
            events(parse("gemini", &v)),
            vec![Event::Error {
                text: "quota".into()
            }]
        );
    }

    fn test_run(dir: &Path) -> Run {
        Run {
            id: "t".into(),
            repo: "a/b".into(),
            agent: "gemini",
            events: Vec::new(),
            omitted: 0,
            running: true,
            stopped: false,
            pid: None,
            approvals: dir.to_path_buf(),
            seen: HashSet::new(),
            pending: Vec::new(),
            partial: String::new(),
            stderr_tail: VecDeque::new(),
            transcript: None,
            private: Vec::new(),
            ctx: Ctx::new(|| {}),
        }
    }

    #[test]
    fn streamed_pieces_join_into_lines_and_old_events_drop() {
        let mut run = test_run(Path::new("."));
        run.push(Step::Delta("Hello ".into()));
        run.push(Step::Delta("world".into()));
        assert!(run.events.is_empty());
        run.push(Step::Delta("!\nNext".into()));
        assert_eq!(
            run.events,
            vec![Event::Text {
                text: "Hello world!".into()
            }]
        );
        run.push(Step::Event(Event::Error { text: "x".into() }));
        assert_eq!(
            run.events[1],
            Event::Text {
                text: "Next".into()
            }
        );
        for i in 0..KEEP + 5 {
            run.add(Event::Text {
                text: i.to_string(),
            });
        }
        assert_eq!(run.events.len(), KEEP);
        assert_eq!(run.omitted, 8);
    }

    #[test]
    fn approval_files_go_both_ways() {
        let dir = std::env::temp_dir().join(format!("vil-approvals-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // The MCP server's request.
        std::fs::write(
            dir.join("abc-12.request.json"),
            r#"{"tool":"patch_apply","args":{"repo":"a/b","file":"x.patch"},"summary":"Apply x.patch","detail":"diff --git a/f b/f"}"#,
        )
        .unwrap();
        std::fs::write(dir.join("..bad.request.json"), "{}").unwrap();
        std::fs::write(dir.join("half.request.json.tmp"), "{").unwrap();
        assert_eq!(request_ids(&dir), vec!["abc-12".to_string()]);
        assert_eq!(
            read_request(&dir, "abc-12"),
            Some(Event::Approval {
                id: "abc-12".into(),
                tool: "patch_apply".into(),
                args: r#"{"file":"x.patch","repo":"a/b"}"#.into(),
                summary: "Apply x.patch".into(),
                detail: Some("diff --git a/f b/f".into()),
            })
        );
        // The launcher's answer, where the server waits for it.
        write_response(&dir, "abc-12", false, Some("no")).unwrap();
        let answer: Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join("abc-12.response.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(answer, json!({ "approved": false, "note": "no" }));
        assert!(!dir.join("abc-12.response.json.tmp").exists());
        assert!(write_response(&dir, "../x", true, None).is_err());
        assert!(!valid_id("a/b") && !valid_id("") && valid_id("mx4mh2wz-0e824134"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn auto_approve_needs_every_gate() {
        assert!(auto_approves(true, true, true));
        assert!(!auto_approves(false, true, true));
        assert!(!auto_approves(true, false, true));
        assert!(!auto_approves(true, true, false));
    }

    #[test]
    fn each_agent_gets_the_mcp_server_and_the_prompt_on_stdin() {
        let paths = Paths {
            mcp: PathBuf::from("/kit/vilauncher-mcp.mjs"),
            approvals: PathBuf::from("/kit/approvals/r1"),
            scratch: PathBuf::from("/tmp/run"),
            clone: PathBuf::from("/ws/repos/a_b"),
        };
        let claude = plan("claude", &paths, "SYSTEM", "it crashes");
        assert!(claude
            .args
            .windows(2)
            .any(|w| w == ["--output-format", "stream-json"]));
        assert!(claude.args.contains(&"--verbose".to_string()));
        assert!(claude.args.contains(&"--strict-mcp-config".to_string()));
        assert!(claude
            .args
            .iter()
            .any(|a| a.starts_with("mcp__vilauncher__*")));
        assert_eq!(claude.stdin, "it crashes");
        let config: Value = serde_json::from_str(&claude.files[0].1).unwrap();
        assert_eq!(
            config["mcpServers"]["vilauncher"]["env"]["VILAUNCHER_APPROVALS"],
            paths.approvals.display().to_string()
        );
        assert_eq!(claude.files[1].1, "SYSTEM");

        let codex = plan("codex", &paths, "SYSTEM", "it crashes");
        assert_eq!(&codex.args[..2], ["exec", "--json"]);
        assert_eq!(codex.args.last().unwrap(), "-");
        assert!(codex
            .args
            .iter()
            .any(|a| a.starts_with("mcp_servers.vilauncher.env={VILAUNCHER_APPROVALS=")));
        assert!(codex.stdin.starts_with("SYSTEM") && codex.stdin.contains("it crashes"));

        let gemini = plan("gemini", &paths, "SYSTEM", "it crashes");
        assert!(gemini
            .args
            .windows(2)
            .any(|w| w == ["--output-format", "stream-json"]));
        assert_eq!(gemini.env[0].0, "GEMINI_CLI_SYSTEM_SETTINGS_PATH");
        let settings: Value = serde_json::from_str(&gemini.files[0].1).unwrap();
        assert_eq!(settings["mcpServers"]["vilauncher"]["trust"], true);
    }

    #[test]
    fn the_system_prompt_names_the_project_and_carries_the_skill() {
        let text = system_prompt(
            "owner/game",
            Path::new("/ws/repos/owner_game"),
            Path::new("/tmp/p"),
            "codex",
        );
        assert!(text.contains("`owner/game`"));
        assert!(text.contains("/ws/repos/owner_game"));
        assert!(text.contains("name: vilauncher"));
    }

    #[test]
    fn transcript_values_are_scrubbed() {
        let mut v = json!({ "a": ["C:\\Users\\Alice\\x", { "b": "c:/users/alice/y" }], "n": 3 });
        scrub_value(&mut v, &["C:\\Users\\Alice".to_string()]);
        assert_eq!(v["a"][0], "<private>\\x");
        assert_eq!(v["a"][1]["b"], "<private>/y");
    }
}
