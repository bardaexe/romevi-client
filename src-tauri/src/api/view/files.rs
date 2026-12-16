// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The game files' view: the check, the drive search, and the build tools.

use crate::app::App;
use crate::core::i18n::{localize, localize_opt};
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct FilesView {
    chosen: bool,
    ok: bool,
    empty: bool,
    unplugged: bool,
    missing: Vec<&'static str>,
    searching: bool,
    find_error: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct ToolsView {
    ready: bool,
    /// The missing tools' names, translated ("C++ build tools").
    missing: Vec<String>,
}

/// The build tools, once they were looked at.
pub(crate) fn tools_view() -> Option<ToolsView> {
    crate::build::tools::current().map(|tools| ToolsView {
        ready: tools.ready(),
        missing: tools.missing().into_iter().map(localize).collect(),
    })
}

impl App {
    /// The game files and the build tools.
    pub(crate) fn files_view(&self) -> FilesView {
        let searching = matches!(&*self.gamefiles.finding.lock().unwrap(), Some(None));
        FilesView {
            chosen: !self.settings.saved.game_dir.trim().is_empty(),
            ok: self.files_ok(),
            empty: self.gamefiles.empty,
            unplugged: self.gamefiles.unplugged,
            missing: self
                .gamefiles
                .files
                .iter()
                .filter(|f| !f.1)
                .map(|f| f.0)
                .collect(),
            searching,
            find_error: localize_opt(self.gamefiles.find_error.as_deref()),
        }
    }
}
