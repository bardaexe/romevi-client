#!/usr/bin/env node
// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// ROME VI MCP server. Puts the agent tool (romevi-agent.mjs, beside this file) in front of any
// MCP client (Claude Code, Codex, Cursor, Gemini CLI, opencode) over stdio. Plain Node ESM, no
// dependencies: newline-delimited JSON-RPC 2.0, the MCP stdio transport.
//
// Register it (Settings > Developer copies these with the right path):
//   claude mcp add --transport stdio romevi -- node <kit>/romevi-mcp.mjs
//   codex mcp add romevi -- node <kit>/romevi-mcp.mjs
//   .cursor/mcp.json / .gemini/settings.json: {"mcpServers":{"romevi":{"command":"node","args":["<kit>/romevi-mcp.mjs"]}}}
//
// Every tool runs one agent-tool command with --json; the tool's own rules apply unchanged (agent
// access, redaction, no shell). The changing tools (fix, patch_apply, test) also need
// `confirm: true`, which becomes --yes: the client shows the player the call before it runs.
// stdout carries only the protocol; anything else goes to stderr.
//
// The launcher's agent runner (Settings > Developer > Agent runner) sets ROMEVI_APPROVALS to
// a folder. Then a changing tool never runs on the agent's word alone, confirm or not: it writes
// <folder>/<id>.request.json ({tool, args, summary, detail}), waits up to 10 minutes for the
// launcher to write <id>.response.json ({approved, note}) after the player chose Approve or Deny
// in the window, and runs only if approved. Without the variable nothing changes.

