// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lock files a stopped git run left in a project's `.git` folder (#362, #372).
//!
//! Git makes `shallow.lock`, `index.lock` and the like while it works and removes them when it
//! ends. A git that was ended part way (the launcher closed during an update, the PC turned
//! off) leaves them, and every later git in that folder refuses with "Unable to create
//! '…/.git/shallow.lock': File exists" (exit 128). Before the launcher runs git on a project
//! it removes such leftovers, when no git of its own works in that folder and the lock is
//! older than a few seconds (another program's git may have just made it).
//!
//! The launcher's own git runs are kept here too, so a Stop or the launcher's exit ends them
//! (and the programs they started) instead of leaving them running on their own.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// How old a lock must be before it is taken as left behind: a git started by another program
/// a moment ago keeps its fresh lock.
pub const GRACE: Duration = Duration::from_secs(10);

/// The locks git makes in a repository's own folder (and in each submodule's).
const NAMED: [&str; 7] = [
    "shallow.lock",
    "index.lock",
    "HEAD.lock",
    "ORIG_HEAD.lock",
    "FETCH_HEAD.lock",
    "config.lock",
    "packed-refs.lock",
];

/// A git the launcher runs now: the folder it works in, the project's job, its process id.
struct Run {
    id: u64,
    dir: Option<PathBuf>,
    repo: Option<String>,
    pid: u32,
}

static RUNNING: Mutex<Vec<Run>> = Mutex::new(Vec::new());
static NEXT: AtomicU64 = AtomicU64::new(0);

/// A git run noted in [`started`]; it is forgotten when this is dropped (the process ended).
pub struct Running(u64);

impl Drop for Running {
    fn drop(&mut self) {
        if let Ok(mut running) = RUNNING.lock() {
            running.retain(|run| run.id != self.0);
        }
    }
}

/// Notes a git the launcher started, in `dir`, for the job of `repo`.
pub fn started(dir: Option<&Path>, repo: Option<&str>, pid: u32) -> Running {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut running) = RUNNING.lock() {
        running.push(Run {
            id,
            dir: dir.map(Path::to_path_buf),
            repo: repo.map(str::to_owned),
            pid,
        });
    }
    Running(id)
}

/// Whether a git of the launcher's own works in `dir` now.
pub fn busy(dir: &Path) -> bool {
    RUNNING
        .lock()
        .map(|running| running.iter().any(|run| run.dir.as_deref() == Some(dir)))
        .unwrap_or(true)
}

/// Ends the git runs of `repo`'s job, with the programs they started.
pub fn stop_for(repo: &str) {
    for pid in pids(|run| run.repo.as_deref() == Some(repo)) {
        crate::platform::stop_tree(pid);
    }
}

/// Ends every git the launcher runs (it is closing).
pub fn stop_all() {
    for pid in pids(|_| true) {
        crate::platform::stop_tree(pid);
    }
}

fn pids(which: impl Fn(&Run) -> bool) -> Vec<u32> {
    RUNNING
        .lock()
        .map(|running| {
            running
                .iter()
                .filter(|run| which(run))
                .map(|run| run.pid)
                .collect()
        })
        .unwrap_or_default()
}

/// The lock files in the repository folder `git_dir` (a `.git`) older than `grace` at `now`:
/// its own named locks, those under `refs`, and the same in each submodule's folder.
pub fn stale_locks(git_dir: &Path, now: SystemTime, grace: Duration) -> Vec<PathBuf> {
    let mut found = Vec::new();
    collect(git_dir, &mut found, 0);
    found.retain(|path| {
        std::fs::symlink_metadata(path)
            .and_then(|meta| meta.modified())
            .map(|modified| now.duration_since(modified).unwrap_or(Duration::ZERO) >= grace)
            .unwrap_or(false)
    });
    found
}

/// The most submodules nested in one another that are looked into.
const MAX_SUBMODULE_DEPTH: usize = 4;
/// The most folders a submodule's path has under `.git/modules`.
const MAX_SUBMODULE_PATH_LEVELS: usize = 8;
/// The most folders nested under `.git/refs` that are looked into.
const MAX_REF_LEVELS: usize = 16;

