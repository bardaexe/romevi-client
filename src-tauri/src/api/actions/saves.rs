// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Saves: lists, imports, exports, slots, backups and checkpoints.

use crate::api::actions::refuse_while_job;
use crate::api::Outcome;
use crate::app::App;
use crate::core::dirs::project_data;
use crate::core::dirs::shared_saves;
use crate::core::dirs::workspace;
use crate::core::i18n::localize;
use crate::core::notify::Ctx;
use crate::projects::Project;
use crate::saves;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;
use std::path::PathBuf;

/// Saves: lists, imports, exports, slots, backups and checkpoints.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum SavesAction {
    SavesList {
        repo: String,
    },
    Checkpoint {
        name: String,
        source: String,
    },
    ImportSaveZip {
        path: String,
    },
    /// Lists the slots of an Xbox connected-storage folder the player chose (save_wgs.rs).
    SaveWgsScan {
        repo: String,
        folder: String,
    },
    /// Imports those slots into the build's active save, after a backup (`at`: its time).
    SaveWgsImport {
        repo: String,
        folder: String,
        names: Vec<String>,
        at: Option<u64>,
    },
    /// Lists the saves other launchers keep, or the ones in a folder the player picked
    /// (save_transfer.rs).
    SaveTransferScan {
        repo: String,
        folder: Option<String>,
    },
    /// Copies the saves in a source's title folder into the build's active save, after a
    /// backup (`at`: its time).
    SaveTransferImport {
        repo: String,
        path: String,
        at: Option<u64>,
    },
    /// The slots of the build's active save.
    SaveSlots {
        repo: String,
    },
    /// Gives a slot of the build's active save another name, after a backup.
    SaveRename {
        repo: String,
        slot: String,
        name: String,
        at: Option<u64>,
    },
    /// The picture a slot keeps, as a `data:` address, or null.
    SavePicture {
        repo: String,
        slot: String,
    },
    SaveBackups {
        repo: String,
    },
    SaveRestore {
        repo: String,
        id: String,
        at: Option<u64>,
    },
    ExportSave {
        source: String,
        path: String,
    },
    DeleteSave {
        path: String,
    },
}

