// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How an agent run is set up: the agent's command, its MCP server, its tools and its prompt.

use crate::dev::agent_runner::TOOL_TIMEOUT_SECS;
use serde_json::json;
use serde_json::Value;
use std::path::Path;
use std::path::PathBuf;
use std::time::SystemTime;

/// Milliseconds in a second: the agents take their tool timeout in milliseconds.
const MS_PER_SEC: u64 = 1000;
/// The digits of a run id's time, in base 36.
const BASE36_DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
/// Where a run's files are.
pub(crate) struct Paths {
    /// The agent kit's MCP server.
    pub(crate) mcp: PathBuf,
    pub(crate) approvals: PathBuf,
    /// The run's own folder outside the workspace (configs, the prompt, patches).
    pub(crate) scratch: PathBuf,
    pub(crate) clone: PathBuf,
}

/// How an agent is started: its arguments, its environment, the files it reads and its stdin.
pub(crate) struct Plan {
    pub(crate) args: Vec<String>,
    pub(crate) env: Vec<(String, String)>,
    pub(crate) files: Vec<(PathBuf, String)>,
    pub(crate) stdin: String,
}

/// The MCP server's entry, as Claude Code and Gemini CLI read it.
pub(crate) fn mcp_server(paths: &Paths) -> Value {
    json!({
        "command": "node",
        "args": [paths.mcp.display().to_string()],
        "env": { "ROMEVI_APPROVALS": paths.approvals.display().to_string() },
    })
}

/// The tools Claude Code may use without asking: ROME VI's, reading and editing files in the
/// clone, and Git commands that only look or make a branch. Anything else is refused in `-p`.
pub(crate) const CLAUDE_TOOLS: &str = "mcp__romevi__*,Read,Glob,Grep,Edit,Write,Bash(git status),Bash(git status *),Bash(git diff),Bash(git diff *),Bash(git log *),Bash(git show *),Bash(git branch),Bash(git switch *)";

pub(crate) fn plan(agent: &str, paths: &Paths, system: &str, prompt: &str) -> Plan {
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
                    (TOOL_TIMEOUT_SECS * MS_PER_SEC).to_string(),
                )],
                files: vec![
                    (
                        config,
                        json!({ "mcpServers": { "romevi": mcp_server(paths) } }).to_string(),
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
                    "mcp_servers.romevi.netmand=\"node\"".into(),
                    "-c".into(),
                    format!("mcp_servers.romevi.args=[{}]", quoted(&paths.mcp)),
                    "-c".into(),
                    format!(
                        "mcp_servers.romevi.env={{ROMEVI_APPROVALS={}}}",
                        quoted(&paths.approvals)
                    ),
                    "-c".into(),
                    format!("mcp_servers.romevi.tool_timeout_sec={TOOL_TIMEOUT_SECS}"),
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
            server["timeout"] = json!(TOOL_TIMEOUT_SECS * MS_PER_SEC);
            Plan {
                args: [
                    "-p",
                    "Do the task given on standard input.",
                    "--output-format",
                    "stream-json",
                    "--approval-mode",
                    "auto_edit",
                    "--allowed-mcp-server-names",
                    "romevi",
                ]
                .map(str::to_string)
                .to_vec(),
                env: vec![("GEMINI_CLI_SYSTEM_SETTINGS_PATH".into(), path(&settings))],
                files: vec![(
                    settings,
                    json!({ "mcpServers": { "romevi": server } }).to_string(),
                )],
                stdin: request,
            }
        }
    }
}

/// What the agent is told besides the player's words: the project, its clone, how approvals
/// work, the rules, and the skill (its text when Claude Code does not have it installed).
pub(crate) fn system_prompt(repo: &str, clone: &Path, patches: &Path, agent: &str) -> String {
    let skill = if agent == "claude" && crate::dev::kit::skill_installed() {
        "The `romevi` skill is installed: follow it.".to_string()
    } else {
        format!(
            "The `romevi` skill follows. Follow it.\n\n{}",
            crate::dev::kit::skill_text()
        )
    };
    format!(
        "# ROME VI agent runner\n\n\
You were started by the player from ROME VI's window, which shows them everything you do. \
Nobody can answer questions while you run: do the work, then end with a short summary for the \
player (what you found, what you changed, what is left for them).\n\n\
- Project: `{repo}` (pass it as `repo` to the tools).\n\
- Its Git clone, your working folder: `{clone}`.\n\
- Write patch files (patch_export and report's `out`) in `{patches}`.\n\n\
Use the `romevi` MCP tools for everything that touches the launcher or the build: status, \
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
pub(crate) fn run_id() -> String {
    let millis = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let mut rest = millis;
    let mut out = Vec::new();
    while rest > 0 {
        let base = BASE36_DIGITS.len() as u128;
        out.push(BASE36_DIGITS[(rest % base) as usize]);
        rest /= base;
    }
    out.reverse();
    format!("{}-{}", String::from_utf8_lossy(&out), std::process::id())
}

/// The program `name` on the PATH, with the system's program extensions on Windows (an npm
/// install is `claude.cmd`, which Command::new("claude") would not find).
pub(crate) fn which(name: &str) -> Option<PathBuf> {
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
