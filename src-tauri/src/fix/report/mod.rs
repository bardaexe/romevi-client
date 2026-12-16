// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A report for a problem the launcher could not fix. ROME VI's own problems go to
//! support on the portal, as a bug ticket the player reads in the launcher first and
//! follows on the portal (`online::account::send_report`); a project hosted on GitHub
//! gets an issue opened with the log filled in. The same text is there to copy.

pub(crate) use crate::core::scrub::scrub;
use serde::Serialize;

/// The longest ticket the portal takes, in characters.
const PORTAL_TICKET_LIMIT: usize = 10_000;
/// Characters kept for the heading above the player's note.
const NOTE_HEADING_ROOM: usize = 64;
/// The longest ticket the portal takes, in characters, less room for the player's own words.
const TICKET_LIMIT: usize = PORTAL_TICKET_LIMIT - NOTE_LIMIT - NOTE_HEADING_ROOM;
/// The longest note the player adds to a ticket ("What happened"), in characters.
pub(crate) const NOTE_LIMIT: usize = 1_000;
/// The longest issue link, encoded. Windows does not take a much longer link as
/// a web address and opens the Documents folder instead (issue #104), so the
/// link holds the end of the log and the full report goes on the clipboard.
pub(crate) const LINK_LIMIT: usize = 2000;
/// The last lines of the log that go in the report.
const LOG_LINES: usize = 150;
/// Characters of the last stage kept in the report's title.
const TITLE_STAGE_CHARS: usize = 120;
/// The shortest account or organisation name taken from a cloud folder's name.
const CLOUD_ACCOUNT_MIN_CHARS: usize = 3;
/// The longest owner name GitHub allows.
const GITHUB_OWNER_MAX_CHARS: usize = 39;
/// The longest repository name GitHub allows.
const GITHUB_REPO_MAX_CHARS: usize = 100;

#[derive(Serialize)]
pub(crate) struct Report {
    pub title: String,
    /// The whole report, for Copy (an AI agent can rewrite it from here).
    pub text: String,
    /// What a ticket to ROME VI support carries: the facts and as much of the end of the log
    /// as fits the portal's limit.
    pub ticket: String,
    /// The project's own repo, when it is on GitHub.
    pub build_url: Option<String>,
}

pub(crate) struct Facts<'a> {
    pub project: &'a str,
    pub repo: &'a str,
    pub stage: &'a str,
    pub log: &'a [String],
    pub gpus: Vec<String>,
    pub cpu: Option<String>,
    pub ram_gb: Option<f64>,
    /// Text that must not leave the PC: the user's name, folders on this PC.
    pub private: Vec<String>,
}

/// Everything that must not leave the PC, for every scrub (saved job logs, problem
/// reports, the diagnostic summary): the system's names and folders
/// ([`private_paths`]) plus the folders the player chose (`chosen`: the install,
/// cache, saves and game folders, a local program's folder).
pub(crate) fn private_text(
    workspace: &std::path::Path,
    chosen: impl IntoIterator<Item = String>,
) -> Vec<String> {
    let mut private = private_paths(workspace);
    private.extend(chosen);
    private.retain(|text| !text.trim().is_empty());
    private
}

