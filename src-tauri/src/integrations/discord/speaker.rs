// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The talking thread's side ([`Speaker`]): keeps Discord in line with what the player does,
//! within Discord's limits, and hears the joins it passes on.

use std::time::{Duration, Instant};

use serde_json::Value;

use super::custom::rules;
use super::link::{Heard, Link, Missed};
use super::{wanted, Doing};

/// How often a missing Discord is looked for again.
pub(super) const RETRY: Duration = Duration::from_secs(20);
/// How often an unchanged activity is sent again (Discord allows 5 in 20 seconds).
pub(super) const RESEND: Duration = Duration::from_secs(60);
/// The least time between two changes of the same kind (Discord asks for one per 15 seconds).
pub(super) const MIN_GAP: Duration = Duration::from_secs(15);

/// The activity last sent: to which application, what, of which kind, and when.
pub(super) struct Shown {
    pub(super) app: String,
    pub(super) text: String,
    pub(super) kind: u8,
    pub(super) at: Instant,
}

/// When the activity `text` may go to Discord after `shown`: now, or after the time given.
pub(super) fn due(
    shown: Option<&Shown>,
    app: &str,
    text: &str,
    kind: u8,
    now: Instant,
) -> Duration {
    let Some(shown) = shown else {
        return Duration::ZERO;
    };
    let gap = if shown.app != app || shown.kind != kind {
        Duration::ZERO
    } else if shown.text != text {
        MIN_GAP
    } else {
        RESEND
    };
    gap.saturating_sub(now.saturating_duration_since(shown.at))
}

/// What goes in the log when ROME VI's presence has no application to speak as.
pub(super) const NO_APPLICATION: &str =
    "this launcher has no Discord application ID (brand::DISCORD_APP_ID), \
     so only servers with an application of their own show on Discord";
/// The most problems written to the log, each once, before the rest go unsaid.
const MAX_REPORTED: usize = 32;

/// Connects to Discord as an application (`connect` in discord.rs; another in the tests).
pub(super) type Connect<'a> = &'a mut dyn FnMut(&str) -> Result<Link, Missed>;

/// The talking thread's side: the connection, what Discord last showed, and what was logged.
pub(super) struct Speaker {
    /// ROME VI's own application, if this build has one.
    platform: Option<String>,
    pub(super) link: Option<Link>,
    /// A connection as ROME VI's own application only to hear a join, while `link` is none or
    /// another application's.
    pub(super) ear: Option<Link>,
    pub(super) shown: Option<Shown>,
    /// What is shown lets friends join.
    pub(super) joinable: bool,
    /// The problems already written to the log.
    pub(super) reported: Vec<String>,
}

impl Speaker {
    pub(super) fn new(platform: Option<&str>) -> Self {
        Speaker {
            platform: platform.map(str::to_owned),
            link: None,
            ear: None,
            shown: None,
            joinable: false,
            reported: Vec::new(),
        }
    }

    /// Brings Discord in line with the setting (`on`) and `doing` at `now`, connecting through
    /// `connect` when there is no connection (Discord not found yet, or lost). Gives how long
    /// until the next turn, unless the state changes first.
    pub(super) fn step(
        &mut self,
        on: bool,
        doing: &Doing,
        now: Instant,
        connect: Connect,
    ) -> Duration {
        let Some((app, activity)) = on
            .then(|| wanted(doing, self.platform.as_deref()))
            .flatten()
        else {
            // Off, or nothing to show: cleared at once (closing alone would clear it too, a
            // little later).
            self.clear();
            if on && *doing != Doing::Quiet {
                self.report(NO_APPLICATION.to_owned());
            }
            return RETRY;
        };
        let text = activity.to_string();
        let after = due(self.shown.as_ref(), &app, &text, doing.kind(), now);
        if !after.is_zero() {
            return after;
        }
        // Another application: the old one's activity goes with its connection.
        if self.link.as_ref().is_some_and(|link| link.app != app) {
            self.clear();
        }
        self.shown = None;
        let link = match self.link.take().map_or_else(|| connect(&app), Ok) {
            Ok(link) => self.link.insert(link),
            Err(Missed::NoDiscord) => return RETRY,
            Err(Missed::Refused(why)) => {
                self.report(format!("Discord refused the application {app}: {why}"));
                return RETRY;
            }
        };
        let mut joinable = !activity["secrets"].is_null();
        let mut answer = link.set_activity(Some(&activity));
        let refused = answer.as_ref().ok().cloned().flatten();
        // A Discord that does not take the join still shows the rest.
        if refused.is_some() && joinable {
            joinable = false;
            answer = link.set_activity(Some(&without_join(activity)));
        }
        match answer {
            Ok(again) => {
                for why in [refused, again].into_iter().flatten() {
                    self.report(format!("Discord refused the activity: {why}"));
                }
                self.joinable = joinable;
                self.shown = Some(Shown {
                    app,
                    text,
                    kind: doing.kind(),
                    at: now,
                });
                RESEND
            }
            // Discord closed or stopped answering: connect again next turn.
            Err(_) => {
                self.link = None;
                RETRY
            }
        }
    }

    /// Keeps the listening connection open while `asked` and [`Self::link`] is not ROME VI's own.
    pub(super) fn lend_ear(&mut self, asked: bool, connect: Connect) {
        let own = self.platform.as_deref();
        let heard_already = self.link.as_ref().map(|link| link.app.as_str()) == own;
        let Some(app) = own.filter(|_| asked && !heard_already) else {
            self.ear = None;
            return;
        };
        if self.ear.is_none() {
            self.ear = connect(app).ok();
        }
    }

    /// The join secret of the last Join the player pressed since the last look. Friends who ask
    /// are let in while the server is open to them. A connection found lost is dropped.
    pub(super) fn listen(&mut self) -> Option<String> {
        let mut joined = None;
        let mut refusals = Vec::new();
        for slot in [&mut self.link, &mut self.ear] {
            let Some(link) = slot else { continue };
            let Ok(heard) = link.listen() else {
                *slot = None;
                continue;
            };
            for event in heard {
                match event {
                    Heard::Join(secret) => joined = Some(secret),
                    // Discord shows Join, not Ask to Join, for a public party; one that asks
                    // all the same is let in at once. A connection lost here shows at the next
                    // look.
                    Heard::Asks(user) => {
                        if self.joinable && rules::app_id(&user) {
                            let _ = link.let_in(&user);
                        }
                    }
                    Heard::Refused(why) => refusals.push(why),
                }
            }
        }
        if self.link.is_none() {
            self.shown = None;
        }
        for why in refusals {
            self.report(format!("Discord refused to pass on joins: {why}"));
        }
        joined
    }

    /// Clears the activity and closes the connection.
    fn clear(&mut self) {
        if let Some(mut open) = self.link.take() {
            let _ = open.set_activity(None);
        }
        self.shown = None;
        self.joinable = false;
    }

    /// Writes `problem` to the log the first time it happens.
    fn report(&mut self, problem: String) {
        if self.reported.len() < MAX_REPORTED && !self.reported.contains(&problem) {
            eprintln!("Discord Rich Presence: {problem}");
            self.reported.push(problem);
        }
    }
}

/// `activity` for a Discord that refused it with the join: the same without what the join added.
fn without_join(mut activity: Value) -> Value {
    if let Some(fields) = activity.as_object_mut() {
        fields.remove("secrets");
    }
    if let Some(party) = activity["party"].as_object_mut() {
        party.remove("privacy");
    }
    activity
}