fn collect(git_dir: &Path, found: &mut Vec<PathBuf>, depth: usize) {
    for name in NAMED {
        let path = git_dir.join(name);
        if path.is_file() {
            found.push(path);
        }
    }
    locks_under(&git_dir.join("refs"), found, 0);
    // A submodule's own repository folder: `.git/modules/<path>`, nested for nested ones.
    if depth < MAX_SUBMODULE_DEPTH {
        submodules(&git_dir.join("modules"), found, depth, 0);
    }
}

fn submodules(dir: &Path, found: &mut Vec<PathBuf>, depth: usize, level: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        if path.join("HEAD").is_file() {
            collect(&path, found, depth + 1);
        } else if level < MAX_SUBMODULE_PATH_LEVELS {
            // A submodule at `a/b` has its folder at `modules/a/b`.
            submodules(&path, found, depth, level + 1);
        }
    }
}

fn locks_under(dir: &Path, found: &mut Vec<PathBuf>, level: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if level < MAX_REF_LEVELS {
                locks_under(&path, found, level + 1);
            }
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "lock") {
            found.push(path);
        }
    }
}

/// Removes the locks a stopped git left in the project folder `dir`, unless a git of the
/// launcher's own works there now. Gives the removed ones, relative to its `.git`.
pub fn clear_stale(dir: &Path) -> Vec<String> {
    let git_dir = dir.join(".git");
    if busy(dir) || !git_dir.is_dir() {
        return Vec::new();
    }
    stale_locks(&git_dir, SystemTime::now(), GRACE)
        .into_iter()
        .filter(|path| std::fs::remove_file(path).is_ok())
        .map(|path| {
            path.strip_prefix(&git_dir)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path, age: Duration) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let file = std::fs::File::create(path).unwrap();
        file.set_modified(SystemTime::now() - age).unwrap();
    }

    #[test]
    fn old_locks_are_picked_and_fresh_ones_and_other_files_are_not() {
        let root = std::env::temp_dir().join(format!("vil-git-locks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let git = root.join(".git");
        // Ten minutes: far older than [`GRACE`].
        let old = Duration::from_secs(600);
        // Left by a stopped `git fetch --depth 1` (#362, #372) and a stopped checkout.
        touch(&git.join("shallow.lock"), old);
        touch(&git.join("index.lock"), old);
        touch(&git.join("refs/remotes/origin/main.lock"), old);
        // A submodule's own folder.
        touch(&git.join("modules/libs/engine/HEAD"), old);
        touch(&git.join("modules/libs/engine/index.lock"), old);
        // Made a moment ago: another program's git may be working.
        touch(&git.join("HEAD.lock"), Duration::ZERO);
        // Not git's locks.
        touch(&git.join("HEAD"), old);
        touch(&git.join("objects/pack/pack-1.pack"), old);
        touch(&git.join("hooks/pre-commit.lock.sample"), old);

        let mut found: Vec<String> = stale_locks(&git, SystemTime::now(), GRACE)
            .iter()
            .map(|path| {
                path.strip_prefix(&git)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                "index.lock",
                "modules/libs/engine/index.lock",
                "refs/remotes/origin/main.lock",
                "shallow.lock",
            ]
        );

        // Removed when no git of the launcher's works there; the fresh one stays.
        let mut removed = clear_stale(&root);
        removed.sort();
        assert_eq!(removed.len(), 4, "{removed:?}");
        assert!(!git.join("shallow.lock").exists());
        assert!(git.join("HEAD.lock").exists());
        assert!(git.join("HEAD").exists());

        // Kept while the launcher's own git works in the folder.
        touch(&git.join("shallow.lock"), old);
        let run = started(Some(&root), Some("owner/repo"), u32::MAX);
        assert!(busy(&root));
        assert!(clear_stale(&root).is_empty());
        assert!(git.join("shallow.lock").exists());
        drop(run);
        assert!(!busy(&root));
        assert_eq!(clear_stale(&root), ["shallow.lock"]);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_without_git_has_no_locks() {
        let root = std::env::temp_dir().join(format!("vil-no-git-{}", std::process::id()));
        assert!(stale_locks(&root.join(".git"), SystemTime::now(), GRACE).is_empty());
        assert!(clear_stale(&root).is_empty());
    }
}