/// Names and folders that must not leave the PC: the user's name, their home
/// folder, mounted volumes, the host name, a proxy and `workspace`, on Windows
/// (`C:\Users\alice`) and macOS (`/Users/alice`, `/Volumes/Backup`) alike.
fn private_paths(workspace: &std::path::Path) -> Vec<String> {
    let mut private: Vec<String> = Vec::new();
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let home = std::path::PathBuf::from(home);
        let names = |dir: &std::path::Path| -> Vec<String> {
            std::fs::read_dir(dir)
                .map(|entries| {
                    entries
                        .flatten()
                        .map(|entry| entry.file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default()
        };
        let cloud = names(&home.join("Library").join("CloudStorage"));
        private.extend(home_secrets(&home, &names(&home), &cloud));
        private.push(home.to_string_lossy().into_owned());
    }
    // OneDrive's folders, whose names carry an organisation's (`OneDrive - Contoso Ltd`).
    for var in ["OneDrive", "OneDriveCommercial", "OneDriveConsumer"] {
        if let Some(value) = std::env::var_os(var) {
            let path = std::path::PathBuf::from(value);
            if let Some(name) = path.file_name() {
                private.extend(cloud_names(&name.to_string_lossy()));
            }
            private.push(path.to_string_lossy().into_owned());
        }
    }
    for var in ["USER", "USERNAME", "LOGNAME"] {
        if let Ok(value) = std::env::var(var) {
            private.push(value);
        }
    }
    for var in ["COMPUTERNAME", "HOSTNAME"] {
        if let Ok(value) = std::env::var(var) {
            private.push(value);
        }
    }
    if cfg!(target_os = "macos") {
        if let Ok(output) = std::process::Command::new("/usr/sbin/scutil")
            .args(["--get", "ComputerName"])
            .output()
        {
            private.push(String::from_utf8_lossy(&output.stdout).trim().to_owned());
        }
        if let Ok(entries) = std::fs::read_dir("/Volumes") {
            private.extend(
                entries
                    .flatten()
                    .map(|entry| entry.path().to_string_lossy().into_owned()),
            );
        }
    }
    private.push(workspace.to_string_lossy().into_owned());
    // A proxy in the environment, with any user name and password in it.
    private.extend(crate::net::proxy::private_values());
    private.retain(|text| !text.trim().is_empty());
    private
}

/// Folders a home folder holds on any PC (Windows, macOS, Linux), lower case: kept in
/// shared logs, since they say nothing about the player and help to read a path.
const STANDARD_HOME_FOLDERS: &[&str] = &[
    "3d objects",
    "appdata",
    "application data",
    "applications",
    "contacts",
    "cookies",
    "desktop",
    "documents",
    "downloads",
    "favorites",
    "library",
    "links",
    "local settings",
    "movies",
    "music",
    "my documents",
    "nethood",
    "pictures",
    "printhood",
    "public",
    "recent",
    "saved games",
    "searches",
    "sendto",
    "snap",
    "start menu",
    "templates",
    "videos",
];

/// What must not leave the PC among the entries right under `home` (`names`) and in
/// macOS's `~/Library/CloudStorage` (`cloud`): every entry that is not a standard folder
/// (or a dot folder such as `.cargo`) as a whole path, and a OneDrive or cloud folder's
/// name, with the organisation in it, on its own as well.
fn home_secrets(home: &std::path::Path, names: &[String], cloud: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for name in names {
        let lower = name.to_ascii_lowercase();
        if lower.starts_with("onedrive") {
            out.extend(cloud_names(name));
        } else if lower.starts_with('.')
            || lower.starts_with("ntuser")
            || STANDARD_HOME_FOLDERS.contains(&lower.as_str())
        {
            continue;
        }
        out.push(home.join(name).to_string_lossy().into_owned());
    }
    let storage = home.join("Library").join("CloudStorage");
    for name in cloud {
        out.extend(cloud_names(name));
        out.push(storage.join(name).to_string_lossy().into_owned());
    }
    out
}

/// A cloud folder's name (`OneDrive - Contoso Ltd`, `OneDrive-Contoso`,
/// `GoogleDrive-alice@example.com`) and the account or organisation after its provider,
/// when there is one.
fn cloud_names(name: &str) -> Vec<String> {
    let mut out = vec![name.to_string()];
    if let Some((_, rest)) = name.split_once('-') {
        let rest = rest.trim();
        if rest.len() >= CLOUD_ACCOUNT_MIN_CHARS {
            out.push(rest.to_string());
        }
    }
    out
}

/// The GitHub issue link for `repo` (owner/name) with the title and body filled in.
fn issue_url(repo: &str, title: &str, body: &str) -> Option<String> {
    let mut url = url::Url::parse(&format!("https://github.com/{repo}/issues/new")).ok()?;
    url.query_pairs_mut()
        .append_pair("title", title)
        .append_pair("body", body);
    Some(url.into())
}

/// `owner/name` on GitHub, from a project's repo field (not a link to another site).
fn github_repo(repo: &str) -> Option<&str> {
    let mut parts = repo.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    let plain = |part: &str| {
        !part.is_empty()
            && part.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
            })
    };
    (parts.next().is_none() && !repo.contains("://") && plain(owner) && plain(name)).then_some(repo)
}

