// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A channel's package put in place of the installed one, file by file.
//!
//! The player's saves, settings, keys and shaders lie in the package's folder, so that folder is
//! never deleted, and nothing of the player's in it is moved: only the files the packages themselves
//! list ([`LIST`]) change. A file no package lists is kept, whatever it is.
//!
//! 1. The new package is unpacked into `update/new` beside the installed one and checked. Until then
//!    the installed one is untouched, so a full disk or a broken download changes nothing.
//! 2. What will change is written to `update/plan.json`. From here on the update is under way.
//! 3. Each program file moves to `update/old` and the new one takes its place.
//! 4. The plan is deleted: the update is done. Only then do the old program files go.
//!
//! [`finish`] looks at that plan when the launcher opens and before a build is played, installed or
//! uninstalled: an update the power or a closed launcher cut off is finished, or undone when a file
//! cannot be replaced. Every step can be done again, so being cut off in there is no different.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The files a package lists as its own, with their SHA-256.
pub(super) const LIST: &str = "SHA256SUMS";
/// Beside the package's folder, on the same drive: everything an update needs.
const UPDATE: &str = "update";
const NEW: &str = "new";
const OLD: &str = "old";
const PLAN: &str = "plan.json";
/// Held while an update runs, beside the package's folder.
const LOCK: &str = "update.lock";
/// How long another program of ROME VI may take to be done with it.
const TURN_WAIT: std::time::Duration = std::time::Duration::from_secs(2);
/// In the package: files nobody listed that lay where the new package has one of its own.
const REPLACED: &str = "replaced-by-updates";
/// The player's own in a package's folder, and what is made there while playing. A new package never
/// writes over these, whatever it brings.
const NEVER_REPLACED: [&str; 9] = [
    "data",
    "data-online",
    "preferences",
    "options.ini",
    "bindings.ini",
    "romevi-settings.txt",
    "cache",
    "logs",
    "framework/home",
];

/// What lay where a new file goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Before {
    Nothing,
    /// A file of the installed package.
    Program,
    /// A file no package lists: kept in [`REPLACED`].
    Unknown,
}

/// What an update changes. Paths are the package's, with `/`.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Plan {
    new: Vec<(String, Before)>,
    /// Files of the installed package that the new one does not have.
    gone: Vec<String>,
}

/// The disk as the update changes it. Tests make it fail at a step.
pub(crate) struct Disk<'a> {
    may: &'a dyn Fn(&Path) -> io::Result<()>,
}

impl Disk<'_> {
    pub(crate) const REAL: Disk<'static> = Disk { may: &|_| Ok(()) };

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        (self.may)(from)?;
        std::fs::rename(from, to)
    }

    fn write(&self, file: &Path, bytes: &[u8]) -> io::Result<()> {
        use std::io::Write;
        (self.may)(file)?;
        let mut out = std::fs::File::create(file)?;
        out.write_all(bytes)?;
        out.sync_all()
    }

    fn remove_file(&self, file: &Path) -> io::Result<()> {
        (self.may)(file)?;
        std::fs::remove_file(file)
    }

    fn remove_folder(&self, folder: &Path) -> io::Result<()> {
        if !folder.exists() {
            return Ok(());
        }
        (self.may)(folder)?;
        std::fs::remove_dir_all(folder)
    }
}

/// One build's folders.
struct Update<'a> {
    package: &'a Path,
    folder: PathBuf,
    disk: &'a Disk<'a>,
}

/// Puts the package `unpack` lays into the folder it is given in place of the one in `package`, or of
/// none. An error means that the installed one is as it was, or, when even that could not be made so,
/// that [`finish`] has to be asked before it is played.
pub(crate) fn replace<Answer>(
    package: &Path,
    disk: &Disk,
    unpack: impl FnOnce(&Path) -> Result<Answer, String>,
) -> Result<Answer, String> {
    let update = Update::of(package, disk);
    let _turn = update.turn()?;
    update.finish()?;
    std::fs::create_dir_all(&update.folder).map_err(not_written)?;
    let new = update.folder.join(NEW);
    let ready = unpack(&new).and_then(|answer| {
        check(&new)?;
        let plan = update.plan().map_err(not_written)?;
        update.begin(&plan).map_err(not_written)?;
        Ok(answer)
    });
    if ready.is_err() {
        let _ = disk.remove_folder(&update.folder);
    }
    let answer = ready?;
    update.finish()?;
    Ok(answer)
}

