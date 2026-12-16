// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Developer mode's "Run in console": one start of a build with exactly the command Play would
//! use (after the Mac runner's wrap), its whole output written to a file as it comes, and the
//! command saved as a script a developer or an agent can run again in a terminal:
//!
//! - `<workspace>/logs/devrun/<slug>-<time>.log`: every line the program printed, unscrubbed (it
//!   stays on this PC; the agent tool scrubs what it prints).
//! - `<slug>-<time>.ps1` on Windows, `.command` on macOS (opens in Terminal), `.sh` on Linux: the
//!   environment the launcher set, the folder and the command, then the output through `tee`.
//! - `<slug>-<time>.json`: the same command with names and folders scrubbed, for agents and reports.
//!
//! The script only holds what the launcher set or removed. Variables it inherited are the
//! terminal's own, except the ones an AppImage or the launcher puts in its own environment, which
//! are written out too so the terminal run matches. Names that look secret are left out.

use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

/// A home folder no longer than this (`/`, `C:`) is not put back as `$HOME` in the script.
const HOME_MIN_LEN: usize = 2;

/// The live log of a run, written by the output threads.
pub(crate) type LiveLog = Arc<Mutex<std::fs::File>>;

/// The files of one run.
pub(crate) struct Files {
    pub log: PathBuf,
    pub script: PathBuf,
    pub record: PathBuf,
    pub live: LiveLog,
}

/// Inherited variables that the terminal would not have: an AppImage's and the launcher's own.
const INHERITED: &[&str] = &[
    "PATH",
    "APPDIR",
    "APPIMAGE",
    "ARGV0",
    "OWD",
    "XDG_DATA_DIRS",
    "LD_LIBRARY_PATH",
    "GDK_PIXBUF_MODULE_FILE",
    "GIO_MODULE_DIR",
    "GTK_PATH",
    "GTK_EXE_PREFIX",
    "GTK_DATA_PREFIX",
    "WEBKIT_DISABLE_DMABUF_RENDERER",
    "WEBKIT_DISABLE_COMPOSITING_MODE",
    "CX_BOTTLE_PATH",
];

/// A name that may hold a secret: never written to a script or record.
fn secret(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    [
        "TOKEN",
        "SECRET",
        "PASSWORD",
        "PASSWD",
        "API_KEY",
        "APIKEY",
        "PROXY",
        "CREDENTIAL",
    ]
    .iter()
    .any(|word| upper.contains(word))
}

/// What one start runs: program, arguments, folder, and the environment changes (None: removed).
#[derive(serde::Serialize)]
pub(crate) struct Recorded {
    program: String,
    args: Vec<String>,
    cwd: Option<String>,
    env: Vec<(String, Option<String>)>,
    left_out: Vec<String>,
    through_runner: bool,
}

pub(crate) fn record(command: &Command, through_runner: bool) -> Recorded {
    let text = |s: &OsStr| s.to_string_lossy().into_owned();
    let mut env: Vec<(String, Option<String>)> = Vec::new();
    let mut left_out = Vec::new();
    for (name, value) in command.get_envs() {
        let name = text(name);
        if secret(&name) {
            left_out.push(name);
            continue;
        }
        env.push((name, value.map(text)));
    }
    for name in INHERITED {
        if env.iter().any(|(n, _)| n == name) {
            continue;
        }
        if let Some(value) = std::env::var_os(name) {
            env.push((name.to_string(), Some(text(&value))));
        }
    }
    env.sort();
    Recorded {
        program: text(command.get_program()),
        args: command.get_args().map(text).collect(),
        cwd: command.get_current_dir().map(|d| d.display().to_string()),
        env,
        left_out,
        through_runner,
    }
}

