// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The system around the launcher: links, folders and the window.

use crate::api::actions::NO_MODS;
use crate::api::Outcome;
use crate::app::App;
use crate::app::Kind;
use crate::core::dirs::cache_root;
use crate::core::dirs::project_data;
use crate::core::dirs::repo_dir;
use crate::core::dirs::shared_saves;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::projects::installed::channel_package;
use crate::saves;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

/// The longest link the launcher opens, in bytes.
const LINK_MAX_LEN: usize = 2048;

/// The system around the launcher: links, folders and the window.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum SystemAction {
    OpenLink {
        url: String,
    },
    /// A ROME VI build's runtimes (`bin\runtimes.json`), each checked against its pinned SHA-256.
    Runtimes {
        repo: String,
    },
    /// Repair a ROME VI build's runtimes from their publishers: the required ones, or the
    /// component named (an optional one is installed so).
    RepairRuntimes {
        repo: String,
        #[serde(default)]
        name: Option<String>,
    },
    Open {
        what: String,
        repo: Option<String>,
    },
}

impl App {
    pub(super) fn act_system(&mut self, action: SystemAction, ctx: Ctx) -> Result<Outcome, String> {
        let value = match action {
            SystemAction::OpenLink { url } => {
                open_link(&url)?;
                Value::Null
            }
            SystemAction::Runtimes { repo } => serde_json::to_value(self.runtimes_view(&repo)?)
                .map_err(|error| error.to_string())?,
            SystemAction::RepairRuntimes { repo, name } => {
                let project = self.project(&repo)?;
                if !project.is_channel() {
                    return Err(msg_str!(
                        "This build does not list its runtimes. Fix and verify checks its files."
                    )
                    .to_owned());
                }
                if self.larp_game_running(&repo) {
                    return Err(
                        msg_str!("Close the game first: it has the runtimes' files open.")
                            .to_owned(),
                    );
                }
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, project, Kind::Runtimes(name));
                Value::Null
            }
            SystemAction::Open { what, repo } => {
                let path = match (what.as_str(), repo.as_deref()) {
                    ("project_folder", Some(repo)) => {
                        let project = self.project(repo)?;
                        project
                            .local_exe
                            .as_deref()
                            .and_then(|exe| Path::new(exe).parent())
                            .map_or_else(|| repo_dir(&project.repo), Path::to_path_buf)
                    }
                    // The save dialog: where this build's active save is (the build's own data
                    // folder for one found on this PC), worked out here, never taken from the window.
                    ("build_saves", Some(repo)) => {
                        let project = self.project(repo)?;
                        let data = project_data(&project.repo);
                        saves::active_save_folder(&data)
                            .filter(|folder| folder.is_dir())
                            .unwrap_or(data)
                    }
                    // The System page: a ROME VI build's runtimes, in its package's bin folder.
                    ("runtimes", Some(repo)) => {
                        let project = self.project(repo)?;
                        channel_package(&project.repo)
                            .filter(|_| project.is_channel())
                            .map(|package| package.join("bin"))
                            .ok_or(msg_str!(
                                "This build's files are incomplete: press Fix and verify, or install it again."
                            ))?
                    }
                    ("backgrounds", _) => crate::settings::backgrounds::folder(),
                    ("workspace", _) => workspace(),
                    // Settings › Developer: the job logs, their history and the agent tool's record.
                    ("logs", _) => workspace().join("logs"),
                    ("agent_kit", _) => crate::dev::kit::folder(&workspace()),
                    ("dev_runs", _) => workspace().join("logs").join("devrun"),
                    ("harness", _) => crate::dev::harness::dir(&workspace()),
                    ("cache", _) => cache_root(),
                    ("saves", _) => shared_saves().unwrap_or_else(|| workspace().join("data")),
                    ("mods", _) => crate::mods::folder().ok_or(NO_MODS)?,
                    // The game's own mouse and keyboard keys: its file is shown where it is.
                    ("bindings", _) => {
                        let home = crate::mods::victory_home().ok_or(NO_MODS)?;
                        let file = home.join("bindings.ini");
                        if file.is_file() {
                            reveal(&file)?;
                            return Ok(Outcome::Value(Value::Null));
                        }
                        home
                    }
                    ("update", _) => match &self.services.updater.state {
                        crate::selfupdate::State::Downloaded(update) => update
                            .path
                            .parent()
                            .map(Path::to_path_buf)
                            .ok_or(msg_str!("No update folder."))?,
                        _ => return Err(msg_str!("No update has been downloaded.").into()),
                    },
                    _ => return Err(msg!("Nothing to open for {what}.")),
                };
                let _ = std::fs::create_dir_all(&path);
                // A build's folder opens with its program selected where the
                // system can (Finder); everything else opens the folder itself.
                match repo.as_deref().and_then(|repo| self.project(repo).ok()) {
                    Some(project) if what == "project_folder" => match project.local_exe.as_deref()
                    {
                        Some(exe) if Path::new(exe).is_file() => reveal(Path::new(exe))?,
                        _ => open_folder(&path)?,
                    },
                    _ => open_folder(&path)?,
                }
                Value::Null
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }

    /// A ROME VI build's runtimes, as the System page shows them: each component of its
    /// package's `runtimes.json`, its files checked against their pinned SHA-256. `listed` is
    /// false for a package without the list (an older build).
    pub(crate) fn runtimes_view(&self, repo: &str) -> Result<RuntimesView, String> {
        let project = self.project(repo)?;
        let running = self.larp_game_running(repo);
        let listed = project
            .is_channel()
            .then(|| channel_package(&project.repo))
            .flatten()
            .and_then(|package| crate::play::channel::channel_runtimes(&package));
        Ok(match listed {
            Some((bin, manifest)) => RuntimesView {
                listed: true,
                running,
                components: crate::online::client_runtimes::check(&bin, &manifest.runtimes),
            },
            None => RuntimesView {
                listed: false,
                running,
                components: Vec::new(),
            },
        })
    }
}

/// The responsibility warnings the player can accept. Anything else is refused.
pub(crate) const RESPONSIBILITY_IDS: [&str; 5] = [
    "import-repo",
    "agent-access",
    "agent-patch",
    "dev-mode",
    "agent-auto-approve",
];

/// The id as the fixed list spells it, or None for an unknown id.
pub(crate) fn known_responsibility(id: &str) -> Option<&'static str> {
    RESPONSIBILITY_IDS
        .iter()
        .copied()
        .find(|known| *known == id)
}

