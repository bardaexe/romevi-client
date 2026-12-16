// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The problem report's tests.

use super::*;

fn facts<'a>(log: &'a [String], repo: &'a str) -> Facts<'a> {
    Facts {
        project: "Victory",
        repo,
        stage: "Fix and verify failed: the game files are missing",
        log,
        gpus: vec!["NVIDIA GeForce RTX 4060".into()],
        cpu: Some("AMD Ryzen 7".into()),
        ram_gb: Some(16.0),
        private: vec!["alice".into(), "C:\\Users\\alice\\Games".into()],
    }
}

#[test]
fn private_names_and_folders_never_reach_the_report() {
    let log = vec![
        "Looking in C:\\Users\\alice\\Games\\GTA".to_string(),
        "Looking in C:/Users/alice/Games/GTA".to_string(),
        "Hello alice".to_string(),
    ];
    let report = make(&facts(&log, "owner/victory"));
    assert!(!report.text.contains("alice"), "{}", report.text);
    assert!(!report.ticket.contains("alice"));
    assert!(!report.build_url.unwrap().contains("alice"));
    assert!(report.text.contains("<private>"));
}

#[test]
fn links_point_at_the_build_repo() {
    let log = vec!["ERROR: missing".to_string()];
    let report = make(&facts(&log, "owner/victory"));
    assert!(report
        .build_url
        .as_deref()
        .unwrap()
        .starts_with("https://github.com/owner/victory/issues/new?"));
    // A repo given as a link is not on GitHub's issue form for this owner.
    let link = make(&facts(&log, "https://example.com/x.git"));
    assert!(link.build_url.is_none());
}

#[test]
fn long_logs_are_cut_for_the_link_but_kept_in_the_text() {
    let log: Vec<String> = (0..2000).map(|i| format!("line {i} ünïcode")).collect();
    let report = make(&facts(&log, "owner/victory"));
    assert!(report.text.contains("line 1999"));
    let link = report.build_url.as_deref().unwrap();
    assert!(link.len() <= LINK_LIMIT);
    // The link keeps the last lines, where the stop is, and says where the rest is.
    let body = body_of(link);
    assert!(body.contains("line 1999"), "{body}");
    assert!(!body.contains("line 1849"), "{body}");
    assert!(body.contains("on your clipboard"));
    assert!(body.contains("- Memory: 16 GB"));
    let system = format!("- System: {}", system_name(std::env::consts::OS));
    assert!(body.contains(&system), "{body}");
}

#[test]
fn a_ticket_keeps_the_end_of_a_long_log_within_the_portal_limit() {
    let log: Vec<String> = (0..2000)
        .map(|i| format!("line {i} {}", "x".repeat(90)))
        .collect();
    let report = make(&facts(&log, "romevi://release"));
    assert!(report.ticket.chars().count() <= TICKET_LIMIT);
    assert!(report.ticket.contains("line 1999") && !report.ticket.contains("line 1850 "));
    assert!(report.ticket.starts_with("## Launcher") && report.ticket.contains("- Memory: 16 GB"));
    assert!(
        !report.ticket.contains("<!--"),
        "no placeholder for the player to fill in"
    );
    let sent = with_note("  It froze on the map.  ", &report.ticket);
    assert!(sent.starts_with("## What happened\nIt froze on the map.\n\n## Launcher"));
    assert!(sent.chars().count() <= 10_000);
    assert_eq!(with_note(" ", &report.ticket), report.ticket);
    assert!(with_note(&"y".repeat(5000), &report.ticket).chars().count() <= 10_000);
}

#[test]
fn the_report_names_the_system() {
    assert_eq!(system_name("windows"), "Windows");
    assert_eq!(system_name("macos"), "macOS");
    assert_eq!(system_name("linux"), "Linux");
    assert_eq!(system_name("freebsd"), "freebsd");
}

fn body_of(url: &str) -> String {
    url::Url::parse(url)
        .unwrap()
        .query_pairs()
        .find(|(key, _)| key == "body")
        .unwrap()
        .1
        .into_owned()
}