import { randomBytes } from "node:crypto";
import { spawn } from "node:child_process";
import { mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const AGENT = join(HERE, "romevi-agent.mjs");
const PROTOCOL = "2025-06-18";
const SERVER = { name: "romevi", version: "1.0.0" };
// The agent runner's approval folder, or "" outside the runner.
const APPROVALS = process.env.ROMEVI_APPROVALS ?? "";
// How long a request waits for the player. Only a shorter wait can be asked for (tests).
const APPROVAL_WAIT_MS = Math.min(Number(process.env.ROMEVI_APPROVAL_WAIT_MS) || 600_000, 600_000);
// How much of a patch (or the clone's status) a request shows the player.
const DETAIL_MAX = 24_000;

const repo = { type: "string", description: "The project: owner/name (as on GitHub) or its git URL" };
const confirm = {
  type: "boolean",
  description: "Must be true. The player has seen what this changes on their PC and agreed to it.",
};
const out = { type: "string", description: "A new file to write, outside the launcher's folder. Never overwritten." };

// name -> the agent command, its arguments from the input, and the schema.
const TOOLS = [
  {
    name: "status",
    description: "Launcher folders, Developer mode, agent access, tools, free space, and each project's clone and build. Start here.",
    properties: {},
    argv: () => ["status"],
  },
  {
    name: "doctor",
    description: "The developer tools on this PC (git, cargo, rustc, rustup, node, cmake, python, REA, agent CLIs) and their versions.",
    properties: {},
    argv: () => ["doctor"],
  },
  { name: "projects", description: "The projects saved in the launcher's settings.", properties: {}, argv: () => ["projects"] },
  {
    name: "log",
    description: "The last launcher job's output for a project (Install, Update, Play, Fix), or one kept log by name (see logs).",
    properties: { repo, entry: { type: "string", description: "A kept log's name from logs; omit for the last job" } },
    required: ["repo"],
    argv: (a) => ["log", a.repo, ...(a.entry ? ["--entry", a.entry] : [])],
  },
  {
    name: "logs",
    description: "The kept job logs of a project, newest first (Developer mode's log history).",
    properties: { repo },
    required: ["repo"],
    argv: (a) => ["logs", a.repo],
  },
  {
    name: "game_logs",
    description: "The game's own logs: VIctory's newest play-*.log and the project's crashes.log files (stack frames, last debug output).",
    properties: { repo, tail: { type: "integer", minimum: 1, maximum: 20000, description: "Lines from the end (default 400)" } },
    required: ["repo"],
    argv: (a) => ["game-logs", a.repo, ...(a.tail ? ["--tail", String(a.tail)] : [])],
  },
  {
    name: "patch_status",
    description: "git status and diff stat of the project's clone (repos/<slug>), and commits since the installed build.",
    properties: { repo },
    required: ["repo"],
    argv: (a) => ["patch-status", a.repo],
  },
  {
    name: "patch_export",
    description: "Write the clone's changes (against the built commit) to a new patch file.",
    properties: { repo, out },
    required: ["repo", "out"],
    argv: (a) => ["patch-export", a.repo, "--out", a.out],
  },
  {
    name: "report",
    description: "Write a Markdown debug report (build, local changes, last job log, game and crash logs) for an issue on the project's repo.",
    properties: { repo, out },
    required: ["repo", "out"],
    argv: (a) => ["report", a.repo, "--out", a.out],
  },
  {
    name: "patch_apply",
    description: "Apply a patch file to the project's clone (working tree only, never committed). Needs agent access and confirm. Show the player the patch first.",
    properties: { repo, file: { type: "string", description: "The patch file (from patch_export)" }, confirm },
    required: ["repo", "file", "confirm"],
    changes: true,
    argv: (a) => ["patch-apply", a.repo, a.file, "--yes"],
  },
  {
    name: "fix",
    description: "Run the launcher's Fix and verify on the project (rebuilds it). Needs agent access, confirm, and the launcher window closed.",
    properties: { repo, confirm },
    required: ["repo", "confirm"],
    changes: true,
    argv: (a) => ["fix", a.repo, "--yes"],
  },
  {
    name: "test",
    description: "Run the project's own cargo test --workspace (and clippy -D warnings) in a separate target folder. Needs agent access and confirm.",
    properties: { repo, clippy: { type: "boolean", description: "Run clippy with -D warnings first, as VIctory CIs do" }, confirm },
    required: ["repo", "confirm"],
    changes: true,
    argv: (a) => ["test", a.repo, "--yes", ...(a.clippy ? ["--clippy"] : [])],
  },
  {
    name: "deps",
    description: "What builds need on this PC (macOS: runner, bottles, D3DMetal, MoltenVK, Rosetta; Linux: Vulkan loader and drivers, glibc, WebKitGTK; Windows: D3D12, VC++ runtime), and the libraries the build's program links.",
    properties: { repo: { ...repo, description: "A project, to also check its program's libraries (optional)" } },
    argv: (a) => ["deps", ...(a.repo ? [a.repo] : [])],
  },
  {
    name: "dev_run",
    description: "Start the build once exactly as Play does (same program, arguments and environment, through the Mac runner if any). Its whole output goes to a log file and the command is saved as a script to rerun in a terminal. Needs agent access, confirm, and the launcher window closed. Waits until the program exits.",
    properties: { repo, confirm },
    required: ["repo", "confirm"],
    changes: true,
    argv: (a) => ["dev-run", a.repo, "--yes"],
  },
  {
    name: "runs",
    description: "The developer runs of a project (Run in console / dev_run): log and script names, newest first.",
    properties: { repo },
    required: ["repo"],
    argv: (a) => ["runs", a.repo],
  },
  {
    name: "run_log",
    description: "A developer run's output and its exact command (program, arguments, environment, folder). The newest run unless entry is given.",
    properties: { repo, entry: { type: "string", description: "A run's log name from runs" }, tail: { type: "integer", minimum: 1, maximum: 20000, description: "Lines from the end (default 400)" } },
    required: ["repo"],
    argv: (a) => ["run-log", a.repo, ...(a.entry ? ["--entry", a.entry] : []), ...(a.tail ? ["--tail", String(a.tail)] : [])],
  },
  {
    name: "harness_run",
    description:
      "Run an installed build headless under a test harness scenario (boot by default; see harness_list) and return its verdict: pass, fail or error, with reasons, exit code, markers hit, peak memory, frame rate, new crashes.log lines and the build's commit. A fail verdict is a result, not a tool error. Use it after fix to check a change. Needs the test harness and agent access on, confirm, and the launcher window closed. Waits until the run ends.",
    properties: {
      repo,
      scenario: { type: "string", description: "A scenario name from harness_list (default boot)" },
      minutes: { type: "integer", minimum: 1, maximum: 1440, description: "Minutes to run instead of the scenario's timeout (for soak)" },
      confirm,
    },
    required: ["repo", "confirm"],
    changes: true,
    // 4 is a fail verdict: the run worked.
    okExits: [0, 4],
    argv: (a) => ["harness", a.repo, "--yes", ...(a.scenario ? ["--scenario", a.scenario] : []), ...(a.minutes ? ["--minutes", String(a.minutes)] : [])],
  },
  {
    name: "harness_list",
    description: "The test harness scenarios a project can run (built-in boot, smoke and soak, the project's .romevi/harness.json, and the workspace's harness/*.json), with their timeouts and markers. Needs the test harness on.",
    properties: { repo },
    required: ["repo"],
    argv: (a) => ["harness-list", a.repo],
  },
  {
    name: "harness_results",
    description: "The newest test harness verdicts of a project, newest first. Needs the test harness on.",
    properties: { repo, last: { type: "integer", minimum: 1, maximum: 50, description: "How many (default 10)" } },
    required: ["repo"],
    argv: (a) => ["harness-results", a.repo, ...(a.last ? ["--last", String(a.last)] : [])],
  },
];

function listTools() {
  return TOOLS.map((t) => ({
    name: t.name,
    description: t.description,
    // In the agent runner the player approves in the launcher's window, so confirm is not asked for.
    inputSchema: { type: "object", properties: t.properties, required: (t.required ?? []).filter((k) => !(APPROVALS && k === "confirm")), additionalProperties: false },
    annotations: { readOnlyHint: !t.changes, destructiveHint: !!t.changes },
  }));
}

// Runs the agent tool with --json; resolves to { exit, stdout, stderr }.
function runAgent(argv) {
  return new Promise((done) => {
    const child = spawn(process.execPath, [AGENT, ...argv, "--json"], { windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
    let stdout = "";
    let stderr = "";
    child.stdout.setEncoding("utf8").on("data", (c) => (stdout += c));
    child.stderr.setEncoding("utf8").on("data", (c) => (stderr += c));
    child.on("error", (e) => done({ exit: 3, stdout, stderr: String(e.message) }));
    child.on("close", (exit) => done({ exit: exit ?? 3, stdout, stderr }));
  });
}

function checkInput(tool, input) {
  for (const key of tool.required ?? []) {
    if (APPROVALS && key === "confirm") continue;
    if (input[key] === undefined || input[key] === "") return `${key} is required`;
  }
  for (const [key, value] of Object.entries(input)) {
    const spec = tool.properties[key];
    if (!spec) return `unknown argument ${key}`;
    if (spec.type === "string" && typeof value !== "string") return `${key} must be a string`;
    if (spec.type === "boolean" && typeof value !== "boolean") return `${key} must be true or false`;
    if (spec.type === "integer" && !Number.isInteger(value)) return `${key} must be a whole number`;
    // Arguments are passed to the tool as arguments, never parsed as options.
    if (typeof value === "string" && value.startsWith("-")) return `${key} may not start with -`;
  }
  if (tool.changes && !APPROVALS && input.confirm !== true) {
    return "this changes files on the player's PC: show them what it does, then call again with confirm: true";
  }
  return null;
}

async function callTool(name, input = {}) {
  const tool = TOOLS.find((t) => t.name === name);
  if (!tool) return { content: [{ type: "text", text: `Unknown tool ${name}` }], isError: true };
  const problem = checkInput(tool, input);
  if (problem) return { content: [{ type: "text", text: problem }], isError: true };
  if (tool.changes && APPROVALS) {
    const answer = await askPlayer(tool, input);
    if (!answer.approved) {
      const why = answer.note ? ` (${answer.note})` : "";
      return {
        content: [{ type: "text", text: `The player did not approve ${tool.name} in the launcher${why}. Do not call it again the same way: say what you wanted to do and why, then stop or ask.` }],
        isError: true,
      };
    }
  }
  const { exit, stdout, stderr } = await runAgent(tool.argv(input));
  const ok = (tool.okExits ?? [0]).includes(exit);
  const text = ok ? stdout.trim() : [stderr.trim(), stdout.trim()].filter(Boolean).join("\n");
  return { content: [{ type: "text", text: text || `exit code ${exit}` }], isError: !ok };
}

// A request's one-line summary, as the player reads it in the launcher.
function summarize(tool, input) {
  switch (tool.name) {
    case "patch_apply":
      return `Apply the patch ${input.file} to ${input.repo}'s clone (working tree only, not committed).`;
    case "fix":
      return `Run Fix and verify on ${input.repo}: rebuild it from its clone as it is now.`;
    case "test":
      return `Run ${input.repo}'s own tests${input.clippy ? " and clippy" : ""} (cargo builds and runs the project's code).`;
    case "dev_run":
      return `Start ${input.repo} once the way Play does, with its output kept.`;
    default:
      return `Run ${tool.name} on ${input.repo ?? "the launcher"}.`;
  }
}

const cap = (text) => (text.length > DETAIL_MAX ? `${text.slice(0, DETAIL_MAX)}\n[cut: ${text.length - DETAIL_MAX} more characters]` : text);

// What the player should see before saying yes: the patch itself for patch_apply, and the clone's
// local changes before anything builds or runs it.
async function detailFor(tool, input) {
  if (tool.name === "patch_apply") {
    try {
      return cap(await readFile(input.file, "utf8"));
    } catch (error) {
      return `The patch file could not be read: ${error.code ?? error.message}`;
    }
  }
  if (input.repo) {
    const { exit, stdout, stderr } = await runAgent(["patch-status", input.repo]);
    return cap(exit === 0 ? stdout.trim() : stderr.trim());
  }
  return null;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// The agent runner's approval: request file, then the launcher's response file. Resolves to
// { approved, note }; no answer in time is a no. Both files are removed afterwards.
async function askPlayer(tool, input) {
  const id = `${Date.now().toString(36)}-${randomBytes(4).toString("hex")}`;
  const request = join(APPROVALS, `${id}.request.json`);
  const response = join(APPROVALS, `${id}.response.json`);
  const args = Object.fromEntries(Object.entries(input).filter(([k]) => k !== "confirm"));
  const body = { tool: tool.name, args, summary: summarize(tool, input), detail: await detailFor(tool, input) };
  try {
    await mkdir(APPROVALS, { recursive: true });
    // Written beside it, then renamed, so the launcher never reads half a request.
    await writeFile(`${request}.tmp`, JSON.stringify(body), { flag: "wx" });
    await rename(`${request}.tmp`, request);
  } catch (error) {
    return { approved: false, note: `the request could not be written: ${error.code ?? error.message}` };
  }
  const until = Date.now() + APPROVAL_WAIT_MS;
  try {
    while (Date.now() < until) {
      let text = null;
      try {
        text = await readFile(response, "utf8");
      } catch {
        // Not answered yet.
      }
      if (text !== null) {
        try {
          const answer = JSON.parse(text);
          return { approved: answer.approved === true, note: typeof answer.note === "string" ? answer.note : "" };
        } catch {
          return { approved: false, note: "the launcher's answer could not be read" };
        }
      }
      await sleep(400);
    }
    return { approved: false, note: "no answer within 10 minutes" };
  } finally {
    await rm(request, { force: true });
    await rm(response, { force: true });
  }
}

function send(message) {
  process.stdout.write(JSON.stringify(message) + "\n");
}

async function handle(message) {
  const { id, method, params } = message;
  const reply = (result) => id !== undefined && send({ jsonrpc: "2.0", id, result });
  const fail = (code, text) => id !== undefined && send({ jsonrpc: "2.0", id, error: { code, message: text } });
  switch (method) {
    case "initialize":
      return reply({
        protocolVersion: params?.protocolVersion ?? PROTOCOL,
        capabilities: { tools: { listChanged: false } },
        serverInfo: SERVER,
        instructions:
          "ROME VI's developer tools. Flow: status -> deps -> log/game_logs/run_log -> change code on a branch in repos/<slug> -> patch_export -> show the player -> patch_apply (confirm) -> fix (confirm) -> test (confirm) -> harness_run (confirm) to check the build runs -> report for the project's issue tracker. Changes run on the player's PC and are their responsibility.",
      });
    case "notifications/initialized":
    case "notifications/cancelled":
      return undefined;
    case "ping":
      return reply({});
    case "tools/list":
      return reply({ tools: listTools() });
    case "tools/call":
      try {
        return reply(await callTool(params?.name, params?.arguments ?? {}));
      } catch (error) {
        return reply({ content: [{ type: "text", text: String(error?.message ?? error) }], isError: true });
      }
    default:
      return fail(-32601, `Method not found: ${method}`);
  }
}

const lines = createInterface({ input: process.stdin });
lines.on("line", (line) => {
  if (!line.trim()) return;
  let message;
  try {
    message = JSON.parse(line);
  } catch {
    send({ jsonrpc: "2.0", id: null, error: { code: -32700, message: "Parse error" } });
    return;
  }
  void handle(message);
});
