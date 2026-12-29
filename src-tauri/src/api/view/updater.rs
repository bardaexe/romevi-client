// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's own update, as the window shows it.

use crate::app::App;
#[cfg(feature = "updater")]
use crate::core::i18n::{localize, localize_opt};
#[cfg(feature = "updater")]
use crate::selfupdate::State as UpdaterState;
use serde::Serialize;

/// Milliseconds in a second: the window counts time in milliseconds.
#[cfg(feature = "updater")]
const MS_PER_SEC: u64 = 1000;

#[derive(Default, Serialize)]
pub(crate) struct UpdaterView {
    /// "idle", "checking", "current", "available", "downloading", "downloaded" or "failed".
    state: &'static str,
    tag: Option<String>,
    error: Option<String>,
    restart_error: Option<String>,
    releases: &'static str,
    /// Whether Update downloads and installs the release here (Windows, macOS); false on
    /// Linux, where it opens the release's page.
    self_update: bool,
    /// Bytes of the update downloaded so far, and its size (0 before the download starts).
    got: u64,
    total: u64,
    /// While "downloading": why nothing comes for now. It goes on by itself.
    waits: Option<String>,
    /// While GitHub limits requests from this network ("failed"): until when, in Unix
    /// milliseconds, for the window to show as a time of day.
    limited_until: Option<u64>,
    /// A game another launcher started runs with this one: the restart waits for its end.
    beside_a_game: bool,
}

impl App {
    /// This build has no update of its own.
    #[cfg(not(feature = "updater"))]
    pub(crate) fn updater_view(&self) -> UpdaterView {
        UpdaterView {
            state: "idle",
            ..UpdaterView::default()
        }
    }

    #[cfg(feature = "updater")]
    pub(crate) fn updater_view(&self) -> UpdaterView {
        // The release being installed, while it downloads, once it is ready and after a failure:
        // the window shows the update card only for a release it can name.
        let found = || {
            self.services
                .updater
                .release
                .as_ref()
                .map(|r| r.tag_name.clone())
        };
        let (state, tag, error) = match &self.services.updater.state {
            UpdaterState::Idle => ("idle", None, None),
            UpdaterState::Checking => ("checking", None, None),
            UpdaterState::Current => ("current", None, None),
            UpdaterState::Available(release) => ("available", Some(release.tag_name.clone()), None),
            UpdaterState::Downloading => ("downloading", found(), None),
            UpdaterState::Downloaded(_) => ("downloaded", found(), None),
            UpdaterState::Failed(error) => ("failed", found(), Some(localize(error))),
            UpdaterState::Limited(until) => (
                "failed",
                found(),
                Some(localize(&crate::selfupdate::limit_message(
                    *until,
                    crate::net::github::now(),
                ))),
            ),
        };
        let limited_until = match &self.services.updater.state {
            UpdaterState::Limited(until) => Some(until.saturating_mul(MS_PER_SEC)),
            _ => None,
        };
        let (got, total) = self.services.updater.progress.read();
        UpdaterView {
            state,
            tag,
            error,
            restart_error: localize_opt(self.services.updater.restart_error.as_deref()),
            releases: crate::selfupdate::RELEASES,
            self_update: crate::selfupdate::INSTALLS_UPDATES,
            got,
            total,
            waits: localize_opt(self.services.updater.progress.waits().as_deref()),
            limited_until,
            beside_a_game: crate::online::attached::after::playing(),
        }
    }
}
