// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Saves dialog's import from an Xbox save folder or another launcher, its slots (rename,
//! picture) and its backups: where they go for a build, and the answers the window reads
//! (`SaveWgsScan`, `SaveWgsImport`, `SaveTransferScan`, `SaveTransferImport`, `SaveSlots`,
//! `SaveRename`, `SavePicture`, `SaveBackups`, `SaveRestore` in actions.rs).

use crate::core::dirs::project_data;

use crate::core::dirs::shared_saves;

use crate::core::text::slug;

use crate::core::dirs::workspace;
use crate::saves;
use crate::saves::transfer::Source;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// `<workspace>\save-backups\<build>`, or `shared` when builds share one saves folder.
pub(crate) fn backup_root(repo: &str) -> PathBuf {
    let key = if shared_saves().is_some() {
        "shared".to_owned()
    } else {
        slug(repo)
    };
    workspace().join("save-backups").join(key)
}

pub(crate) fn scan(repo: &str, folder: &Path) -> Result<Value, String> {
    let found = crate::saves::wgs::scan(folder)
        .map_err(|error| msg!("Could not read the Xbox saves: {error}"))?;
    let save = saves::active_save_path(&project_data(repo)).ok();
    let slots: Vec<Value> = found
        .slots
        .iter()
        .map(|slot| {
            json!({
                "name": slot.name,
                "display": slot.display,
                "modified": slot.modified,
                "bytes": slot.bytes,
                "replaces": save.as_deref().is_some_and(|save| crate::saves::wgs::has_slot(save, &slot.name)),
            })
        })
        .collect();
    let skipped: Vec<Value> = found
        .skipped
        .iter()
        .map(|(name, why)| json!({ "name": name, "reason": why.code() }))
        .collect();
    Ok(json!({
        "folder": found.folder.display().to_string(),
        "slots": slots,
        "skipped": skipped,
    }))
}

pub(crate) fn import(
    repo: &str,
    folder: &Path,
    names: &[String],
    at: Option<u64>,
) -> Result<Value, String> {
    let fail = |error: std::io::Error| msg!("Could not import the Xbox saves: {error}");
    // Read again now: the folder may have changed since it was listed.
    let found = crate::saves::wgs::scan(folder).map_err(fail)?;
    let chosen: Vec<_> = found
        .slots
        .iter()
        .filter(|slot| names.contains(&slot.name))
        .collect();
    if chosen.is_empty() || chosen.len() != names.len() {
        return Err(msg_str!("The chosen slots are no longer in that folder.").into());
    }
    let project = project_data(repo);
    let backup = saves::backup(&backup_root(repo), &project, "import", at).map_err(fail)?;
    let save = saves::active_save_path(&project).map_err(fail)?;
    for slot in &chosen {
        crate::saves::wgs::write_slot(&save, slot).map_err(fail)?;
    }
    Ok(json!({ "backup": backup, "imported": chosen.len() }))
}

pub(crate) fn backups(repo: &str) -> Value {
    let list: Vec<Value> = saves::backups(&backup_root(repo))
        .into_iter()
        .map(|b| json!({ "id": b.id, "at": b.at, "reason": b.reason, "bytes": b.bytes }))
        .collect();
    json!(list)
}

pub(crate) fn restore(repo: &str, id: &str, at: Option<u64>) -> Result<Value, String> {
    let kept = saves::restore(&backup_root(repo), &project_data(repo), id, at)
        .map_err(|error| msg!("Could not restore the save backup: {error}"))?;
    Ok(json!({ "backup": kept }))
}

/// The build's title folder (`…952987A`), which holds `saves` and `storage`.
fn title_folder(repo: &str) -> Result<PathBuf, String> {
    saves::active_save_path(&project_data(repo))
        .ok()
        .and_then(|save| save.parent().map(Path::to_path_buf))
        .ok_or_else(|| msg!("The active save profile is missing"))
}

/// What is the launcher's own: the workspace, and the shared saves folder.
fn own_folders() -> Vec<PathBuf> {
    let mut own = vec![workspace()];
    own.extend(shared_saves());
    own
}

fn is_own(path: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let path = real(path);
    own_folders().iter().any(|dir| path.starts_with(real(dir)))
}