/// The longest prefix of `text` within `limit` bytes, cut on a character boundary.
fn cut(text: &str, limit: usize) -> &str {
    if text.len() <= limit {
        return text;
    }
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// The report's name for a system (Rust's `std::env::consts::OS`).
fn system_name(os: &str) -> &str {
    match os {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    }
}

pub(crate) fn make(facts: &Facts) -> Report {
    let scrubbed: Vec<String> = facts
        .log
        .iter()
        .map(|line| scrub(&plain(line), &facts.private))
        .collect();
    let tail = &scrubbed[scrubbed.len().saturating_sub(LOG_LINES)..];
    let stage = scrub(facts.stage, &facts.private);
    let title = format!(
        "{}: {}",
        facts.project,
        cut(stage.trim(), TITLE_STAGE_CHARS)
    );

    let gpus = if facts.gpus.is_empty() {
        "not found".to_string()
    } else {
        facts.gpus.join(", ")
    };
    let cpu = facts.cpu.clone().unwrap_or_else(|| "not found".to_string());
    let ram = facts
        .ram_gb
        .map(|ram| format!("{ram} GB"))
        .unwrap_or_else(|| "not found".to_string());
    // The system, so a build error is read for the right one (#345 was taken for Windows).
    let system = system_name(std::env::consts::OS);
    let facts_markdown = format!(
        "## Launcher\n- ROME VI {}\n- System: {system}\n- CPU: {cpu}\n- GPU: {gpus}\n- Memory: {ram}\n\n\
         ## Project\n- {} (`{}`)\n- Last stage: {stage}\n\n",
        env!("CARGO_PKG_VERSION"),
        scrub(facts.project, &facts.private),
        scrub(facts.repo, &facts.private),
    );
    let head = format!(
        "## What happened\n<!-- What did you do, and what did you expect? -->\n\n{facts_markdown}"
    );
    let text = format!(
        "{head}## Log (last {} lines)\n```text\n{}\n```\n",
        tail.len(),
        tail.join("\n"),
    );
    let link_body = link_body(&head, tail, &title);
    Report {
        ticket: ticket_text(&facts_markdown, tail),
        build_url: github_repo(facts.repo).and_then(|repo| issue_url(repo, &title, &link_body)),
        title,
        text,
    }
}

/// The ticket: the facts and the most of the end of the log that fits [`TICKET_LIMIT`].
fn ticket_text(facts: &str, tail: &[String]) -> String {
    let with = |lines: &[String]| {
        format!(
            "{facts}## Log (last {} lines)\n```text\n{}\n```\n",
            lines.len(),
            lines.join("\n")
        )
    };
    (0..=tail.len())
        .map(|skip| with(&tail[skip..]))
        .find(|text| text.chars().count() <= TICKET_LIMIT)
        .unwrap_or_else(|| cut(facts, TICKET_LIMIT).to_owned())
}

/// A ticket's text with the player's own words first, when they wrote any.
pub(crate) fn with_note(note: &str, ticket: &str) -> String {
    let note = note.trim();
    if note.is_empty() {
        return ticket.to_owned();
    }
    format!("## What happened\n{}\n\n{ticket}", cut(note, NOTE_LIMIT))
}

/// What the issue link says when the whole log does not fit in it.
const CUT_NOTE: &str =
    "_The full report, with the whole log, is on your clipboard: paste it here in place of this one._";

/// The body for the issue link: the facts and as many of the last log lines as keep the
/// link to either repo (up to the longest name GitHub allows) within `LINK_LIMIT`.
fn link_body(head: &str, tail: &[String], title: &str) -> String {
    let repo = format!(
        "{}/{}",
        "o".repeat(GITHUB_OWNER_MAX_CHARS),
        "n".repeat(GITHUB_REPO_MAX_CHARS)
    );
    let fits =
        |body: &str| issue_url(&repo, title, body).is_some_and(|url| url.len() <= LINK_LIMIT);
    let whole = format!(
        "{head}## Log (last {} lines)\n```text\n{}\n```\n",
        tail.len(),
        tail.join("\n")
    );
    if fits(&whole) {
        return whole;
    }
    // Lines from the end while they fit: the stop is nearly always in the last lines.
    let body = |kept: usize| {
        format!(
            "{head}## Log (last {kept} of {} lines)\n```text\n{}\n```\n\n{CUT_NOTE}\n",
            tail.len(),
            tail[tail.len() - kept..].join("\n")
        )
    };
    let mut kept = 0;
    while kept < tail.len() && fits(&body(kept + 1)) {
        kept += 1;
    }
    let short = body(kept);
    if fits(&short) {
        short
    } else {
        // Facts too long for a link (a long GPU list, say): the note alone.
        CUT_NOTE.to_string()
    }
}

/// `line` without terminal colour codes (`ESC [ ... letter`), which read as noise on GitHub.
pub(crate) fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(character) = chars.next() {
        if character != '\u{1b}' {
            out.push(character);
            continue;
        }
        if chars.peek() == Some(&'[') {
            chars.next();
            for character in chars.by_ref() {
                if character.is_ascii_alphabetic() {
                    break;
                }
            }
        }
    }
    out
}

