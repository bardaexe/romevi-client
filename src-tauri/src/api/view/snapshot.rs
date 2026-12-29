// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The snapshot: everything the window shows, built from one builder per area.

use crate::api::view::tools_view;
use crate::api::view::BulkView;
use crate::api::view::FilesView;
use crate::api::view::JobView;
use crate::api::view::PlayView;
use crate::api::view::ProjectView;
use crate::api::view::SettingsView;
use crate::api::view::ToolsView;
use crate::api::view::UpdaterView;
use crate::app::App;
use crate::core::brand;
use crate::core::i18n::{localize, localize_opt};
use crate::settings::saved::NOTICE_VERSION;
use crate::settings::LaunchPreset;
use crate::settings::OfflineFolder;
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct Snapshot {
    version: &'static str,
    /// The language the launcher's messages below are in: "en" or an installed pack's tag.
    locale: String,
    /// Whether that language reads right to left.
    locale_rtl: bool,
    /// The installed language packs (language_pack.rs); English is always there and not listed.
    languages: Vec<crate::core::i18n::pack::Info>,
    /// Whether the player agreed to the current legal notice.
    notice_accepted: bool,
    brand: BrandView,
    list: ListView,
    custom: Vec<ProjectView>,
    selected: Option<String>,
    settings: SettingsView,
    files: FilesView,
    /// Chosen folders on a drive that is not connected now (install, cache, saves, game).
    offline: Vec<OfflineFolder>,
    tools: Option<ToolsView>,
    job: JobView,
    /// The game playing on a server, while one does: Join of another server switches there.
    play: Option<PlayView>,
    active_builds: usize,
    bulk: Option<BulkView>,
    updater: UpdaterView,
    pending_move: Option<(String, String)>,
    presets: Vec<LaunchPreset>,
    backgrounds: Vec<String>,
    /// The player's PC; none while it is still being looked at.
    system: Option<crate::integrations::system::SystemInfo>,
    /// Play on open (#313): the game the window counts down to, once, at the launcher's start.
    autoplay: Option<String>,
    /// The player's answers kept on this PC, for Settings › Privacy (at the snapshot's top level).
    #[serde(flatten)]
    consent: ConsentView,
}

/// What servers may do, and what they do now.
#[derive(Serialize)]
pub(crate) struct ConsentView {
    /// The player's answers for each server (online/permissions.rs).
    server_permissions: Vec<crate::online::permissions::ServerView>,
    /// The recordings of the player that run now (online/running_captures.rs).
    captures_running: Vec<crate::online::running_captures::RunningCapture>,
    /// The most a server may send while the player plays, on one visit (online/asset_game.rs).
    late_files_limit: u64,
    /// The launcher is signed in at Vice Mods for the player (online/server_mods/vice_mods.rs).
    vice_mods_signed_in: bool,
}

#[derive(Serialize)]
pub(crate) struct BrandView {
    name: &'static str,
    /// Who makes it, translated ("VIPortLive team").
    team: String,
    site: &'static str,
    site_label: &'static str,
    /// Where players can support the launcher's maker.
    support: &'static str,
    support_label: &'static str,
    source: &'static str,
    /// "windows", "macos" or the system's own name: the UI follows it for
    /// labels, shortcuts and window chrome.
    platform: &'static str,
    /// The ROME VI portal's address (accounts, the server list, the benchmark).
    portal: String,
    /// The anti-cheat: whether there is one, and how it is while the game plays.
    anti_cheat: crate::online::guard::State,
    /// How the check of this PC ended; null until there was one.
    pc_check: Option<crate::online::pc_check::PcCheck>,
}

#[derive(Serialize)]
pub(crate) struct ListView {
    /// "loading", "error" or "ready".
    status: &'static str,
    error: Option<String>,
    items: Vec<ProjectView>,
}

/// The launcher's name, links, the system it runs on and its anti-cheat (none in Developer mode).
pub(crate) fn brand_view(developer: bool) -> BrandView {
    BrandView {
        name: brand::NAME,
        team: localize(brand::TEAM),
        site: brand::SITE,
        site_label: brand::SITE_LABEL,
        support: brand::SUPPORT,
        support_label: brand::SUPPORT_LABEL,
        source: brand::SOURCE_URL,
        platform: std::env::consts::OS,
        portal: brand::portal_url(),
        anti_cheat: crate::online::guard::state(&crate::play::guard::folder()).shown(developer),
        pc_check: crate::online::pc_check::newest(),
    }
}

