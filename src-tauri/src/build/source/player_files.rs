// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What an uninstalled channel's package held of the player's own. Its saves, settings and keys lie
//! in the package's folder, beside the program, and an uninstall deletes that folder: they are moved
//! into the launcher's notes on the build first ([`crate::core::dirs::project_state`], which an
//! uninstall leaves alone), and the next install brings them back.

use std::io;
use std::path::{Path, PathBuf};

/// What goes with the package: its program, what is made again while playing, and the game's folder,
/// which the launcher writes at each start. Everything else beside them is the player's, known or
/// not, but for the files the package itself lists.
const THE_PACKAGES: [&str; 6] = [
    "bin",
    "framework",
    "cache",
    "logs",
    "game-dir.txt",
    super::package_swap::LIST,
];

/// Where a build's files wait, in the launcher's notes on it.
const ASIDE: &str = "package";
/// A copy across drives that is not whole yet.
const UNFINISHED: &str = "unfinished";
/// An entry that gives way to a newer one of its name.
const OLDER: &str = "older";

/// The folder where the files of the build `repo` wait.
pub(crate) fn aside_of(repo: &str) -> PathBuf {
    crate::core::dirs::project_state(repo).join(ASIDE)
}

/// Moves the player's files out of `package` into `aside`, and says whether there were any. An error
/// means that some are still in the package, so it must not be deleted.
pub(crate) fn set_aside(package: &Path, aside: &Path) -> Result<bool, String> {
    let failed = |path: &Path, error: &io::Error| {
        msg!(
            "Stopped, so that nothing of yours is lost: could not set {path} aside: {error}",
            path = path.display()
        )
    };
    if !package.exists() {
        return Ok(false);
    }
    let packages: Vec<String> = super::package_swap::listed(package)
        .into_iter()
        .map(|(path, _)| path.to_lowercase())
        .chain(THE_PACKAGES.map(str::to_lowercase))
        .collect();
    let entries = std::fs::read_dir(package)
        .and_then(Iterator::collect::<io::Result<Vec<_>>>)
        .map_err(|error| failed(package, &error))?;
    let mut any = false;
    for entry in entries {
        let name = entry.file_name();
        if packages.contains(&name.to_string_lossy().to_lowercase()) {
            continue;
        }
        let (from, to) = (entry.path(), aside.join(&name));
        make_room(&to)
            .and_then(|()| move_whole(&from, &to))
            .map_err(|error| failed(&from, &error))?;
        any = true;
    }
    Ok(any)
}

/// Moves what waits in `aside` into `package`. What the package has already is not touched: then it
/// stays in `aside`, and `log` says so.
pub(crate) fn bring_back(aside: &Path, package: &Path, log: &dyn Fn(String)) {
    let entries = std::fs::read_dir(aside).into_iter().flatten().flatten();
    for from in entries.map(|entry| entry.path()) {
        let name = from.file_name().unwrap_or_default().to_owned();
        let to = package.join(&name);
        let text = name.to_string_lossy();
        let left_over =
            text.ends_with(&format!(".{UNFINISHED}")) || text.contains(&format!(".{OLDER}-"));
        if left_over || to.exists() {
            log(format!("Kept in {}.", from.display()));
            continue;
        }
        match move_whole(&from, &to) {
            Ok(()) => log(format!("Yours again: {}.", to.display())),
            Err(error) => log(format!("Kept in {}: {error}.", from.display())),
        }
    }
    // Only once nothing waits in it.
    let _ = std::fs::remove_dir(aside);
}

/// Renames what already lies at `to` out of the way: it is the player's too, and is never deleted.
fn make_room(to: &Path) -> io::Result<()> {
    if !to.exists() {
        return Ok(());
    }
    let free = (1u32..)
        .map(|count| beside(to, &format!("{OLDER}-{count}")))
        .find(|path| !path.exists())
        .ok_or_else(|| io::Error::other("no free name"))?;
    std::fs::rename(to, free)
}

