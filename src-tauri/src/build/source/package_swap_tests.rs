// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use std::cell::Cell;
use std::collections::BTreeMap;

use super::*;

type Tree = BTreeMap<String, String>;
type Way<'a> = &'a dyn Fn(&Path) -> Result<(), String>;

struct Folders(PathBuf);

/// What someone who played has besides the package's own files, in 0.1.18's folders and later ones'.
const PLAYERS: [(&str, &str); 12] = [
    ("data/story/save", "story"),
    ("data-online/world/save", "online"),
    ("preferences/7952987A/settings.ini", "settings"),
    ("cache/pipelines/blob", "shader"),
    ("options.ini", "frame_rate = 30"),
    ("bindings.ini", "jump = w"),
    ("romevi-settings.txt", "ROMEVI_MNK=1"),
    ("game-dir.txt", "C:\\Game"),
    ("logs/play.log", "log"),
    ("framework/home/server-pages/one", "page"),
    ("bin/dlss/nvngx.dll", "laid by the launcher"),
    ("my notes.txt", "nobody knows this one"),
];
/// Lies where the new package has a file of its own.
const UNKNOWN: (&str, &str) = ("bin/extra.dll", "the player's own extra");

const OLD_PACKAGE: [(&str, &str); 5] = [
    ("bin/larp-multiplayer.exe", "old program"),
    ("bin/launch.ps1", "old script"),
    ("framework/romevi-client.dll", "old framework"),
    ("bin/only-old.dll", "only in the old one"),
    ("VERSION.txt", "1"),
];
const NEW_PACKAGE: [(&str, &str); 7] = [
    ("bin/larp-multiplayer.exe", "new program"),
    ("bin/launch.ps1", "new script"),
    ("framework/romevi-client.dll", "new framework"),
    ("framework/nui/page.html", "only in the new one"),
    ("bin/extra.dll", "new extra"),
    ("bindings.ini", "jump = space"),
    ("VERSION.txt", "2"),
];

