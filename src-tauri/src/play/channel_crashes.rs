// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A channel build's crash log after a failed run. The game client writes it to
//! `<title id>\crashes.log` in its data folder, not to the output the launcher follows: in
//! `data\` for single player, and online in the run's own fresh folder
//! (`data-online\online\<world>\runs\<run>\`). This finds those folders; the job puts what
//! the log gained in its own log, where the known problems are read from (`fix::diagnose`).

use std::path::Path;
use std::path::PathBuf;
use std::time::SystemTime;

/// The package's single-player data folder.
const SINGLE_PLAYER_DATA: &str = "data";

/// The package's online data folder, and the path of a run's folders under it, per world.
const ONLINE_DATA: &str = "data-online";
const ONLINE_WORLDS: &str = "online";
const WORLD_RUNS: &str = "runs";

/// The data folder single player plays from in the package at `package`.
pub(crate) fn single_player_data(package: &Path) -> PathBuf {
    package.join(SINGLE_PLAYER_DATA)
}

/// The data folder of the online run a start at `started` made in the package at `package`:
/// the newest run folder made since. None: no online run was made (single player, or the game
/// stopped before it made one).
pub(crate) fn online_run_since(package: &Path, started: SystemTime) -> Option<PathBuf> {
    newest_since(
        run_folders(&package.join(ONLINE_DATA).join(ONLINE_WORLDS)),
        started,
    )
}

/// Every online run's folder (`<world>\runs\<run>`) under `worlds`, with when it was made.
fn run_folders(worlds: &Path) -> Vec<(PathBuf, SystemTime)> {
    let folders = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .collect()
    };
    folders(worlds)
        .into_iter()
        .flat_map(|world| folders(&world.join(WORLD_RUNS)))
        .filter_map(|run| {
            let meta = std::fs::metadata(&run).ok()?;
            let made = meta.created().or_else(|_| meta.modified()).ok()?;
            Some((run, made))
        })
        .collect()
}

/// The newest of `runs` made at or after `started`.
fn newest_since(runs: Vec<(PathBuf, SystemTime)>, started: SystemTime) -> Option<PathBuf> {
    runs.into_iter()
        .filter(|(_, made)| *made >= started)
        .max_by_key(|(_, made)| *made)
        .map(|(run, _)| run)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }

    #[test]
    fn the_newest_run_made_since_the_start_is_this_start_s() {
        let runs = vec![
            (PathBuf::from("old"), at(90)),
            (PathBuf::from("this"), at(130)),
            (PathBuf::from("first"), at(100)),
        ];
        assert_eq!(newest_since(runs, at(100)), Some(PathBuf::from("this")));
    }

    #[test]
    fn runs_from_before_the_start_are_not_this_start_s() {
        let runs = vec![(PathBuf::from("old"), at(90))];
        assert_eq!(newest_since(runs, at(100)), None);
    }

    #[test]
    fn an_online_run_made_since_the_start_is_found() {
        let package =
            std::env::temp_dir().join(format!("romevi-channel-crashes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&package);
        let run = package
            .join(ONLINE_DATA)
            .join(ONLINE_WORLDS)
            .join("0123456789abcdef0123456789abcdef")
            .join(WORLD_RUNS)
            .join("100-1");
        std::fs::create_dir_all(&run).unwrap();
        let found = online_run_since(&package, SystemTime::UNIX_EPOCH);
        let _ = std::fs::remove_dir_all(&package);
        assert_eq!(found, Some(run));
        assert_eq!(single_player_data(&package), package.join("data"));
    }
}