#[test]
fn links_stay_short_and_encoded_for_a_log_full_of_colour_codes() {
    // Issue #104: a long link full of escaped colour codes opened Documents on Windows.
    let log: Vec<String> = (0..150)
        .map(|i| {
            format!("\x1b[2m2026-11-30T00:01:46Z\x1b[0m \x1b[32m INFO\x1b[0m line {i} & 50% #x ?a=b \"q\"")
        })
        .collect();
    let repo = format!(
        "{}/{}",
        "o".repeat(GITHUB_OWNER_MAX_CHARS),
        "n".repeat(GITHUB_REPO_MAX_CHARS)
    );
    let report = make(&facts(&log, &repo));
    let url = report.build_url.as_deref().unwrap();
    assert!(url.len() <= LINK_LIMIT, "{}", url.len());
    assert!(url.is_ascii());
    assert!(
        !url.chars().any(|character| character.is_whitespace()
            || character.is_control()
            || character == '"'),
        "{url}"
    );
    let body = body_of(url);
    assert!(body.contains("line 149 & 50% #x ?a=b \"q\""), "{body}");
    assert!(!body.contains('\u{1b}'));
    assert!(!report.text.contains('\u{1b}'));
    assert!(report
        .text
        .contains("\n2026-11-30T00:01:46Z  INFO line 0 &"));
}

#[test]
fn a_short_log_goes_in_the_link_whole() {
    let log = vec!["ERROR: missing".to_string()];
    let report = make(&facts(&log, "owner/victory"));
    let link = report.build_url.as_deref().unwrap();
    assert!(link.len() <= LINK_LIMIT);
    let body = body_of(link);
    assert!(!body.contains("clipboard"));
    assert!(body.contains("## Log (last 1 lines)\n```text\nERROR: missing\n```"));
}

#[test]
fn macos_paths_and_names_are_scrubbed() {
    let private = vec![
        "/Users/esperance".to_string(),
        "/Volumes/Backup".to_string(),
        "esperance".to_string(),
        "Esperances-MacBook-Pro".to_string(),
    ];
    let text =
        "warning in /Users/esperance/Library/Application Support/romevi (Esperances-MacBook-Pro)";
    let scrubbed = scrub(text, &private);
    assert!(!scrubbed.contains("esperance"), "{scrubbed}");
    assert!(!scrubbed.contains("/Volumes/Backup"));
    assert!(scrubbed.contains("<private>"));
    // The home folder is cut whole, before the bare name can split it.
    assert!(scrubbed.starts_with("warning in <private>/Library"));
}

#[test]
fn an_organisation_in_a_onedrive_folder_never_reaches_a_shared_log() {
    let home = std::path::Path::new(r"C:\Users\alice");
    let names = [
        "OneDrive - Fabrikam Widgets",
        "Documents",
        "AppData",
        ".cargo",
        "NTUSER.DAT",
        "Fabrikam Projects",
    ]
    .map(String::from);
    let mut private = home_secrets(home, &names, &[]);
    private.push(home.to_string_lossy().into_owned());
    let text = [
        r"Reading C:\Users\alice\OneDrive - Fabrikam Widgets\Documents\GTA V\settings.xml",
        r"Built in C:\Users\alice\Fabrikam Projects\vil",
        r"Cache in C:\Users\alice\AppData\Local\romevi and C:\Users\alice\.cargo\bin",
        "synced by Fabrikam Widgets",
    ]
    .join("\n");
    let scrubbed = scrub(&text, &private);
    assert!(!scrubbed.contains("Fabrikam"), "{scrubbed}");
    assert!(!scrubbed.contains("alice"), "{scrubbed}");
    assert!(scrubbed.contains(r"Reading <private>\Documents\GTA V\settings.xml"));
    assert!(scrubbed.contains(r"Built in <private>\vil"));
    // Standard folders stay, so a path can still be read.
    assert!(scrubbed.contains(r"<private>\AppData\Local\romevi and <private>\.cargo\bin"));
}

#[test]
fn a_macos_cloud_storage_folder_is_scrubbed() {
    let home = std::path::Path::new("/Users/alice");
    let names = ["Library", "Movies", "OneDrive - Fabrikam Widgets"].map(String::from);
    let cloud = ["OneDrive-Fabrikam", "GoogleDrive-alice@example.com"].map(String::from);
    let mut private = home_secrets(home, &names, &cloud);
    private.push("/Users/alice".into());
    let text = "open /Users/alice/Library/CloudStorage/OneDrive-Fabrikam/Saves/x.dat \
                and /Users/alice/Library/CloudStorage/GoogleDrive-alice@example.com/y \
                in /Users/alice/Movies (Fabrikam)";
    let scrubbed = scrub(text, &private);
    assert!(!scrubbed.contains("Fabrikam"), "{scrubbed}");
    assert!(!scrubbed.contains("alice"), "{scrubbed}");
    assert!(
        scrubbed.contains("open <private>/Saves/x.dat"),
        "{scrubbed}"
    );
    assert!(scrubbed.contains("in <private>/Movies"), "{scrubbed}");
}