/// Moves a file or folder. At no moment is `to` there without being whole.
fn move_whole(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let unfinished = beside(to, UNFINISHED);
    remove(&unfinished)?;
    if from.is_dir() {
        crate::core::dirs::copy_dir(from, &unfinished, &|_| {})?;
    } else {
        std::fs::copy(from, &unfinished)?;
    }
    std::fs::rename(&unfinished, to)?;
    remove(from)
}

fn beside(path: &Path, word: &str) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{name}.{word}"))
}

fn remove(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else if path.exists() {
        std::fs::remove_file(path)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folders(PathBuf);

    impl Folders {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("rv-player-files-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            Self(root)
        }

        fn package(&self) -> PathBuf {
            self.0.join("app")
        }

        fn aside(&self) -> PathBuf {
            self.0.join("notes").join(ASIDE)
        }

        fn write(&self, name: &str, text: &str) {
            let file = self.package().join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }

        fn read(&self, name: &str) -> Option<String> {
            std::fs::read_to_string(self.package().join(name)).ok()
        }

        fn set_aside(&self) -> Result<bool, String> {
            set_aside(&self.package(), &self.aside())
        }

        fn back(&self) {
            bring_back(&self.aside(), &self.package(), &|_| {});
        }
    }

    impl Drop for Folders {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_uninstall_keeps_what_is_the_players_for_the_next_install() {
        let folders = Folders::new("uninstall");
        for name in [
            "bin/a.exe",
            "framework/b.dll",
            "cache/c",
            "logs/d",
            "VERSION.txt",
        ] {
            folders.write(name, "the package's");
        }
        folders.write(
            super::super::package_swap::LIST,
            "00 *./bin/a.exe\n00 *./VERSION.txt\n",
        );
        let players = [
            "data/story/save",
            "data-online/world/save",
            "preferences/settings.ini",
            "options.ini",
            "bindings.ini",
            "nobody knows.txt",
        ];
        for name in players {
            folders.write(name, name);
        }
        assert!(folders.set_aside().unwrap());
        assert!(folders.read("bin/a.exe").is_some());
        std::fs::remove_dir_all(folders.package()).unwrap();
        folders.write("bin/a.exe", "the new one's");
        folders.back();
        for name in players {
            assert_eq!(folders.read(name).as_deref(), Some(name));
        }
        assert_eq!(folders.read("VERSION.txt"), None);
        assert_eq!(folders.read("cache/c"), None);
        assert!(!folders.aside().exists());
    }

    #[test]
    fn nothing_that_waits_is_overwritten_or_overwrites() {
        let folders = Folders::new("twice");
        folders.write("data/save", "first");
        folders.set_aside().unwrap();
        folders.write("data/save", "second");
        folders.set_aside().unwrap();
        folders.write("data/save", "third");
        folders.back();
        assert_eq!(folders.read("data/save").as_deref(), Some("third"));
        let waits = |name: &str| std::fs::read_to_string(folders.aside().join(name).join("save"));
        assert_eq!(waits("data").unwrap(), "second");
        assert_eq!(waits("data.older-1").unwrap(), "first");
    }

    /// A save that cannot be moved stops the uninstall, before the package is deleted.
    #[cfg(windows)]
    #[test]
    fn a_save_another_program_holds_stops_it() {
        use std::os::windows::fs::OpenOptionsExt;
        let folders = Folders::new("held");
        folders.write("options.ini", "mine");
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(folders.package().join("options.ini"))
            .unwrap();
        assert!(folders.set_aside().is_err());
        drop(held);
        assert_eq!(folders.read("options.ini").as_deref(), Some("mine"));
    }

    #[test]
    fn nothing_installed_has_nothing_to_keep() {
        let folders = Folders::new("nothing");
        assert!(!folders.set_aside().unwrap());
        folders.back();
        assert!(!folders.aside().exists());
    }
}