/// Starts a run's files for `slug` under `<workspace>/logs/devrun/` and writes its script and record.
pub(crate) fn begin(
    workspace: &Path,
    slug: &str,
    command: &Command,
    through_runner: bool,
    private: &[String],
) -> Result<Files, String> {
    let dir = workspace.join("logs").join("devrun");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = crate::job::log::history_stamp(std::time::SystemTime::now());
    let base = format!("{}-{stamp}", crate::job::log::file_name(slug));
    let log = dir.join(format!("{base}.log"));
    let (extension, home) = if cfg!(windows) {
        ("ps1", std::env::var("USERPROFILE").ok())
    } else if cfg!(target_os = "macos") {
        ("command", std::env::var("HOME").ok())
    } else {
        ("sh", std::env::var("HOME").ok())
    };
    let script = dir.join(format!("{base}.{extension}"));
    let record_path = dir.join(format!("{base}.json"));
    let recorded = record(command, through_runner);
    let home = home.filter(|home| home.len() > HOME_MIN_LEN);
    let text = if cfg!(windows) {
        powershell(&recorded, &log, home.as_deref())
    } else {
        posix(&recorded, &log, home.as_deref())
    };
    std::fs::write(&script, text).map_err(|e| e.to_string())?;
    crate::platform::make_executable(&script);
    let json = serde_json::to_string_pretty(&recorded).unwrap_or_default();
    std::fs::write(&record_path, crate::fix::report::scrub(&json, private))
        .map_err(|e| e.to_string())?;
    let file = std::fs::File::create(&log).map_err(|e| e.to_string())?;
    Ok(Files {
        log,
        script,
        record: record_path,
        live: Arc::new(Mutex::new(file)),
    })
}

/// Appends one output line to the live log. A failed write is dropped: the run goes on.
pub(crate) fn append(live: &LiveLog, line: &str) {
    if let Ok(mut file) = live.lock() {
        let _ = writeln!(file, "{line}");
    }
}

/// `'text'` for a POSIX shell: `'` becomes `'\''`.
fn sq(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// A word for a POSIX shell, with a leading home folder written as `"$HOME"`.
fn posix_word(text: &str, home: Option<&str>) -> String {
    match home.and_then(|h| text.strip_prefix(h)) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            if rest.is_empty() {
                "\"$HOME\"".into()
            } else {
                format!("\"$HOME\"{}", sq(rest))
            }
        }
        _ => sq(text),
    }
}

fn posix(recorded: &Recorded, log: &Path, home: Option<&str>) -> String {
    let mut script = String::from("#!/bin/bash\n");
    script.push_str("# ROME VI developer run: the command Play used for this build, to run again in a terminal.\n");
    script.push_str(
        "# Made on this PC for this PC. Read it before you share it: it holds your folders.\n",
    );
    if recorded.through_runner {
        script.push_str(
            "# The Windows program runs through the Mac runner (CrossOver or Wine) as below.\n",
        );
    }
    for name in &recorded.left_out {
        script.push_str(&format!("# {name} was left out (it may hold a secret).\n"));
    }
    script.push_str("set -o pipefail\n");
    for (name, value) in &recorded.env {
        match value {
            Some(value) => script.push_str(&format!("export {name}={}\n", posix_word(value, home))),
            None => script.push_str(&format!("unset {name}\n")),
        }
    }
    if let Some(cwd) = &recorded.cwd {
        script.push_str(&format!("cd {} || exit 1\n", posix_word(cwd, home)));
    }
    let log = posix_word(
        &log.with_extension("terminal.log").display().to_string(),
        home,
    );
    let mut line = posix_word(&recorded.program, home);
    for arg in &recorded.args {
        line.push(' ');
        line.push_str(&posix_word(arg, home));
    }
    script.push_str(&format!("{line} 2>&1 | tee {log}\n"));
    script
}

/// `'text'` for PowerShell: `'` becomes `''`.
fn ps_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// A PowerShell expression, with a leading home folder as `$env:USERPROFILE`.
fn ps_word(text: &str, home: Option<&str>) -> String {
    match home.and_then(|home_dir| {
        let lower = text.to_ascii_lowercase();
        lower
            .starts_with(&home_dir.to_ascii_lowercase())
            .then(|| &text[home_dir.len()..])
    }) {
        Some("") => "$env:USERPROFILE".into(),
        Some(rest) if rest.starts_with(['\\', '/']) => {
            format!("($env:USERPROFILE + {})", ps_quote(rest))
        }
        _ => ps_quote(text),
    }
}