#[test]
fn a_three_letter_name_is_scrubbed_in_any_case_and_a_shorter_one_is_kept() {
    let private = vec![
        r"C:\Users\Bob".to_string(),
        "Bob".to_string(),
        "al".to_string(),
    ];
    let scrubbed = scrub(r"c:\users\bob\x by bob and BOB, also all", &private);
    assert!(!scrubbed.to_lowercase().contains("bob"), "{scrubbed}");
    assert_eq!(
        scrubbed,
        r"<private>\x by <private> and <private>, also all"
    );
}

#[test]
fn a_two_letter_name_never_reaches_a_report_in_any_path_form() {
    // Issue #371: `LQ` was left in an escaped path a debug print wrote.
    let private = vec![r"C:\Users\LQ".to_string(), "LQ".to_string()];
    let cases = [
        (
            r#"ERROR: "C:\\Users\\LQ\\AppData\\Local\\romevi\\target\\victory.exe""#,
            r#"ERROR: "<private>\\AppData\\Local\\romevi\\target\\victory.exe""#,
        ),
        (r"open C:\\Users\\LQ", r"open <private>"),
        (r"C:\Users\LQ\AppData", r"<private>\AppData"),
        ("c:/users/lq/.cargo/bin", "<private>/.cargo/bin"),
        (
            r"D:\games\LQ\x and LQ said hi",
            r"D:\games\<private>\x and LQ said hi",
        ),
        ("SQL QUERY LQx", "SQL QUERY LQx"),
    ];
    for (text, want) in cases {
        assert_eq!(scrub(text, &private), want, "{text}");
    }
}

#[test]
fn the_name_user_does_not_cut_users() {
    // Issue #379: the account `User` came out as `C:\\<private>s\\<private>`.
    let private = vec![r"C:\Users\User".to_string(), "User".to_string()];
    let cases = [
        (
            r#""C:\\Users\\User\\.cargo\\bin""#,
            r#""<private>\\.cargo\\bin""#,
        ),
        (r"C:\Users\User\.cargo", r"<private>\.cargo"),
        ("/c/Users/User/x", "/c/Users/<private>/x"),
        ("Users of User here", "Users of <private> here"),
    ];
    for (text, want) in cases {
        assert_eq!(scrub(text, &private), want, "{text}");
    }
}