impl App {
    pub(super) fn act_saves(&mut self, action: SavesAction, ctx: Ctx) -> Result<Outcome, String> {
        let value = match action {
            SavesAction::SavesList { repo } => {
                let project = self.project(&repo)?;
                saves_list(&project)
            }
            SavesAction::Checkpoint { name, source } => {
                let root = workspace().join("checkpoints");
                saves::checkpoint(&root, &name, Path::new(&source))
                    .map_err(|error| msg!("Could not save the checkpoint: {error}"))?;
                Value::Null
            }
            SavesAction::ImportSaveZip { path } => {
                let root = workspace().join("checkpoints");
                let (name, _) = crate::saves::zip::import(&root, Path::new(&path))
                    .map_err(|error| msg!("Could not import the save: {error}"))?;
                json!(name)
            }
            SavesAction::SaveWgsScan { repo, folder } => {
                let project = self.project(&repo)?;
                crate::saves::import::scan(&project.repo, Path::new(&folder))?
            }
            SavesAction::SaveWgsImport {
                repo,
                folder,
                names,
                at,
            } => {
                let project = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                crate::saves::import::import(&project.repo, Path::new(&folder), &names, at)?
            }
            SavesAction::SaveTransferScan { repo, folder } => {
                let project = self.project(&repo)?;
                crate::saves::import::transfer_scan(
                    &project.repo,
                    folder.as_deref().map(Path::new),
                )?
            }
            SavesAction::SaveTransferImport { repo, path, at } => {
                let project = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                crate::saves::import::transfer_import(&project.repo, Path::new(&path), at)?
            }
            SavesAction::SaveSlots { repo } => {
                let project = self.project(&repo)?;
                crate::saves::import::slots(&project.repo)?
            }
            SavesAction::SaveRename {
                repo,
                slot,
                name,
                at,
            } => {
                let project = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                crate::saves::import::rename(&project.repo, &slot, &name, at)?
            }
            SavesAction::SavePicture { repo, slot } => {
                let project = self.project(&repo)?;
                crate::saves::import::picture(&project.repo, &slot)?
            }
            SavesAction::SaveBackups { repo } => {
                let project = self.project(&repo)?;
                crate::saves::import::backups(&project.repo)
            }
            SavesAction::SaveRestore { repo, id, at } => {
                let project = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                crate::saves::import::restore(&project.repo, &id, at)?
            }
            SavesAction::ExportSave { source, path } => {
                let destination = PathBuf::from(path);
                let destination = if destination.extension().is_none() {
                    destination.with_extension("zip")
                } else {
                    destination
                };
                crate::saves::zip::export(Path::new(&source), &destination)
                    .map_err(|error| msg!("Could not export the save: {error}"))?;
                json!(destination.display().to_string())
            }
            SavesAction::DeleteSave { path } => {
                saves::delete_save(&workspace(), shared_saves().as_deref(), Path::new(&path))
                    .map_err(|error| msg!("Could not delete the save: {error}"))?;
                Value::Null
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }
}

/// The saves a project can start from: this build's, other builds' and the favourites.
pub(crate) fn saves_list(project: &Project) -> Value {
    let workspace_dir = workspace();
    // Builds' own saves stay in `<workspace>\data`; with a shared saves folder this
    // build plays from that one, and the builds' own saves are offered to copy from.
    let data = workspace_dir.join("data");
    let project_data = project_data(&project.repo);
    let checkpoint_root = workspace_dir.join("checkpoints");
    let current = saves::save_folder(&project_data);
    // The details, and the titles the launcher makes itself, in the player's language.
    // Other builds' and checkpoints' names are shown as they are.
    // Where each choice plays from, said in the dialog: the active save's folder for Continue,
    // the folder new save profiles go in for Start fresh, the copy's own folder for a copy.
    let continue_folder = saves::active_save_folder(&project_data);
    let fresh_folder = project_data.join("profiles");
    let option =
        |title: String, detail: &str, kind: &str, path: Option<&Path>, source: Option<&Path>| {
            let folder = match kind {
                "continue" => continue_folder.clone(),
                "fresh" => Some(fresh_folder.clone()),
                _ => path.or(source).map(Path::to_path_buf),
            };
            json!({
                "title": title,
                "detail": localize(detail),
                "kind": kind,
                "path": path.map(|p| p.display().to_string()),
                "source": source.map(|p| p.display().to_string()),
                "folder": folder.map(|p| p.display().to_string()),
            })
        };
    let mut this_build = vec![
        option(
            localize(msg_str!("Continue")),
            msg_str!("Use this build's active save."),
            "continue",
            None,
            current.as_deref(),
        ),
        option(
            localize(msg_str!("Start fresh")),
            msg_str!("Begin a new game in a separate save profile."),
            "fresh",
            None,
            None,
        ),
    ];
    for (name, path) in saves::previous_saves(&project_data) {
        this_build.push(option(
            localize(&name),
            msg_str!("Starts from a copy of an earlier save."),
            "copy",
            Some(&path),
            Some(&path),
        ));
    }
    let mut other_builds = Vec::new();
    for entry in std::fs::read_dir(&data).into_iter().flatten().flatten() {
        if entry.path() != project_data {
            if let Some(path) = saves::save_folder(&entry.path()) {
                let name = entry.file_name().to_string_lossy().replacen('_', "/", 1);
                other_builds.push((name, path));
            }
        }
    }
    other_builds.sort();
    let mut favorites = Vec::new();
    for entry in std::fs::read_dir(&checkpoint_root)
        .into_iter()
        .flatten()
        .flatten()
    {
        let filename = entry.file_name();
        if let Some(name) = filename
            .to_str()
            .and_then(|name| name.strip_prefix("Checkpoint - "))
        {
            if entry.path().is_dir() {
                favorites.push((name.to_owned(), entry.path()));
            }
        }
    }
    favorites.sort();
    json!({
        "has_current": current.is_some(),
        "this_build": this_build,
        "other_builds": other_builds.iter().map(|(n, p)| option(n.clone(), msg_str!("Copies this build's active save."), "copy", Some(p), Some(p))).collect::<Vec<_>>(),
        "favorites": favorites.iter().map(|(n, p)| option(n.clone(), msg_str!("Starts from a copy of this checkpoint."), "copy", Some(p), None)).collect::<Vec<_>>(),
    })
}