fn source_json(source: &Source, saves: &Path) -> Value {
    let replaces = crate::saves::transfer::plan(&source.slots, saves)
        .iter()
        .filter(|(_, target)| target.is_dir())
        .count();
    json!({
        "path": source.title.display().to_string(),
        "kind": source.kind.code(),
        "name": source.name,
        "saves": source.slots.len(),
        "newest": source.slots.iter().filter_map(|s| s.modified).max(),
        "bytes": source.slots.iter().map(|s| s.bytes).sum::<u64>(),
        "replaces": replaces,
        "storage": source.has_storage(),
    })
}

/// The saves other launchers keep (larp, larp forks), or the ones in a folder the
/// player picked (Ignition's, or any other). Only read.
pub(crate) fn transfer_scan(repo: &str, folder: Option<&Path>) -> Result<Value, String> {
    let saves = title_folder(repo)?.join("saves");
    let sources = match folder {
        None => crate::saves::transfer::find(
            &crate::saves::transfer::Places::from_env(),
            &own_folders(),
        ),
        Some(folder) => {
            let source = crate::saves::transfer::in_folder(folder)
                .ok_or_else(|| msg!("No saves were found in that folder."))?;
            if is_own(&source.title) {
                return Err(msg!("Those are this build's own saves."));
            }
            vec![source]
        }
    };
    let list: Vec<Value> = sources.iter().map(|s| source_json(s, &saves)).collect();
    Ok(json!({ "sources": list }))
}

/// Copies the saves in `path` (a source's title folder) into the build's active save: its
/// slots and its `storage`, after a backup of the save and a copy of its `storage`.
pub(crate) fn transfer_import(repo: &str, path: &Path, at: Option<u64>) -> Result<Value, String> {
    let fail = |error: std::io::Error| msg!("Could not copy the saves: {error}");
    // Read again now: the folder may have changed since it was listed.
    let source = crate::saves::transfer::in_folder(path)
        .filter(|source| source.title == path)
        .ok_or_else(|| msg!("No saves were found in that folder."))?;
    if is_own(&source.title) {
        return Err(msg!("Those are this build's own saves."));
    }
    let project = project_data(repo);
    let title = title_folder(repo)?;
    let root = backup_root(repo);
    let backup = saves::backup(&root, &project, "import", at).map_err(fail)?;
    let at = saves::backup_time(at).map_err(fail)?;
    crate::saves::transfer::keep_storage(&root, &title, at).map_err(fail)?;
    let done = crate::saves::transfer::import(&source, &title).map_err(fail)?;
    Ok(json!({ "backup": backup, "imported": done.slots }))
}

/// The slots of the build's active save, newest first.
pub(crate) fn slots(repo: &str) -> Result<Value, String> {
    let saves = title_folder(repo)?.join("saves");
    let list: Vec<Value> = crate::saves::transfer::slots(&saves)
        .iter()
        .map(|slot| {
            json!({
                "id": slot.relative.to_string_lossy(),
                "display": slot.display,
                "modified": slot.modified,
                "bytes": slot.bytes,
            })
        })
        .collect();
    Ok(json!(list))
}

/// Renames a slot of the build's active save, after a backup of the save.
pub(crate) fn rename(repo: &str, id: &str, name: &str, at: Option<u64>) -> Result<Value, String> {
    let fail = |error: std::io::Error| msg!("Could not rename the slot: {error}");
    let saves = title_folder(repo)?.join("saves");
    let slot = crate::saves::transfer::slot_at(&saves, id).map_err(fail)?;
    if slot.display == name.trim() {
        return Ok(json!({ "backup": null }));
    }
    let backup =
        saves::backup(&backup_root(repo), &project_data(repo), "rename", at).map_err(fail)?;
    crate::saves::transfer::rename(&saves, id, name).map_err(fail)?;
    Ok(json!({ "backup": backup }))
}

/// The picture a slot keeps, as a `data:` address, or null.
pub(crate) fn picture(repo: &str, id: &str) -> Result<Value, String> {
    let saves = title_folder(repo)?.join("saves");
    let Ok(slot) = crate::saves::transfer::slot_at(&saves, id) else {
        return Ok(Value::Null);
    };
    Ok(
        crate::saves::transfer::picture(&slot).map_or(Value::Null, |(kind, bytes)| {
            json!(crate::saves::transfer::data_url(kind, &bytes))
        }),
    )
}
