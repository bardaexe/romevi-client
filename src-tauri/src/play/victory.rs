// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a VIctory build offers: its commands' help, read once per program, and whether it is a
//! fork of VIctory.

use crate::platform::hide_window;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use std::sync::Mutex;
pub(crate) fn victory_help(exe: &Path, subcommand: &str) -> Option<String> {
    // Asked again for every check and start (through Wine or CrossOver on a Mac, seconds each):
    // one answer per program, subcommand and build of the file.
    type Key = (PathBuf, String, Option<std::time::SystemTime>, u64);
    static ANSWERS: std::sync::OnceLock<Mutex<std::collections::HashMap<Key, Option<String>>>> =
        std::sync::OnceLock::new();
    let meta = std::fs::metadata(exe).ok()?;
    let key = (
        exe.to_path_buf(),
        subcommand.to_owned(),
        meta.modified().ok(),
        meta.len(),
    );
    let answers = ANSWERS.get_or_init(Default::default);
    if let Some(answer) = answers.lock().unwrap().get(&key) {
        return answer.clone();
    }
    let answer = victory_help_uncached(exe, subcommand);
    answers.lock().unwrap().insert(key, answer.clone());
    answer
}

pub(crate) fn victory_help_uncached(exe: &Path, subcommand: &str) -> Option<String> {
    let mut command = Command::new(exe);
    command.args([subcommand, "--help"]);
    crate::play::runner::adapt(&mut command);
    hide_window(&mut command);
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Whether a program is a VIctory fork under any name: it exports the Agility SDK symbols
/// and its `run` command answers `--help`. Only then is it started with `run`.
pub(crate) fn is_victory_fork(exe: &Path) -> bool {
    crate::fix::diagnose::exe_names_agility(exe) && victory_help(exe, "run").is_some()
}

/// The output of `exe args`, when it ran and succeeded. No window.
pub(crate) fn victory_output(exe: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new(exe);
    command.args(args).stdin(Stdio::null());
    crate::play::runner::adapt(&mut command);
    hide_window(&mut command);
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}
