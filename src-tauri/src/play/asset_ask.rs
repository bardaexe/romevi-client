// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The question before a join, asked for a job (a start or a switch): the job waits at its own stage, and
//! Stop ends the wait ([`crate::online::join_prompt`]).

use crate::core::notify::Ctx;
use crate::job::progress::Phase;
use crate::job::JobParts;
use crate::online::asset_consent::{self, Remembered};
use crate::online::join_prompt::{self, Answer, Question};
use crate::online::preflight::Assets;
use crate::play::plan::OnlinePlay;
use crate::play::OnlineServer;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// What a start allows of `server`'s streamed assets: the player's choice, their kept answer
/// for it, and the most the cache keeps.
pub(crate) fn allowed(online: &OnlinePlay, server: &OnlineServer) -> Assets {
    Assets {
        choice: online.server_assets,
        cache_gb: online.asset_cache_gb,
        remembered: remembered(server),
    }
}

/// What a start hears of the download: the first bytes set the stage, with the size to
/// download, and Stop ends it from then on; then the bar counts.
pub(crate) fn progress<'a, J: JobParts>(
    job: &'a Arc<Mutex<J>>,
    ctx: &'a Ctx,
) -> impl FnMut(u64, u64) + 'a {
    let mut downloading = false;
    move |done: u64, total: u64| {
        let mut locked = job.lock().unwrap();
        let first = !std::mem::replace(&mut downloading, true);
        if first {
            locked.process().stoppable = true;
        }
        let state = locked.state();
        if first {
            let size = crate::online::asset_download::size_text(total.saturating_sub(done));
            state.stage = msg!("Downloading the server's assets ({size})");
            state.progress.reset();
            state.log.push(format!("== {}", state.stage));
        }
        let counted = state.progress.count(Phase::Receiving, done, total);
        drop(locked);
        if counted {
            ctx.request_repaint();
        }
    }
}

/// The key the player's answers for `server` are kept under.
pub(crate) fn key_of(server: &OnlineServer) -> &str {
    crate::online::sites::key(server.portal_id(), &server.address)
}

/// The player's kept answer for `server`.
pub(crate) fn remembered(server: &OnlineServer) -> Option<Remembered> {
    asset_consent::remembered(key_of(server))
}

/// The server's name as the launcher knows it: the portal's listing, else its address (never a
/// name the server gave itself).
pub(crate) fn name_of(server: &OnlineServer) -> &str {
    if server.listed.is_some() {
        &server.name
    } else {
        &server.address
    }
}

/// Free bytes on the drive the files go to, under `home` (the nearest folder that exists).
fn free_bytes(home: &Path) -> Option<u64> {
    home.ancestors()
        .find(|folder| folder.is_dir())
        .and_then(crate::platform::free_bytes)
}

/// Whether the player pressed Stop on `job`.
pub(crate) fn stopped<J: JobParts>(job: &Mutex<J>) -> bool {
    job.lock().unwrap().process().stopped
}

/// Asks the player about `question` for `server`, for the game another launcher started: it has no
/// job here. `gone`: that game closed; `restarts`: it has to restart to join, as it is now.
pub(crate) fn ask_beside(
    server: &OnlineServer,
    home: &Path,
    question: &Question,
    gone: &dyn Fn() -> bool,
    restarts: &dyn Fn() -> bool,
) -> Answer {
    let name = name_of(server);
    join_prompt::ask(name, question, free_bytes(home), gone, restarts)
}

/// Asks the player about `question` for `server` while `job` waits at "Waiting for your answer",
/// stoppable; its stage comes back after. `restarts`: the game that runs has to restart to join. With `stop_on_cancel` (a start), a Cancel ends the job
/// as stopped rather than failed.
pub(crate) fn ask<J: JobParts>(
    job: &Arc<Mutex<J>>,
    ctx: &Ctx,
    server: &OnlineServer,
    home: &Path,
    question: &Question,
    stop_on_cancel: bool,
    restarts: &dyn Fn() -> bool,
) -> Answer {
    let (before, was_stoppable) = {
        let mut locked = job.lock().unwrap();
        let state = locked.state();
        let before =
            std::mem::replace(&mut state.stage, msg_str!("Waiting for your answer").into());
        if let Some(files) = &question.files {
            state.log.push(format!(
                "Streamed assets: {} to download ({} files, {} in all); asking you first.",
                crate::online::asset_download::size_text(files.missing),
                files.files,
                crate::online::asset_download::size_text(files.total),
            ));
        }
        for one in question.mods.iter().flat_map(|asked| &asked.set.mods) {
            let what = if one.program { "program" } else { "files" };
            let line = format!("The server's mod: {} {} ({what})", one.name, one.version);
            state.log.push(line);
        }
        for wish in &question.wishes {
            let what = wish.permission.what.as_deref().unwrap_or_default();
            let line = format!("The server asks for: {} {what}", wish.permission.kind);
            state.log.push(line.trim_end().to_owned());
        }
        let process = locked.process();
        (before, std::mem::replace(&mut process.stoppable, true))
    };
    ctx.request_repaint();
    let (name, stopped) = (name_of(server), || stopped(job));
    let answer = join_prompt::ask(name, question, free_bytes(home), &stopped, restarts);
    {
        let mut locked = job.lock().unwrap();
        locked.state().stage = before;
        let process = locked.process();
        process.stoppable = was_stoppable;
        if answer == Answer::Cancel && stop_on_cancel {
            process.stopped = true;
        }
    }
    ctx.request_repaint();
    answer
}