/// Finishes or undoes an update of `package` that was cut off. Nothing to do is no error.
pub(crate) fn finish(package: &Path) -> Result<(), String> {
    let update = Update::of(package, &Disk::REAL);
    if !update.folder.exists() {
        return Ok(());
    }
    let _turn = update.turn()?;
    update.finish()
}

fn not_written(error: io::Error) -> String {
    msg!("The new build could not be written: {error}. The installed one is unchanged.")
}

/// Whether what was unpacked is a whole package, and every file it lists is as it says.
fn check(new: &Path) -> Result<(), String> {
    if let Some(missing) = crate::runtime::own_build::missing_from(new) {
        return Err(msg!(
            "The downloaded build is incomplete: {missing} is missing."
        ));
    }
    for (path, sha256) in listed(new) {
        let whole = crate::projects::found_update::sha256_of(&at(new, &path))
            .is_ok_and(|found| found.eq_ignore_ascii_case(&sha256));
        if !whole {
            return Err(msg!(
                "The downloaded build is incomplete: {missing} is missing.",
                missing = path
            ));
        }
    }
    Ok(())
}

/// The files the package in `folder` lists, and their SHA-256; none for one without a list.
pub(super) fn listed(folder: &Path) -> Vec<(String, String)> {
    let text = std::fs::read_to_string(folder.join(LIST)).unwrap_or_default();
    text.lines()
        .filter_map(|line| line.trim().split_once(char::is_whitespace))
        .map(|(sha256, path)| {
            let path = path.trim_start().trim_start_matches('*').replace('\\', "/");
            (path.trim_start_matches("./").to_owned(), sha256.to_owned())
        })
        .filter(|(path, _)| !path.is_empty() && !path.split('/').any(|part| part == ".."))
        .collect()
}

fn at(folder: &Path, path: &str) -> PathBuf {
    path.split('/')
        .fold(folder.to_path_buf(), |folder, part| folder.join(part))
}

/// Windows' files have one name in either case.
fn same_name(path: &str) -> String {
    path.to_lowercase()
}