impl App {
    /// Finished work taken in, then everything the window shows.
    pub(crate) fn snapshot(&mut self) -> Snapshot {
        self.follow_settings();
        // Beside a game nothing is done for builds, and the package build has no code for them.
        #[cfg(feature = "updater")]
        if !self.beside_a_game {
            self.tick();
            self.start_after_exit();
        }
        let projects = self.library.projects.lock().unwrap().clone();
        if let Some(Ok(list)) = &projects {
            if !self.library.kept_synced {
                self.sync_kept(list);
                self.library.kept_synced = true;
            }
        }
        let (status, error, mut listed) = match projects {
            None => ("loading", None, Vec::new()),
            Some(Err(error)) => ("error", Some(error), Vec::new()),
            Some(Ok(list)) => ("ready", None, list),
        };
        // Installed projects the list does not carry (or not yet, while it loads) stay in the list.
        let kept = self.kept_missing(&listed);
        listed.extend(kept);
        // A build added from a folder on this PC shows as installed, as the actions see it.
        self.use_found_programs(&mut listed);
        // Developer mode's own build, below Dev.
        listed.extend(self.custom_build());
        let items: Vec<ProjectView> = listed.iter().map(|p| self.project_view(p)).collect();
        // Vice Mods VI reads the installed builds from the launcher's list (vicemods.json).
        #[cfg(feature = "updater")]
        if !self.beside_a_game {
            self.sync_vicemods_list_now_and_then();
        }
        let custom: Vec<ProjectView> = self
            .settings
            .saved
            .custom
            .clone()
            .iter()
            .map(|p| self.project_view(p))
            .collect();
        let (job, play) = {
            let job = self.jobs.job.lock().unwrap();
            (JobView::from(&*job), PlayView::of(&job))
        };
        let play = play.or_else(|| self.beside.with(|playing| PlayView::of_attached(playing)));
        if self.jobs.autoplay == crate::app::autoplay::Autoplay::Armed && status != "loading" {
            self.settle_autoplay(&custom, &items, self.job_running().0);
        }
        Snapshot {
            version: env!("CARGO_PKG_VERSION"),
            locale: crate::core::i18n::current_tag(),
            locale_rtl: crate::core::i18n::current().is_some_and(|pack| pack.rtl),
            languages: crate::core::i18n::pack::list(),
            notice_accepted: self.settings.saved.notice_accepted >= NOTICE_VERSION,
            brand: brand_view(self.settings.saved.developer()),
            list: ListView {
                status,
                error: localize_opt(error.as_deref()),
                items,
            },
            custom,
            selected: self.settings.saved.selected.clone(),
            settings: self.settings_view(),
            offline: self.settings.saved.offline_folders(),
            files: self.files_view(),
            tools: tools_view(),
            job,
            play,
            active_builds: self.jobs.builds.running(),
            bulk: self.jobs.bulk.as_ref().map(BulkView::from),
            updater: self.updater_view(),
            pending_move: self
                .settings
                .pending_move
                .as_ref()
                .map(|(a, b)| (a.display().to_string(), b.display().to_string())),
            presets: self.settings.saved.launch_presets.clone(),
            backgrounds: crate::settings::backgrounds::pictures()
                .iter()
                .map(|p| p.display().to_string())
                .collect(),
            system: self.services.system.lock().unwrap().clone(),
            autoplay: match &self.jobs.autoplay {
                crate::app::autoplay::Autoplay::Chosen(repo) => Some(repo.clone()),
                _ => None,
            },
            consent: ConsentView {
                server_permissions: crate::online::permissions::list(),
                captures_running: crate::online::running_captures::running(),
                late_files_limit: crate::online::asset_game::LATE_FILES_PER_VISIT,
                vice_mods_signed_in: crate::online::server_mods::vice_mods::signed_in(),
            },
        }
    }

    /// Chooses play on open's game once the list is there: the installed one played last (or
    /// the only one), among those that can play now. Nothing when a job already runs.
    fn settle_autoplay(&mut self, custom: &[ProjectView], items: &[ProjectView], busy: bool) {
        let files_ok = self.files_ok();
        let candidates: Vec<(String, Option<u64>)> = custom
            .iter()
            .chain(items)
            .filter(|v| v.installed && v.runnable && (v.standalone || files_ok))
            .map(|v| (v.repo.clone(), crate::app::autoplay::last_run(&v.repo)))
            .collect();
        self.jobs.autoplay = match crate::app::autoplay::choose(&candidates) {
            Some(repo) if !busy => crate::app::autoplay::Autoplay::Chosen(repo),
            _ => crate::app::autoplay::Autoplay::Off,
        };
    }
}