/// Opens an https link in the player's browser. Only plain https links are accepted, and no shell
/// is involved: the link is passed to Explorer as one argument.
pub(crate) fn open_link(url: &str) -> Result<(), String> {
    if !plain_link(url) {
        return Err(msg_str!("Only https links can be opened from the launcher.").into());
    }
    crate::platform::open_url(url)
}

/// A link the launcher opens: https, at most 2048 characters, no spaces or control characters.
pub(crate) fn plain_link(url: &str) -> bool {
    url.len() <= LINK_MAX_LEN
        && url.starts_with("https://")
        && url.len() > "https://".len()
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

#[cfg(test)]
mod open_link_tests {
    use super::{plain_link, LINK_MAX_LEN};

    #[test]
    fn only_plain_https_links_open() {
        assert!(plain_link("https://vicemods6.com/mods/maksim-mods/menyoo"));
        assert!(plain_link("https://github.com/boykopovar/AnyPS5"));
        assert!(!plain_link("http://example.com"));
        assert!(!plain_link("https://"));
        assert!(!plain_link("https://a b"));
        assert!(!plain_link("https://a\tb"));
        assert!(!plain_link("file:///C:/Windows"));
        assert!(!plain_link("vicemods://play"));
        assert!(!plain_link(&format!(
            "https://{}",
            "a".repeat(LINK_MAX_LEN)
        )));
    }
}

pub(crate) fn open_folder(path: &Path) -> Result<(), String> {
    crate::platform::open_folder(path)
}

pub(crate) fn reveal(path: &Path) -> Result<(), String> {
    crate::platform::reveal(path)
}

#[cfg(test)]
mod responsibility_tests {
    use super::known_responsibility;

    #[test]
    fn only_the_fixed_warning_ids_are_accepted() {
        assert_eq!(known_responsibility("import-repo"), Some("import-repo"));
        assert_eq!(known_responsibility("agent-access"), Some("agent-access"));
        assert_eq!(known_responsibility("agent-patch"), Some("agent-patch"));
        assert_eq!(known_responsibility(""), None);
        assert_eq!(known_responsibility("Import-Repo"), None);
        assert_eq!(known_responsibility("import-repo "), None);
        assert_eq!(known_responsibility("../settings"), None);
    }
}

/// A ROME VI build's runtimes as the System page shows them (client_runtimes.rs).
#[derive(Serialize)]
pub(crate) struct RuntimesView {
    /// The package lists them (`bin\runtimes.json`); an older one does not.
    listed: bool,
    /// The build's game runs: its runtimes' files are in use.
    running: bool,
    components: Vec<crate::online::client_runtimes::Component>,
}
