// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! After a channel build's run failed, what its crash log gained goes to the job's log, as
//! for the other builds (`play::run`): the game client writes its crash reports and stall
//! samples only there (`play::channel_crashes` finds the folder).

use crate::app::Job;
use crate::dev::harness::crash_growth_keeping;
use crate::fix::diagnose::is_stall_line;
use crate::play::channel_crashes::online_run_since;
use crate::play::channel_crashes::single_player_data;
use crate::projects::installed::channel_package;
use crate::projects::Project;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::SystemTime;

/// A channel build's crash logs as its start found them.
pub(crate) struct ChannelCrashes {
    package: PathBuf,
    /// When the start began: an online run's folder made since is this start's.
    started: SystemTime,
    /// The single-player crash logs' sizes.
    single_player: BTreeMap<String, u64>,
}

impl ChannelCrashes {
    /// Notes the crash logs before `project` starts; None for a build that is not a channel's
    /// or has no package.
    pub(crate) fn before(project: &Project) -> Option<Self> {
        let package = channel_package(&project.repo).filter(|_| project.is_channel())?;
        Some(ChannelCrashes {
            single_player: crate::dev::harness::crash_sizes(&single_player_data(&package)),
            started: SystemTime::now(),
            package,
        })
    }

    /// After a run that failed and was not stopped: what the crash logs gained, in the job's
    /// log. Online the run's folder is new, so its whole log counts.
    pub(crate) fn report(&self, job: &Arc<Mutex<Job>>) {
        if job.lock().unwrap().process.stopped {
            return;
        }
        let gained = match online_run_since(&self.package, self.started) {
            Some(run) => crash_growth_keeping(&run, &BTreeMap::new(), is_stall_line),
            None => crash_growth_keeping(
                &single_player_data(&self.package),
                &self.single_player,
                is_stall_line,
            ),
        };
        if gained.is_empty() {
            return;
        }
        let mut locked = job.lock().unwrap();
        locked
            .state
            .log
            .push("The game's crash log gained:".to_owned());
        locked.state.log.extend(gained);
    }
}