#[test]
fn the_last_error_line_with_an_escaped_exe_path_is_scrubbed() {
    // Issue #386: the line above was scrubbed, the final `ERROR:` line (a debug print of
    // the program's path, backslashes doubled) kept `Alexi`. Windows makes the profile
    // folder from the first letters of a Microsoft account, so USERNAME may not match it.
    let line = r#"ERROR: "C:\\Users\\Alexi\\AppData\\Local\\romevi\\target\\git-c53380173b060f151679f84280c4a5fe\\release\\larp.exe" ended with exit code: 1"#;
    let workspace = vec![
        r"C:\Users\Alexi\AppData\Local\romevi".to_string(),
        "Alexis".to_string(),
    ];
    assert_eq!(
        scrub(line, &workspace),
        r#"ERROR: "<private>\\target\\git-c53380173b060f151679f84280c4a5fe\\release\\larp.exe" ended with exit code: 1"#
    );
    // Nothing known about this PC: the home folder's name still goes.
    let unknown = scrub(line, &[]);
    assert!(!unknown.contains("Alexi"), "{unknown}");
    assert!(
        unknown.starts_with(r#"ERROR: "C:\\Users\\<private>\\AppData"#),
        "{unknown}"
    );
    // Through the whole report too.
    let log = vec![
        r"Error: no replacement shaders: C:\Users\Alexi\AppData\Local\romevi\target\shader-replace"
            .to_string(),
        line.to_string(),
    ];
    let mut report_facts = facts(&log, "owner/larp");
    report_facts.private = workspace;
    let report = make(&report_facts);
    assert!(!report.text.contains("Alexi"), "{}", report.text);
    assert!(!report.ticket.contains("Alexi"));
}

#[test]
fn any_home_folder_name_is_scrubbed_even_when_unknown() {
    let cases = [
        (
            r#"at "C:\\Users\\LQ\\x""#,
            r#"at "C:\\Users\\<private>\\x""#,
        ),
        (r#"at "C:\\Users\\LQ""#, r#"at "C:\\Users\\<private>""#),
        (r"C:\Users\Jo Ann\AppData", r"C:\Users\<private>\AppData"),
        (r"C:\Users\Q", r"C:\Users\<private>"),
        (
            "/home/runner/work and more",
            "/home/<private>/work and more",
        ),
        ("in /Users/zoe.", "in /Users/<private>."),
        ("/home/bo is here", "/home/<private> is here"),
        (r"C:/Users/Public/Documents", r"C:/Users/Public/Documents"),
        (
            "see https://example.com/home/page",
            "see https://example.com/home/page",
        ),
        (r"C:\Users\<private>\x", r"C:\Users\<private>\x"),
    ];
    for (text, want) in cases {
        assert_eq!(scrub(text, &[]), want, "{text}");
    }
}

#[test]
fn mac_addresses_and_steam_ids_are_scrubbed() {
    let text =
        "mac 00-1A-2B-3C-4D-5E id 76561198012345678 [U:1:42] build 7656119 abcd:00:11:22:33:44:55";
    assert_eq!(
        scrub(text, &[]),
        "mac <private> id <private> <private> build 7656119 abcd:00:11:22:33:44:55"
    );
}

#[test]
fn scrub_handles_both_slashes_and_longest_first() {
    let private = vec!["C:\\Users\\alice".to_string(), "alice".to_string()];
    assert_eq!(
        scrub("C:/Users/alice/x alice", &private),
        "<private>/x <private>"
    );
}

#[test]
fn the_summary_has_its_fields_in_a_fixed_order() {
    let log = vec!["Playing".to_string(), "frame 1".to_string()];
    let text = diagnostic_summary(&SummaryFacts {
        launcher_version: "1.1.0",
        project: "Victory",
        slug: "owner_victory",
        commit: Some("abc1234".into()),
        switches: "VICTORY_A=1\nVICTORY_B=2",
        gpus: vec![crate::integrations::system::Gpu {
            name: "NVIDIA GeForce RTX 4060".into(),
            vendor: crate::integrations::system::Vendor::Nvidia,
            vram_gb: Some(8.0),
        }],
        ram_gb: Some(16.0),
        log_tail: Some(log),
        private: vec![],
    });
    let order = [
        "ROME VI diagnostic summary",
        "Launcher: ROME VI 1.1.0",
        "Project: Victory",
        "Project folder: owner_victory",
        "Commit: abc1234",
        "Switches:",
        "Graphics:",
        "Memory: 16 GB",
        "OS build: not recorded",
        "Log (last 2 lines of owner_victory.log):",
    ];
    let mut at = 0;
    for marker in order {
        let found = text[at..]
            .find(marker)
            .unwrap_or_else(|| panic!("{marker} out of order:\n{text}"));
        at += found + marker.len();
    }
    assert!(
        text.contains("driver: not recorded; video memory: 8 GB"),
        "{text}"
    );
    assert!(text.contains("  VICTORY_A=1\n  VICTORY_B=2"), "{text}");
    assert!(text.ends_with("frame 1\n"));
}

#[test]
fn unknown_facts_say_not_recorded_or_not_found() {
    let text = diagnostic_summary(&SummaryFacts {
        launcher_version: "1.1.0",
        project: "Victory",
        slug: "owner_victory",
        commit: None,
        switches: "PATH=C:\\x\nVICTORY_ONLY",
        gpus: vec![],
        ram_gb: None,
        log_tail: None,
        private: vec![],
    });
    assert!(text.contains("Commit: not recorded"));
    assert!(text.contains("Graphics:\n  not found"));
    assert!(text.contains("Memory: not found"));
    assert!(text.contains("Log: no log yet"));
    // Only the VICTORY_ line is shown, and without a value it shows the name alone.
    assert!(
        text.contains("Switches:\n  VICTORY_ONLY\nGraphics:"),
        "{text}"
    );
    assert!(!text.contains("PATH"));
}

#[test]
fn switch_values_that_are_paths_and_home_folders_are_never_shown() {
    let private = vec!["C:\\Users\\alice".to_string(), "alice".to_string()];
    let text = diagnostic_summary(&SummaryFacts {
        launcher_version: "1.1.0",
        project: "Victory",
        slug: "owner_victory",
        commit: None,
        switches: "VICTORY_DIR=C:\\Users\\alice\\Games\nVICTORY_X=1 2",
        gpus: vec![],
        ram_gb: None,
        log_tail: Some(vec!["Looking in C:/Users/alice/Games".to_string()]),
        private,
    });
    assert!(!text.contains("alice"), "{text}");
    assert!(text.contains("Looking in <private>/Games"), "{text}");
    assert!(text.contains("VICTORY_DIR=(value not shown)"));
    assert!(text.contains("VICTORY_X=(value not shown)"));
    assert!(text.contains("<private>"));
}