/// The last lines of the project's job log that go in the diagnostic summary.
const SUMMARY_LOG_LINES: usize = 60;

/// What the diagnostic summary is made of. Everything here is already known to the
/// launcher; nothing is probed for the summary. The driver version and the OS build are
/// not recorded anywhere yet, so the summary says so.
pub(crate) struct SummaryFacts<'a> {
    pub launcher_version: &'a str,
    pub project: &'a str,
    /// The project's folder name under `repos\`, which names its log file.
    pub slug: &'a str,
    /// The commit the installed build was made from, when recorded.
    pub commit: Option<String>,
    /// The launch's `NAME=value` lines; only the `VICTORY_*` ones are shown.
    pub switches: &'a str,
    pub gpus: Vec<crate::integrations::system::Gpu>,
    pub ram_gb: Option<f64>,
    /// The project's last job log lines (the header is not included), when a log exists.
    pub log_tail: Option<Vec<String>>,
    /// Text that must not leave the PC (see `private_paths`).
    pub private: Vec<String>,
}

/// The `VICTORY_NAME=value` and `KLBF_NAME=value` lines of a launch, names and values only.
/// A value that is not a plain token (anything with a slash, a colon or a space) is replaced
/// by a note, so a path never reaches the summary.
fn switch_lines(extra: &str) -> Vec<String> {
    extra
        .lines()
        .map(str::trim)
        .filter_map(|line| {
            let (name, value) = line.split_once('=').unwrap_or((line, ""));
            if !crate::play::script_preset::is_switch_name(name) {
                return None;
            }
            if value.is_empty() {
                return Some(name.to_string());
            }
            let plain = value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'));
            Some(if plain {
                format!("{name}={value}")
            } else {
                format!("{name}=(value not shown)")
            })
        })
        .collect()
}

/// The plain-text summary for a bug report, in a fixed order, English throughout.
pub(crate) fn diagnostic_summary(facts: &SummaryFacts) -> String {
    let mut lines: Vec<String> = vec![
        "ROME VI diagnostic summary".to_string(),
        format!("Launcher: ROME VI {}", facts.launcher_version),
        format!("Project: {}", facts.project),
        format!("Project folder: {}", facts.slug),
        format!(
            "Commit: {}",
            facts.commit.as_deref().unwrap_or("not recorded")
        ),
        "Switches:".to_string(),
    ];
    let switches = switch_lines(facts.switches);
    if switches.is_empty() {
        lines.push("  none set".to_string());
    }
    lines.extend(switches.into_iter().map(|switch| format!("  {switch}")));
    lines.push("Graphics:".to_string());
    if facts.gpus.is_empty() {
        lines.push("  not found".to_string());
    }
    for gpu in &facts.gpus {
        let vram = gpu
            .vram_gb
            .map(|vram_gb| format!("{vram_gb} GB"))
            .unwrap_or_else(|| "not found".to_string());
        lines.push(format!(
            "  {}; driver: not recorded; video memory: {vram}",
            gpu.name
        ));
    }
    lines.push(format!(
        "Memory: {}",
        facts
            .ram_gb
            .map(|vram_gb| format!("{vram_gb} GB"))
            .unwrap_or_else(|| "not found".to_string())
    ));
    lines.push("OS build: not recorded".to_string());
    match &facts.log_tail {
        Some(tail) => {
            let start = tail.len().saturating_sub(SUMMARY_LOG_LINES);
            lines.push(format!(
                "Log (last {} lines of {}.log):",
                tail.len() - start,
                facts.slug
            ));
            lines.extend(tail[start..].iter().cloned());
        }
        None => lines.push("Log: no log yet".to_string()),
    }
    let text = lines.join("\n");
    scrub(&text, &facts.private) + "\n"
}

#[cfg(test)]
mod tests;
