// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The agent runner's tests.

use super::*;
use serde_json::json;
use serde_json::Value;

fn line(line_text: &str) -> Value {
    serde_json::from_str(line_text).unwrap()
}

fn events(steps: Vec<Step>) -> Vec<Event> {
    steps
        .into_iter()
        .map(|step| match step {
            Step::Event(event) => event,
            Step::Delta(text) => Event::Text { text },
        })
        .collect()
}

#[test]
fn claude_lines_become_events() {
    let value = line(
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Looking at the log."},{"type":"tool_use","id":"t1","name":"mcp__romevi__log","input":{"repo":"a/b"}}]}}"#,
    );
    assert_eq!(
        events(parse("claude", &value)),
        vec![
            Event::Text {
                text: "Looking at the log.".into()
            },
            Event::Tool {
                name: "romevi.log".into(),
                args: r#"{"repo":"a/b"}"#.into()
            },
        ]
    );
    let value = line(
        r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"no log yet"}],"is_error":true}]}}"#,
    );
    assert_eq!(
        events(parse("claude", &value)),
        vec![Event::Result {
            text: "no log yet".into(),
            error: true
        }]
    );
    let value = line(r#"{"type":"result","subtype":"success","is_error":false,"result":"done"}"#);
    assert!(parse("claude", &value).is_empty());
    let value = line(r#"{"type":"result","subtype":"error_max_turns","is_error":true}"#);
    assert_eq!(
        events(parse("claude", &value)),
        vec![Event::Error {
            text: "error_max_turns".into()
        }]
    );
    assert!(parse("claude", &line(r#"{"type":"system","subtype":"init"}"#)).is_empty());
}

#[test]
fn codex_lines_become_events() {
    let value = line(
        r#"{"type":"item.started","item":{"id":"i1","type":"mcp_tool_call","server":"romevi","tool":"status","arguments":{},"status":"in_progress"}}"#,
    );
    assert_eq!(
        events(parse("codex", &value)),
        vec![Event::Tool {
            name: "romevi.status".into(),
            args: "{}".into()
        }]
    );
    let value = line(
        r#"{"type":"item.completed","item":{"id":"i1","type":"mcp_tool_call","server":"romevi","tool":"status","status":"completed","error":null,"result":{"content":[{"type":"text","text":"ok"}]}}}"#,
    );
    assert_eq!(
        events(parse("codex", &value)),
        vec![Event::Result {
            text: "ok".into(),
            error: false
        }]
    );
    let value = line(
        r#"{"type":"item.completed","item":{"id":"i2","type":"command_execution","command":"git status","aggregated_output":"fatal","exit_code":128,"status":"failed"}}"#,
    );
    assert_eq!(
        events(parse("codex", &value)),
        vec![Event::Result {
            text: "fatal".into(),
            error: true
        }]
    );
    let value = line(
        r#"{"type":"item.completed","item":{"id":"i3","type":"agent_message","text":"All done."}}"#,
    );
    assert_eq!(
        events(parse("codex", &value)),
        vec![Event::Text {
            text: "All done.".into()
        }]
    );
    let value = line(r#"{"type":"turn.failed","error":{"message":"not logged in"}}"#);
    assert_eq!(
        events(parse("codex", &value)),
        vec![Event::Error {
            text: "not logged in".into()
        }]
    );
    assert!(parse("codex", &line(r#"{"type":"turn.started"}"#)).is_empty());
}

#[test]
fn gemini_lines_become_events() {
    let value = line(r#"{"type":"message","role":"assistant","content":"Hel","delta":true}"#);
    assert_eq!(parse("gemini", &value), vec![Step::Delta("Hel".into())]);
    assert!(parse(
        "gemini",
        &line(r#"{"type":"message","role":"user","content":"x"}"#)
    )
    .is_empty());
    let value = line(
        r#"{"type":"tool_use","tool_name":"patch_status","tool_id":"t","parameters":{"repo":"a/b"}}"#,
    );
    assert_eq!(
        events(parse("gemini", &value)),
        vec![Event::Tool {
            name: "patch_status".into(),
            args: r#"{"repo":"a/b"}"#.into()
        }]
    );
    let value = line(
        r#"{"type":"tool_result","tool_id":"t","status":"error","error":{"type":"x","message":"denied"}}"#,
    );
    assert_eq!(
        events(parse("gemini", &value)),
        vec![Event::Result {
            text: "denied".into(),
            error: true
        }]
    );
    let value = line(r#"{"type":"result","status":"error","error":{"message":"quota"}}"#);
    assert_eq!(
        events(parse("gemini", &value)),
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
    let answer: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("abc-12.response.json")).unwrap())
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
        mcp: PathBuf::from("/kit/romevi-mcp.mjs"),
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
    assert!(claude.args.iter().any(|a| a.starts_with("mcp__romevi__*")));
    assert_eq!(claude.stdin, "it crashes");
    let config: Value = serde_json::from_str(&claude.files[0].1).unwrap();
    assert_eq!(
        config["mcpServers"]["romevi"]["env"]["ROMEVI_APPROVALS"],
        paths.approvals.display().to_string()
    );
    assert_eq!(claude.files[1].1, "SYSTEM");

    let codex = plan("codex", &paths, "SYSTEM", "it crashes");
    assert_eq!(&codex.args[..2], ["exec", "--json"]);
    assert_eq!(codex.args.last().unwrap(), "-");
    assert!(codex
        .args
        .iter()
        .any(|a| a.starts_with("mcp_servers.romevi.env={ROMEVI_APPROVALS=")));
    assert!(codex.stdin.starts_with("SYSTEM") && codex.stdin.contains("it crashes"));

    let gemini = plan("gemini", &paths, "SYSTEM", "it crashes");
    assert!(gemini
        .args
        .windows(2)
        .any(|w| w == ["--output-format", "stream-json"]));
    assert_eq!(gemini.env[0].0, "GEMINI_CLI_SYSTEM_SETTINGS_PATH");
    let settings: Value = serde_json::from_str(&gemini.files[0].1).unwrap();
    assert_eq!(settings["mcpServers"]["romevi"]["trust"], true);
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
    assert!(text.contains("name: romevi"));
}

#[test]
fn transcript_values_are_scrubbed() {
    let mut value = json!({ "a": ["C:\\Users\\Alice\\x", { "b": "c:/users/alice/y" }], "n": 3 });
    scrub_value(&mut value, &["C:\\Users\\Alice".to_string()]);
    assert_eq!(value["a"][0], "<private>\\x");
    assert_eq!(value["a"][1]["b"], "<private>/y");
}