fn powershell(recorded: &Recorded, log: &Path, home: Option<&str>) -> String {
    let mut script = String::new();
    script.push_str("# ROME VI developer run: the command Play used for this build, to run again in a terminal.\n");
    script.push_str(
        "# Made on this PC for this PC. Read it before you share it: it holds your folders.\n",
    );
    script.push_str("# Run it with: powershell -ExecutionPolicy Bypass -File <this file>\n");
    for name in &recorded.left_out {
        script.push_str(&format!("# {name} was left out (it may hold a secret).\n"));
    }
    for (name, value) in &recorded.env {
        match value {
            Some(value) => {
                script.push_str(&format!("${{env:{name}}} = {}\n", ps_word(value, home)))
            }
            None => script.push_str(&format!(
                "Remove-Item -LiteralPath {} -ErrorAction SilentlyContinue\n",
                ps_quote(&format!("Env:{name}"))
            )),
        }
    }
    if let Some(cwd) = &recorded.cwd {
        script.push_str(&format!(
            "Set-Location -LiteralPath {}\n",
            ps_word(cwd, home)
        ));
    }
    let log = ps_word(
        &log.with_extension("terminal.log").display().to_string(),
        home,
    );
    let mut line = format!("& {}", ps_word(&recorded.program, home));
    for arg in &recorded.args {
        line.push(' ');
        line.push_str(&ps_word(arg, home));
    }
    script.push_str(&format!("{line} 2>&1 | Tee-Object -FilePath {log}\n"));
    script.push_str("exit $LASTEXITCODE\n");
    script
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Recorded {
        Recorded {
            program: "/home/me/.vil/victory".into(),
            args: vec!["run".into(), "it's".into()],
            cwd: Some("/home/me/game".into()),
            env: vec![
                ("VICTORY_GAME_DIR".into(), Some("/home/me/game".into())),
                ("OLD".into(), None),
            ],
            left_out: vec!["GITHUB_TOKEN".into()],
            through_runner: false,
        }
    }

    #[test]
    fn posix_scripts_quote_and_use_home() {
        let text = posix(&sample(), Path::new("/home/me/x.log"), Some("/home/me"));
        assert!(text.contains("export VICTORY_GAME_DIR=\"$HOME\"'/game'"));
        assert!(text.contains("unset OLD"));
        assert!(text.contains("'it'\\''s'"));
        assert!(text.contains("# GITHUB_TOKEN was left out"));
        assert!(!text.contains("/home/me/game'"));
    }

    #[test]
    fn powershell_scripts_quote_and_use_the_profile() {
        let mut recorded = sample();
        recorded.program = r"C:\Users\me\VIL\victory.exe".into();
        recorded.env = vec![("VICTORY_GAME_DIR".into(), Some(r"C:\Users\me\Game".into()))];
        let text = powershell(
            &recorded,
            Path::new(r"C:\Users\me\x.log"),
            Some(r"C:\Users\me"),
        );
        assert!(text.contains(r"${env:VICTORY_GAME_DIR} = ($env:USERPROFILE + '\Game')"));
        assert!(text.contains(r"& ($env:USERPROFILE + '\VIL\victory.exe') 'run' 'it''s'"));
    }

    #[test]
    fn secrets_are_never_recorded() {
        let mut command = Command::new("x");
        command.env("GITHUB_TOKEN", "abc").env("VICTORY_X", "1");
        let recorded = record(&command, false);
        assert!(recorded.left_out.contains(&"GITHUB_TOKEN".to_string()));
        assert!(!recorded.env.iter().any(|(n, _)| n == "GITHUB_TOKEN"));
    }
}
