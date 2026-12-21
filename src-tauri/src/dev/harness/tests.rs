// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The test harness's tests.

use super::*;
use crate::platform::ProcessPeak;
use regex::Regex;

fn scenario(json: &str) -> Scenario {
    parse_file(json, "test").unwrap().remove(0)
}

#[test]
fn builtins_are_valid() {
    let all = builtin();
    assert_eq!(
        all.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["boot", "smoke", "soak"]
    );
    for scenario in &all {
        check(scenario).unwrap();
    }
    assert!(VICTORY_FAIL_MARKERS.iter().all(|m| Regex::new(m).is_ok()));
}

#[test]
fn files_hold_one_a_list_or_scenarios() {
    let one = r#"{"name":"menu","timeout_s":90,"pass_markers":["main menu"]}"#;
    assert_eq!(parse_file(one, "repo").unwrap()[0].source, "repo");
    assert_eq!(parse_file(&format!("[{one},{one}]"), "x").unwrap().len(), 2);
    let wrapped = format!(r#"{{"scenarios":[{one}]}}"#);
    let scenario = &parse_file(&wrapped, "x").unwrap()[0];
    assert_eq!((scenario.timeout_s, scenario.min_alive_s), (90, 0));
    assert!(parse_file("3", "x").is_err());
    assert!(parse_file(r#"{"scenarios":3}"#, "x").is_err());
}

#[test]
fn bad_scenarios_are_refused() {
    for bad in [
        r#"{"name":"Bad Name","timeout_s":10}"#,
        r#"{"name":"a","timeout_s":0}"#,
        r#"{"name":"a","timeout_s":10,"min_alive_s":11}"#,
        r#"{"name":"a","timeout_s":10,"fail_markers":["("]}"#,
        r#"{"name":"a","timeout_s":10,"env":{"PATH":"x"}}"#,
        r#"{"name":"a","timeout_s":10,"env":{"VICTORY_DATA_DIR":"x"}}"#,
        r#"{"name":"a","timeout_s":10,"env":{"VICTORY_X":"a\nb"}}"#,
        r#"{"name":"a","timeout_s":10,"args":["a\nb"]}"#,
        r#"{"name":"a","timeout_s":10,"source":"builtin"}"#,
        r#"{"name":"a"}"#,
    ] {
        assert!(parse_file(bad, "x").is_err(), "{bad}");
    }
    let ok = r#"{"name":"rt-off","timeout_s":60,"env":{"VICTORY_RT":"0","KLBF_FPS_CAP":"60"},"args":["--strict"]}"#;
    assert_eq!(scenario(ok).env.len(), 2);
}

#[test]
fn later_files_replace_earlier_scenarios() {
    let root = std::env::temp_dir().join(format!("vil-harness-{}", std::process::id()));
    let (repo, workspace_dir) = (root.join("repo"), root.join("ws"));
    std::fs::create_dir_all(repo.join(".romevi")).unwrap();
    std::fs::create_dir_all(workspace_dir.join("harness")).unwrap();
    std::fs::write(
        repo.join(".romevi").join("harness.json"),
        r#"{"name":"smoke","timeout_s":30,"pass_markers":["ready"]}"#,
    )
    .unwrap();
    std::fs::write(
        workspace_dir.join("harness").join("a.json"),
        r#"[{"name":"menu","timeout_s":5}]"#,
    )
    .unwrap();
    std::fs::write(workspace_dir.join("harness").join("b.json"), "not json").unwrap();
    std::fs::write(workspace_dir.join("harness").join("notes.txt"), "ignored").unwrap();
    let found = scenarios(&repo, &workspace_dir);
    let smoke = found.get("smoke").unwrap();
    assert_eq!((smoke.timeout_s, smoke.source.as_str()), (30, "repo"));
    assert_eq!(found.get("menu").unwrap().source, "workspace");
    assert!(found.get("boot").is_some());
    assert_eq!(found.problems.len(), 1);
    assert!(found.problems[0].starts_with("harness/b.json"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn minutes_change_the_timeout_and_a_soak_stays_up_for_all_of_it() {
    let soak = builtin().remove(2);
    let scenario = with_minutes(soak, 2);
    assert_eq!((scenario.timeout_s, scenario.min_alive_s), (120, 120));
    let smoke = with_minutes(builtin().remove(1), 1);
    assert_eq!((smoke.timeout_s, smoke.min_alive_s), (60, 0));
}

#[test]
fn the_harness_stops_on_fail_on_pass_once_up_and_at_the_timeout() {
    let case = scenario(r#"{"name":"a","timeout_s":60,"min_alive_s":10,"pass_markers":["ok"]}"#);
    assert_eq!(stop_due(&case, 1.0, false, true), Some(Stop::FailMarker));
    assert_eq!(stop_due(&case, 5.0, true, false), None);
    assert_eq!(stop_due(&case, 10.0, true, false), Some(Stop::PassMarker));
    assert_eq!(stop_due(&case, 59.0, false, false), None);
    assert_eq!(stop_due(&case, 60.0, false, false), Some(Stop::Timeout));
    let boot = builtin().remove(0);
    assert_eq!(stop_due(&boot, 30.0, true, false), None);
}

#[test]
fn markers_match_lines_without_colour_codes() {
    let case = scenario(
        r#"{"name":"a","timeout_s":60,"pass_markers":["first frame"],"fail_markers":["boom \\d+"]}"#,
    );
    let live = Live::new(case, VICTORY_FAIL_MARKERS).unwrap();
    live.spawned();
    live.line("\x1b[2mINFO\x1b[0m victory_gpu::host: first frame presented ms=4100");
    live.line("2026 INFO victory_gpu::host: 30.0 fps, 33.3 ms/frame (1 preparing), 1 draws/frame");
    live.line("2026 INFO victory_gpu::host: 50.0 fps, 20.0 ms/frame (1 preparing), 1 draws/frame");
    live.line("nothing here");
    assert_eq!(live.should_stop(), Some(Stop::PassMarker));
    live.line("thread 'main' panicked at src/main.rs:1:1");
    live.line("boom 42");
    live.ended(
        Exit {
            code: Some(1),
            signal: None,
        },
        ProcessPeak::default(),
    );
    let value = live.verdict("o/r", None, false, Vec::new(), Some("abc".into()));
    // The harness stopped it on the pass marker: the later panic still fails it.
    assert_eq!(value.result, Outcome::Fail);
    assert_eq!(value.stopped_by, Some(Stop::PassMarker));
    assert_eq!(value.markers.iter().filter(|m| m.kind == "fail").count(), 2);
    assert!(value.reasons.iter().any(|r| r.contains("panicked at")));
    let frames = value.frames.unwrap();
    assert_eq!(
        (frames.readings, frames.fps_avg, frames.first_frame_s),
        (2, Some(40.0), Some(4.1))
    );
    assert_eq!(value.commit.as_deref(), Some("abc"));
}

fn facts() -> Facts {
    Facts {
        started: true,
        alive_s: 60.0,
        ..Facts::default()
    }
}

#[test]
fn verdicts() {
    let boot = builtin().remove(0);
    let smoke = builtin().remove(1);
    let pass = |scenario: &Scenario, facts: &Facts| decide(scenario, facts).0;
    // Up until the harness stopped it.
    let timed_out = Facts {
        stop: Some(Stop::Timeout),
        ..facts()
    };
    assert_eq!(pass(&boot, &timed_out), Outcome::Pass);
    // A smoke test that timed out without its marker.
    assert_eq!(pass(&smoke, &timed_out), Outcome::Fail);
    // Ended on its own too early, or with an error code, or by a signal.
    let early = Facts {
        alive_s: 12.0,
        exit: Some(Exit {
            code: Some(0),
            signal: None,
        }),
        ..facts()
    };
    assert_eq!(pass(&boot, &early), Outcome::Fail);
    let code = Facts {
        exit: Some(Exit {
            code: Some(3),
            signal: None,
        }),
        ..facts()
    };
    assert!(decide(&boot, &code).1[0].contains("exit code 3"));
    let signal = Facts {
        exit: Some(Exit {
            code: None,
            signal: Some(11),
        }),
        ..facts()
    };
    assert!(decide(&boot, &signal).1[0].contains("signal 11"));
    // A smoke test that saw its marker and closed cleanly early passes.
    let clean = Facts {
        alive_s: 5.0,
        pass_hit: true,
        exit: Some(Exit {
            code: Some(0),
            signal: None,
        }),
        ..facts()
    };
    assert_eq!(pass(&smoke, &clean), Outcome::Pass);
    // Crashes and fail markers fail; a player's stop or no start is an error.
    let crashed = Facts {
        crashes_grew: true,
        ..timed_out
    };
    assert_eq!(pass(&boot, &crashed), Outcome::Fail);
    assert_eq!(
        pass(
            &boot,
            &Facts {
                stopped_by_player: true,
                ..facts()
            }
        ),
        Outcome::Error
    );
    let none = Facts {
        job_error: Some("not installed".into()),
        ..Facts::default()
    };
    let (outcome, reasons) = decide(&boot, &none);
    assert_eq!(outcome, Outcome::Error);
    assert!(reasons[0].contains("not installed"));
}

#[test]
fn crash_growth_reads_only_new_lines_of_crashes_logs() {
    let data = std::env::temp_dir().join(format!("vil-harness-data-{}", std::process::id()));
    std::fs::create_dir_all(data.join("4D5307E6")).unwrap();
    std::fs::write(data.join("4D5307E6").join("crashes.log"), "old crash\n").unwrap();
    std::fs::write(data.join("other.log"), "never read\n").unwrap();
    let before = crash_sizes(&data);
    assert!(crash_growth(&data, &before).is_empty());
    std::fs::write(
        data.join("4D5307E6").join("crashes.log"),
        "old crash\nnew crash at 0x1\n",
    )
    .unwrap();
    assert_eq!(
        crash_growth(&data, &before),
        ["4D5307E6/crashes.log:", "new crash at 0x1"]
    );
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn crash_growth_keeps_the_lines_asked_for_before_its_last_lines() {
    let data = std::env::temp_dir().join(format!("vil-harness-keep-{}", std::process::id()));
    std::fs::create_dir_all(data.join("7952987A")).unwrap();
    let stack: Vec<String> = (0..CRASH_LINES * 2)
        .map(|i| format!("    #{i} a+0x{i}"))
        .collect();
    let text = format!(
        "larp: stall 10 s without progress\n{}\nthe crash\n",
        stack.join("\n")
    );
    std::fs::write(data.join("7952987A").join("crashes.log"), text).unwrap();
    let kept = crash_growth_keeping(&data, &std::collections::BTreeMap::new(), |line| {
        line.starts_with("larp: stall")
    });
    let _ = std::fs::remove_dir_all(data);
    assert_eq!(kept.len(), CRASH_LINES + 1);
    assert_eq!(kept[0], "larp: stall 10 s without progress");
    assert_eq!(kept.last().map(String::as_str), Some("the crash"));
}

#[test]
fn verdicts_are_written_scrubbed_listed_newest_first_and_pruned() {
    let workspace_dir = std::env::temp_dir().join(format!("vil-harness-ws-{}", std::process::id()));
    let dir = dir(&workspace_dir);
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..(KEEP + 3) {
        std::fs::write(
            dir.join(format!("o_r-20260101T0000{:02}Z.json", i % 60)),
            "{}",
        )
        .unwrap();
    }
    std::fs::write(dir.join("o_r-x-20260101T000000Z.json"), "{}").unwrap();
    let verdict = Verdict {
        repo: "o/r".into(),
        reasons: vec!["at /home/secret-name/x".into()],
        ..Verdict::default()
    };
    let path = write(
        &workspace_dir,
        "o/r",
        &verdict,
        &["/home/secret-name".into()],
    )
    .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("secret-name"));
    let names = files(&workspace_dir, Some("o/r"));
    assert_eq!(names.len(), KEEP);
    assert_eq!(names[0], path.file_name().unwrap().to_string_lossy());
    assert!(is_file_name(&names[0]));
    assert!(!is_file_name("../o_r-20260101T000000Z.json"));
    let newest = results(&workspace_dir, None, 1);
    assert_eq!(newest[0].1.repo, "o/r");
    let _ = std::fs::remove_dir_all(workspace_dir);
}
