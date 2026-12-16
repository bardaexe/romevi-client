// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading an agent's output: one parser per agent (Claude, Codex, Gemini), each line capped and
//! scrubbed.

use crate::dev::agent_runner::Event;
use crate::dev::agent_runner::Step;
use crate::dev::agent_runner::ARGS_MAX;
use crate::dev::agent_runner::RESULT_MAX;
use crate::dev::agent_runner::TEXT_MAX;
use serde_json::Value;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
/// Lines of a stream, invalid UTF-8 replaced, without their line ends.
pub(crate) fn lines(stream: impl Read) -> impl Iterator<Item = String> {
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
pub(crate) fn scrub_value(value: &mut Value, private: &[String]) {
    match value {
        Value::String(text) => *text = crate::fix::report::scrub(text, private),
        Value::Array(items) => items.iter_mut().for_each(|i| scrub_value(i, private)),
        Value::Object(map) => map.values_mut().for_each(|i| scrub_value(i, private)),
        _ => {}
    }
}

pub(crate) fn cap(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_string(),
    }
}

/// A value as one short line: a string as it is, anything else as compact JSON.
pub(crate) fn compact(value: &Value, max: usize) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => cap(text, max),
        other => cap(&other.to_string(), max),
    }
}

/// One line of an agent's JSON stream as events.
pub(crate) fn parse(agent: &str, value: &Value) -> Vec<Step> {
    match agent {
        "claude" => parse_claude(value),
        "codex" => parse_codex(value),
        _ => parse_gemini(value),
    }
}

pub(crate) fn text(message: &str) -> Step {
    Step::Event(Event::Text {
        text: cap(message, TEXT_MAX),
    })
}

pub(crate) fn error(message: &str) -> Step {
    Step::Event(Event::Error {
        text: cap(message, RESULT_MAX),
    })
}

/// An MCP tool's name the same way for every agent: `romevi.status`.
pub(crate) fn tool_name(name: &str) -> String {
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
pub(crate) fn parse_claude(value: &Value) -> Vec<Step> {
    let blocks = || {
        value["message"]["content"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    match value["type"].as_str() {
        Some("assistant") => blocks()
            .iter()
            .filter_map(|block| match block["type"].as_str() {
                Some("text") => Some(text(block["text"].as_str().unwrap_or_default())),
                Some("tool_use") => Some(Step::Event(Event::Tool {
                    name: tool_name(block["name"].as_str().unwrap_or("tool")),
                    args: compact(&block["input"], ARGS_MAX),
                })),
                _ => None,
            })
            .collect(),
        Some("user") => blocks()
            .iter()
            .filter(|b| b["type"] == "tool_result")
            .map(|block| {
                let content = match &block["content"] {
                    Value::Array(parts) => parts
                        .iter()
                        .filter_map(|p| p["text"].as_str())
                        .collect::<Vec<_>>()
                        .join("\n"),
                    other => compact(other, usize::MAX),
                };
                Step::Event(Event::Result {
                    text: cap(&content, RESULT_MAX),
                    error: block["is_error"].as_bool().unwrap_or(false),
                })
            })
            .collect(),
        Some("result") if value["is_error"].as_bool() == Some(true) => {
            let why = value["result"]
                .as_str()
                .or(value["subtype"].as_str())
                .unwrap_or("failed");
            vec![error(why)]
        }
        _ => Vec::new(),
    }
}

/// Codex's `exec --json`: items (agent messages, MCP tool calls, commands, file changes) that
/// start and complete, and turn failures.
pub(crate) fn parse_codex(value: &Value) -> Vec<Step> {
    let item = &value["item"];
    match (value["type"].as_str(), item["type"].as_str()) {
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
            value["error"]["message"]
                .as_str()
                .unwrap_or("the turn failed"),
        )],
        (Some("error"), _) => vec![error(value["message"].as_str().unwrap_or("error"))],
        _ => Vec::new(),
    }
}

/// Gemini CLI's `--output-format stream-json`: assistant messages (in pieces when `delta`),
/// tool uses and results, errors and a closing `result`.
pub(crate) fn parse_gemini(value: &Value) -> Vec<Step> {
    match value["type"].as_str() {
        Some("message") if value["role"] == "assistant" => {
            let content = value["content"].as_str().unwrap_or_default();
            if value["delta"].as_bool() == Some(true) {
                vec![Step::Delta(content.to_string())]
            } else {
                vec![text(content)]
            }
        }
        Some("tool_use") => vec![Step::Event(Event::Tool {
            name: tool_name(value["tool_name"].as_str().unwrap_or("tool")),
            args: compact(&value["parameters"], ARGS_MAX),
        })],
        Some("tool_result") => {
            let ok = value["status"] == "success";
            let content = if ok {
                compact(&value["output"], RESULT_MAX)
            } else {
                value["error"]["message"]
                    .as_str()
                    .unwrap_or("failed")
                    .to_string()
            };
            vec![Step::Event(Event::Result {
                text: cap(&content, RESULT_MAX),
                error: !ok,
            })]
        }
        Some("error") => vec![error(value["message"].as_str().unwrap_or("error"))],
        Some("result") if value["status"] != "success" => vec![error(
            value["error"]["message"]
                .as_str()
                .unwrap_or("the run failed"),
        )],
        _ => Vec::new(),
    }
}
