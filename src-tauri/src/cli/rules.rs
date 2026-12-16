// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a changing command needs, and what a job's answer means for the CLI.

use crate::cli::JobKind;
use serde_json::Value;
use std::path::Path;

/// Whether a changing command may run, from settings.json as read and whether another
/// ROME VI runs: Developer mode on, AI agent access on, and no window.
pub(crate) fn change_allowed(settings: &Value, other_running: bool) -> Result<(), String> {
    let on = |key: &str| settings.get(key) == Some(&Value::Bool(true));
    if !crate::online::channels::developer_role() {
        return Err(format!(
            "{} Nothing was changed.",
            crate::online::channels::NEEDS_ROLE
        ));
    }
    // Agent access from before Developer mode existed counts as Developer mode (Saved::developer).
    if !on("developer_mode") && !on("agent_access") {
        return Err("Developer mode is off. Ask the player to turn on Developer mode and 'AI agent access' in ROME VI Settings. Nothing was changed.".into());
    }
    if !on("agent_access") {
        return Err("AI agent access is off. Ask the player to turn on 'AI agent access' in ROME VI Settings. Nothing was changed.".into());
    }
    if other_running {
        return Err(
            "ROME VI is running. Close it first: it may hold the files, and it would overwrite the settings."
                .into(),
        );
    }
    Ok(())
}

/// Whether a job may start for this project as the snapshot shows it, before asking the launcher.
pub(crate) fn job_precheck(
    kind: JobKind,
    project: &Value,
    trusted: &[String],
) -> Result<(), String> {
    let installed = project["installed"] == Value::Bool(true);
    let repo = project["repo"].as_str().unwrap_or_default();
    match kind {
        JobKind::Install if installed => Err(format!(
            "{repo} is installed already. To get its newest version: update {repo}"
        )),
        JobKind::Install => {
            // The window asks once before a listed Git project's first install (trust-dialog.tsx);
            // ROME VI's own channels are never asked about.
            let custom = project["custom"] == Value::Bool(true);
            let git = project["kind"] == "git";
            let channel = crate::online::channels::of(repo).is_some();
            if git && !custom && !channel && !trusted.iter().any(|trusted| trusted == repo) {
                Err(format!("{repo} was never trusted on this PC. Install it once in the window, which asks whether you trust its author."))
            } else {
                Ok(())
            }
        }
        _ if !installed => Err(format!("{repo} is not installed.")),
        JobKind::Play | JobKind::DevRun if project["runnable"] == Value::Bool(false) => {
            Err(format!("{repo} has no program to start."))
        }
        _ => Ok(()),
    }
}

/// What Play answered: start the game with the build's saves, the game started already, or a
/// refusal when the window has to ask once.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PlayNext {
    Started,
    Saves,
    Refuse(String),
}

pub(crate) fn play_next(answer: &Value) -> PlayNext {
    match answer["next"].as_str() {
        Some("started") => PlayNext::Started,
        Some("saves") => PlayNext::Saves,
        Some("presets") => PlayNext::Refuse(
            "This project asks which launch preset to use. Pick it in the window once, then play from here.".into(),
        ),
        _ => PlayNext::Refuse("Play asked something the command line cannot answer. Play it in the window once.".into()),
    }
}

/// Command shims for the agent kit: `romevi` runs the launcher's `cli` with its arguments.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn shims(exe: &Path) -> Vec<(&'static str, String)> {
    let exe = exe.display().to_string();
    if cfg!(windows) {
        // A batch file waits for the (GUI-subsystem) launcher and passes its exit code on.
        vec![(
            "romevi.cmd",
            format!("@echo off\r\n\"{exe}\" cli %*\r\nexit /b %ERRORLEVEL%\r\n"),
        )]
    } else {
        let quoted = format!("'{}'", exe.replace('\'', r"'\''"));
        vec![("romevi", format!("#!/bin/sh\nexec {quoted} cli \"$@\"\n"))]
    }
}
