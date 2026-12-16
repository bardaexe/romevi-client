// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Benchmarks: the player's own, sharing them, and the community's.

use crate::api::Outcome;
use crate::app::App;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::core::text::project_key;
use crate::projects::installed::build_identity;
use serde::Deserialize;
use serde_json::{json, Value};

/// Benchmarks: the player's own, sharing them, and the community's.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum BenchAction {
    /// Settings › Privacy: whether sessions go to the portal's benchmark when they end.
    SetShareSessions { value: bool },
    /// Every session of a project kept on this PC (bench.rs `kept`), summed up.
    BenchMine { repo: String },
    /// The community benchmark payload for one recorded session of a channel build (bench.rs),
    /// to show before sharing. Nothing is sent: the window sends what it showed (main.rs
    /// `bench_send`).
    BenchShare { repo: String, at: u64 },
    /// "Players with a card like yours" for a channel, from the published aggregate.
    BenchCommunity { repo: String },
    /// No question when a session ends.
    SetNeverAskShare { value: bool },
}

impl App {
    pub(super) fn act_bench(&mut self, action: BenchAction, ctx: Ctx) -> Result<Outcome, String> {
        let value = match action {
            BenchAction::SetShareSessions { value } => {
                self.settings.saved.share_sessions = Some(value);
                Value::Null
            }
            BenchAction::BenchMine { repo } => {
                let project = self.project(&repo)?;
                let kept =
                    crate::bench::kept(&workspace().join("bench"), &project_key(&project.repo));
                json!(crate::bench::mine(&kept))
            }
            BenchAction::BenchShare { repo, at } => {
                let project = self.project(&repo)?;
                let channel = crate::online::channels::of(&project.repo)
                    .ok_or(msg_str!("Only ROME VI channel builds can be shared."))?;
                let record = self
                    .settings
                    .saved
                    .play_stats
                    .sessions(&project_key(&project.repo))
                    .into_iter()
                    .find(|r| r.at == at)
                    .ok_or(msg_str!("That session is no longer recorded."))?;
                let (session, pc) = crate::bench::from_record(&record).ok_or(msg_str!(
                    "This session's build was not recorded, so it cannot be shared."
                ))?;
                let payload = crate::bench::payload(&session, &pc, channel, &self.private_text());
                // The portal's own rules: a payload it would refuse is not offered (a
                // measurement bug, not the player's doing).
                let text = serde_json::to_string(&payload).map_err(|error| error.to_string())?;
                if let Err(refusal) = crate::bench::validate_text(&text) {
                    let reason = refusal.detail;
                    return Err(msg!("This session can't be shared: {reason}."));
                }
                serde_json::to_value(crate::bench::preview(&payload))
                    .map_err(|error| error.to_string())?
            }
            BenchAction::BenchCommunity { repo } => {
                let project = self.project(&repo)?;
                let sessions = self
                    .settings
                    .saved
                    .play_stats
                    .sessions(&project_key(&project.repo));
                let last = sessions.last();
                let wanted = crate::bench::Wanted {
                    rt: last.and_then(|r| r.cfg.rt),
                    up: last.and_then(|r| r.cfg.up.clone()),
                    fg: last.and_then(|r| r.cfg.fg),
                    run: last.and_then(|r| r.run.clone()),
                };
                let build = build_identity(&project).or_else(|| last.and_then(|r| r.b.clone()));
                let gpu = self
                    .services
                    .system
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|system| {
                        crate::integrations::system::main_gpu(&system.gpus).map(|g| g.name.clone())
                    });
                let ctx = self.ctx.clone();
                let (aggregate, fetching) =
                    crate::bench::aggregate(&workspace().join("bench"), move || {
                        ctx.request_repaint()
                    });
                let channel = crate::online::channels::of(&project.repo).map_or("", |c| c.id());
                let mut view = crate::bench::community(
                    aggregate.as_deref(),
                    channel,
                    build.as_deref(),
                    gpu.as_deref(),
                    &wanted,
                    std::env::consts::OS,
                );
                view.fetching = fetching;
                serde_json::to_value(view).map_err(|error| error.to_string())?
            }
            BenchAction::SetNeverAskShare { value } => {
                self.settings.saved.never_ask_share = value;
                Value::Null
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }
}