fn is_never_replaced(path: &str) -> bool {
    let path = same_name(path);
    NEVER_REPLACED.iter().any(|kept| {
        path.strip_prefix(kept)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

/// Every file under `folder`, as the package names it.
fn files_in(folder: &Path, under: &str, into: &mut Vec<String>) -> io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if under.is_empty() {
            name
        } else {
            format!("{under}/{name}")
        };
        if entry.file_type()?.is_dir() {
            files_in(&entry.path(), &path, into)?;
        } else {
            into.push(path);
        }
    }
    Ok(())
}

impl<'a> Update<'a> {
    fn of(package: &'a Path, disk: &'a Disk<'a>) -> Self {
        Self {
            package,
            folder: package.with_file_name(UPDATE),
            disk,
        }
    }

    /// One program of ROME VI at a time: another one (its command line) must not take an update that
    /// is under way for one that was cut off.
    fn turn(&self) -> Result<crate::platform::Turn, String> {
        let lock = self.package.with_file_name(LOCK);
        std::fs::create_dir_all(lock.parent().unwrap_or(self.package)).map_err(not_written)?;
        crate::platform::Turn::take(&lock, TURN_WAIT).ok_or_else(|| {
            msg_str!("This build is being updated already. Wait until it is done.").into()
        })
    }

    fn installed(&self, path: &str) -> PathBuf {
        at(self.package, path)
    }

    fn unpacked(&self, path: &str) -> PathBuf {
        at(&self.folder.join(NEW), path)
    }

    fn old(&self, path: &str) -> PathBuf {
        at(&self.folder.join(OLD), path)
    }

    /// What the package in `update/new` changes in the installed one.
    fn plan(&self) -> io::Result<Plan> {
        let mut own: BTreeSet<String> = listed(self.package)
            .into_iter()
            .map(|(path, _)| same_name(&path))
            .collect();
        own.insert(same_name(LIST));
        let mut unpacked = Vec::new();
        files_in(&self.folder.join(NEW), "", &mut unpacked)?;
        let coming: BTreeSet<String> = unpacked.iter().map(|path| same_name(path)).collect();
        let mut plan = Plan::default();
        for path in unpacked {
            let before = match (
                self.installed(&path).exists(),
                own.contains(&same_name(&path)),
            ) {
                (true, _) if is_never_replaced(&path) => continue,
                (false, _) => Before::Nothing,
                (true, true) => Before::Program,
                (true, false) => Before::Unknown,
            };
            // What a power cut leaves of a file that never reached the disk is not a file.
            std::fs::File::options()
                .write(true)
                .open(self.unpacked(&path))?
                .sync_all()?;
            plan.new.push((path, before));
        }
        plan.gone = listed(self.package)
            .into_iter()
            .map(|(path, _)| path)
            .filter(|path| !coming.contains(&same_name(path)) && !is_never_replaced(path))
            .filter(|path| self.installed(path).is_file())
            .collect();
        Ok(plan)
    }

    /// From when the plan has its name, the update is under way.
    fn begin(&self, plan: &Plan) -> io::Result<()> {
        let unfinished = self.folder.join(format!("{PLAN}.part"));
        self.disk.write(
            &unfinished,
            &serde_json::to_vec(plan).map_err(io::Error::other)?,
        )?;
        self.disk.rename(&unfinished, &self.folder.join(PLAN))
    }

    fn finish(&self) -> Result<(), String> {
        let file = self.folder.join(PLAN);
        if !file.exists() {
            // Never begun, or done already: only program files are left in there.
            let _ = self.disk.remove_folder(&self.folder);
            return Ok(());
        }
        let plan: Plan = std::fs::read(&file)
            .and_then(|bytes| serde_json::from_slice(&bytes).map_err(io::Error::other))
            .map_err(|error| stuck(&error))?;
        if let Err(error) = self.forward(&plan) {
            self.back(&plan).map_err(|error| stuck(&error))?;
            let _ = self.disk.remove_folder(&self.folder);
            return Err(msg!(
                "The new build could not be put in place: {error}. The installed one is unchanged."
            ));
        }
        // The new build is whole. Whatever fails from here is done the next time.
        if self.keep_unknown(&plan).is_ok() && self.disk.remove_file(&file).is_ok() {
            let _ = self.disk.remove_folder(&self.folder);
        }
        Ok(())
    }

    fn forward(&self, plan: &Plan) -> io::Result<()> {
        for (path, _) in &plan.new {
            let (new, installed, old) = (self.unpacked(path), self.installed(path), self.old(path));
            if !new.exists() {
                // Done before it was cut off, unless it is nowhere.
                if installed.exists() {
                    continue;
                }
                return Err(io::Error::other(format!("{path} is missing")));
            }
            if installed.exists() {
                self.disk.rename(&installed, &free(&old))?;
            }
            self.disk.rename(&new, &installed)?;
        }
        for path in &plan.gone {
            let installed = self.installed(path);
            if installed.exists() {
                self.disk.rename(&installed, &free(&self.old(path)))?;
            }
        }
        Ok(())
    }

    /// Undoes [`Self::forward`] from wherever it stopped.
    fn back(&self, plan: &Plan) -> io::Result<()> {
        for path in plan.gone.iter().rev() {
            let (installed, old) = (self.installed(path), self.old(path));
            if old.exists() && !installed.exists() {
                self.disk.rename(&old, &installed)?;
            }
        }
        for (path, before) in plan.new.iter().rev() {
            let (new, installed, old) = (self.unpacked(path), self.installed(path), self.old(path));
            // The new file is in place when it is no longer among the unpacked ones.
            if !new.exists() && installed.exists() && (old.exists() || *before == Before::Nothing) {
                self.disk.rename(&installed, &new)?;
            }
            if old.exists() && !installed.exists() {
                self.disk.rename(&old, &installed)?;
            }
        }
        self.disk.remove_file(&self.folder.join(PLAN))
    }

    /// Files no package listed go back into the package, out of the new files' way.
    fn keep_unknown(&self, plan: &Plan) -> io::Result<()> {
        for (path, before) in &plan.new {
            let old = self.old(path);
            if *before == Before::Unknown && old.exists() {
                self.disk
                    .rename(&old, &free(&at(&self.package.join(REPLACED), path)))?;
            }
        }
        Ok(())
    }
}

/// `path`, or the first name like it that nothing has.
fn free(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    std::iter::once(path.to_path_buf())
        .chain((2u32..).map(|count| path.with_file_name(format!("{name}.{count}"))))
        .find(|path| !path.exists())
        .unwrap_or_else(|| path.to_path_buf())
}

fn stuck(error: &io::Error) -> String {
    msg!("An update of this build was cut off and could not be finished: {error}. Close the game and everything else that uses its folder, then try again. Your saves are untouched.")
}

#[cfg(test)]
#[path = "package_swap_tests.rs"]
mod tests;
