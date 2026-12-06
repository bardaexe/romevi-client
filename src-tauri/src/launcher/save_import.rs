//! The Saves dialog's import from an Xbox save folder and its backups: where they go for a
//! build, and the answers the window reads (`SaveWgsScan`, `SaveWgsImport`, `SaveBackups`,
//! `SaveRestore` in actions.rs).

use super::{project_data, shared_saves, slug, workspace};
use crate::{save_wgs, saves};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// `<workspace>\save-backups\<build>`, or `shared` when builds share one saves folder.
fn backup_root(repo: &str) -> PathBuf {
    let key = if shared_saves().is_some() {
        "shared".to_owned()
    } else {
        slug(repo)
    };
    workspace().join("save-backups").join(key)
}

pub(super) fn scan(repo: &str, folder: &Path) -> Result<Value, String> {
    let found =
        save_wgs::scan(folder).map_err(|error| msg!("Could not read the Xbox saves: {error}"))?;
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
                "replaces": save.as_deref().is_some_and(|save| save_wgs::has_slot(save, &slot.name)),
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

pub(super) fn import(
    repo: &str,
    folder: &Path,
    names: &[String],
    at: Option<u64>,
) -> Result<Value, String> {
    let fail = |error: std::io::Error| msg!("Could not import the Xbox saves: {error}");
    // Read again now: the folder may have changed since it was listed.
    let found = save_wgs::scan(folder).map_err(fail)?;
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
        save_wgs::write_slot(&save, slot).map_err(fail)?;
    }
    Ok(json!({ "backup": backup, "imported": chosen.len() }))
}

pub(super) fn backups(repo: &str) -> Value {
    let list: Vec<Value> = saves::backups(&backup_root(repo))
        .into_iter()
        .map(|b| json!({ "id": b.id, "at": b.at, "reason": b.reason, "bytes": b.bytes }))
        .collect();
    json!(list)
}

pub(super) fn restore(repo: &str, id: &str, at: Option<u64>) -> Result<Value, String> {
    let kept = saves::restore(&backup_root(repo), &project_data(repo), id, at)
        .map_err(|error| msg!("Could not restore the save backup: {error}"))?;
    Ok(json!({ "backup": kept }))
}