fn write(folder: &Path, name: &str, text: &str) {
    let file = at(folder, name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// A package with its list, as the release workflow writes it.
fn lay(folder: &Path, files: &[(&str, &str)]) {
    let mut list = String::new();
    for (name, text) in files {
        write(folder, name, text);
        let sha256 = crate::projects::found_update::sha256_of(&at(folder, name)).unwrap();
        list += &format!("{sha256} *./{name}\n");
    }
    write(folder, LIST, &list);
}

fn tree(folder: &Path) -> Tree {
    let mut names = Vec::new();
    files_in(folder, "", &mut names).unwrap();
    let read = |name: &String| std::fs::read_to_string(at(folder, name)).unwrap();
    names
        .iter()
        .map(|name| (name.clone(), read(name)))
        .collect()
}

fn unpack(new: &Path) -> Result<(), String> {
    lay(new, &NEW_PACKAGE);
    Ok(())
}

impl Folders {
    fn new(name: &str) -> Self {
        // Several tests make the same one at once.
        static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("rv-swap-{name}-{}-{made}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Self(root)
    }

    fn package(&self) -> PathBuf {
        self.0.join("app")
    }

    /// The old package, played.
    fn played(name: &str) -> Self {
        let folders = Self::new(name);
        lay(&folders.package(), &OLD_PACKAGE);
        for (name, text) in PLAYERS.iter().chain([&UNKNOWN]) {
            write(&folders.package(), name, text);
        }
        folders
    }

    fn tree(&self) -> Tree {
        tree(&self.package())
    }

    fn update(&self, disk: &Disk) -> Result<(), String> {
        replace(&self.package(), disk, unpack)
    }

    /// Everything of the player's is there, whatever happened to the program: also in the middle.
    fn has_everything_of_the_player(&self, when: &str) {
        let tree = self.tree();
        for (name, text) in PLAYERS {
            assert_eq!(
                tree.get(name).map(String::as_str),
                Some(text),
                "{name} {when}"
            );
        }
        let anywhere = self::tree(&self.0);
        assert!(
            anywhere.values().any(|text| text == UNKNOWN.1),
            "the unknown file is gone {when}"
        );
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What the folder holds after the update.
fn updated() -> Tree {
    let folders = Folders::played("whole");
    folders.update(&Disk::REAL).unwrap();
    assert!(!folders.0.join(UPDATE).exists());
    folders.tree()
}

#[test]
fn an_update_changes_the_program_and_nothing_else() {
    let tree = updated();
    for (name, text) in PLAYERS {
        assert_eq!(tree.get(name).map(String::as_str), Some(text), "{name}");
    }
    for (name, text) in NEW_PACKAGE
        .iter()
        .filter(|(name, _)| *name != "bindings.ini")
    {
        assert_eq!(tree.get(*name).map(String::as_str), Some(*text), "{name}");
    }
    assert!(!tree.contains_key("bin/only-old.dll"));
    let kept = format!("{REPLACED}/{}", UNKNOWN.0);
    assert_eq!(tree.get(&kept).map(String::as_str), Some(UNKNOWN.1));
}

#[test]
fn a_first_install_lays_the_whole_package() {
    let folders = Folders::new("first");
    folders.update(&Disk::REAL).unwrap();
    let mut package = folders.tree();
    package.remove(LIST);
    let wanted: Tree = NEW_PACKAGE
        .iter()
        .map(|(name, text)| (name.to_string(), text.to_string()))
        .collect();
    assert_eq!(package, wanted);
}

/// The launcher is closed, or the power goes, after each step there is: nothing more happens to the
/// disk, not even an undoing, until the launcher is opened again.
#[test]
fn an_update_cut_off_at_any_step_is_whole_after_the_next_start() {
    let after = updated();
    let mut steps = 0;
    loop {
        let folders = Folders::played(&format!("cut-{steps}"));
        let before = folders.tree();
        let left = Cell::new(steps);
        let off = Cell::new(false);
        let may = |_: &Path| {
            if left.get() == 0 {
                off.set(true);
                return Err(io::Error::other("the power is off"));
            }
            left.set(left.get() - 1);
            Ok(())
        };
        let _ = folders.update(&Disk { may: &may });
        let when = format!("after step {steps}");
        folders.has_everything_of_the_player(&when);
        finish(&folders.package()).unwrap();
        let now = folders.tree();
        assert!(now == before || now == after, "{when}: {now:#?}");
        assert!(!folders.0.join(UPDATE).exists(), "{when}");
        if !off.get() {
            break;
        }
        steps += 1;
    }
    assert!(steps > NEW_PACKAGE.len() + OLD_PACKAGE.len(), "{steps}");
}

/// The next start is cut off as well, at each of its steps.
#[test]
fn being_cut_off_again_while_it_is_finished_loses_nothing() {
    let after = updated();
    for first in 0..24 {
        for second in 0..24 {
            let folders = Folders::played(&format!("again-{first}-{second}"));
            let before = folders.tree();
            for steps in [first, second] {
                let left = Cell::new(steps);
                let may = |_: &Path| match left.get() {
                    0 => Err(io::Error::other("the power is off")),
                    more => {
                        left.set(more - 1);
                        Ok(())
                    }
                };
                let disk = Disk { may: &may };
                let _ = if steps == first && !folders.0.join(UPDATE).exists() {
                    folders.update(&disk)
                } else {
                    Update::of(&folders.package(), &disk).finish()
                };
                folders.has_everything_of_the_player(&format!("{first}, {second}"));
            }
            finish(&folders.package()).unwrap();
            let now = folders.tree();
            assert!(now == before || now == after, "{first}, {second}: {now:#?}");
        }
    }
}

/// One file cannot be replaced, each in turn: the old build stays whole, at once.
#[test]
fn a_locked_file_leaves_the_old_build() {
    for (locked, _) in OLD_PACKAGE.iter().chain([&UNKNOWN]) {
        let folders = Folders::played(&format!("locked-{}", locked.replace('/', "-")));
        let before = folders.tree();
        let file = at(&folders.package(), locked);
        let may = |path: &Path| {
            if path == file {
                Err(io::Error::from(io::ErrorKind::PermissionDenied))
            } else {
                Ok(())
            }
        };
        assert!(folders.update(&Disk { may: &may }).is_err(), "{locked}");
        assert_eq!(folders.tree(), before, "{locked}");
    }
}

/// The same with a file Windows itself holds.
#[cfg(windows)]
#[test]
fn a_file_another_program_holds_leaves_the_old_build() {
    use std::os::windows::fs::OpenOptionsExt;
    let folders = Folders::played("held");
    let before = folders.tree();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(at(&folders.package(), "framework/romevi-client.dll"))
        .unwrap();
    assert!(folders.update(&Disk::REAL).is_err());
    drop(held);
    assert_eq!(folders.tree(), before);
    folders.update(&Disk::REAL).unwrap();
    assert_eq!(folders.tree(), updated());
}

/// A full disk, a broken download, a package that lacks a file or has another than it lists: found
/// before the installed build is touched.
#[test]
fn a_package_that_did_not_unpack_whole_changes_nothing() {
    let full = |new: &Path| {
        write(new, "bin/larp-multiplayer.exe", "half");
        Err("There is not enough space on the disk.".to_owned())
    };
    let lacking = |new: &Path| {
        lay(new, &NEW_PACKAGE);
        std::fs::remove_file(at(new, "framework/nui/page.html")).unwrap();
        Ok(())
    };
    let other = |new: &Path| {
        lay(new, &NEW_PACKAGE);
        write(new, "bin/larp-multiplayer.exe", "half");
        Ok(())
    };
    let ways: [Way; 3] = [&full, &lacking, &other];
    for (index, way) in ways.into_iter().enumerate() {
        let folders = Folders::played(&format!("broken-{index}"));
        let before = folders.tree();
        assert!(replace(&folders.package(), &Disk::REAL, way).is_err());
        assert_eq!(folders.tree(), before);
        assert!(!folders.0.join(UPDATE).exists());
    }
}

/// `ROMEVI_TRY_PACKAGE` (an installed package's copy) and `ROMEVI_TRY_ZIP` (the new one): a real update
/// over real folders, run by hand.
#[test]
#[ignore = "needs a copy of an installed build and a new package"]
fn a_real_package_over_a_real_folder() {
    let path = |name: &str| PathBuf::from(std::env::var_os(name).unwrap());
    let (package, zip) = (path("ROMEVI_TRY_PACKAGE"), path("ROMEVI_TRY_ZIP"));
    let program = [crate::runtime::own_build::PROGRAM];
    let found = replace(&package, &Disk::REAL, |new| {
        crate::build::zip::extract(&zip, new, &program)
    });
    assert!(
        matches!(found, Ok(crate::build::zip::Extracted::Program(_))),
        "{found:?}"
    );
}

/// Another program of ROME VI looks for a cut-off update while one is being unpacked.
#[test]
fn an_update_under_way_is_not_taken_for_one_that_was_cut_off() {
    let folders = Folders::played("busy");
    replace(&folders.package(), &Disk::REAL, |new| {
        // Elsewhere than on Windows, where our build does not run, a turn holds nobody back.
        assert_eq!(finish(&folders.package()).is_err(), cfg!(windows));
        unpack(new)
    })
    .unwrap();
    assert_eq!(folders.tree(), updated());
}
