// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A start of a game another launcher started, with ROME VI in it as a mod
//! ([`crate::online::attached`]): the same program with the arguments, the folder and the variables
//! the player's launcher gave it.
//!
//! Into a server four things differ: ROME VI is told the server, the saves are in a folder of ROME
//! VI's own, where the runtime can be told so ROME VI is the only mod it loads, and VIper is switched
//! off. No file of the
//! runtime, of another mod or of the player's saves is changed. Back to single player nothing
//! differs but the link to this launcher.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::online::attached::{Game, OWN_MOD};
use crate::online::join::GameLink;
use crate::play::game_start::told_of_server;
use crate::play::OnlineServer;

/// How ROME VI's own variables start. Another run's are not kept, but for its home's.
const OURS: &str = "ROMEVI_";
/// The folders in ROME VI's home: the framework's own, the saves of servers in it, and the mods
/// folder that holds ROME VI alone.
const FRAMEWORK_HOME: &str = "data";
const SAVES: &str = "saves";
const ONLY_OURS: &str = "only";
/// The saves' folder of a server that names no world.
const NO_WORLD: &str = "server";
/// The most that is taken for settings, in bytes, and how deep their folders go: a story is larger.
const KEPT_MAX: u64 = 4 * 1024 * 1024;
const KEPT_DEPTH: usize = 6;
/// What turns a switch of a runtime on.
const ON: &str = "1";

/// VIper's own switch: with it, its loader file loads nothing in that start (`loader/asi/src/start.rs`
/// of github.com/viper-community/viper). ROME VI in the game checks that it did not
/// (romevi-server `platform/self_check.rs`).
const VIPER_OFF: &str = "VIPER_OFF";

/// Where the framework keeps its own files, streamed assets among them, in ROME VI's `home`.
pub(crate) fn framework_home(home: &Path) -> PathBuf {
    home.join(FRAMEWORK_HOME)
}

/// The start of `game` into `server`, with everything it needs made in ROME VI's `home`.
pub(crate) fn into_server(
    game: &Game,
    home: &Path,
    server: &OnlineServer,
    link: &GameLink,
    strict_handles: bool,
) -> Result<Command, String> {
    let data_variable = game.switches.data_folder.as_deref().ok_or(msg_str!(
        "This game runtime cannot keep your story's saves apart, so ROME VI does not go online with it."
    ))?;
    let failed = |error| msg!("Could not prepare the game for the server: {error}");
    let mut variables: Vec<(String, OsString)> = told_of_server(link, server, strict_handles)
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.into()))
        .collect();
    let data = saves_of(home, server);
    fresh(&data, game).map_err(failed)?;
    variables.push((data_variable.to_owned(), data.into()));
    variables.push((VIPER_OFF.to_owned(), ON.into()));
    // On a server ROME VI shows where the player is; two presences would stand side by side.
    if let Some(off) = &game.switches.presence_off {
        variables.push((off.name.clone(), off.value.clone().into()));
    }
    if game.switches.holds_mods_back() || !is_in_a_mods_folder(game) {
        variables.extend(told_of_ours(game, home)?);
    }
    Ok(command(game, variables))
}

/// The start of `game` as the player's launcher made it, answered by this launcher's `link`.
/// ROME VI's home is `home`.
pub(crate) fn as_before(game: &Game, home: &Path, link: &GameLink) -> Result<Command, String> {
    let link = link.session_env().into_iter();
    let mut variables: Vec<(String, OsString)> = link
        .map(|(name, value)| (name.to_owned(), value.into()))
        .collect();
    if !is_in_a_mods_folder(game) {
        variables.extend(told_of_ours(game, home)?);
    }
    Ok(command(game, variables))
}

/// Whether the runtime loads ROME VI by itself. Not when another loader brought it into the game, which
/// a start by this launcher does not go through.
fn is_in_a_mods_folder(game: &Game) -> bool {
    (game.mods_folders.iter()).any(|folder| folder.join(OWN_MOD).is_file())
}

/// The variables that name the runtime a mods folder with ROME VI alone, and no other where it can be
/// told so.
fn told_of_ours(game: &Game, home: &Path) -> Result<Vec<(String, OsString)>, String> {
    let folder = game.switches.mods_folder.as_ref().ok_or(msg_str!(
        "This game runtime loads mods from its own folder only. Put ROME VI there, then start the game again."
    ))?;
    let ours = ours_alone(home, &game.version, &game.mods_folders)
        .map_err(|error| msg!("Could not prepare the game for the server: {error}"))?;
    let only = game.switches.only_folder.iter();
    Ok(std::iter::once((folder.clone(), ours.into()))
        .chain(only.map(|only| (only.clone(), ON.into())))
        .collect())
}

fn command(game: &Game, variables: Vec<(String, OsString)>) -> Command {
    let mut command = crate::platform::program_with_line(
        &game.program,
        arguments(&game.start.command_line),
        &game.start.folder,
    );
    command
        .env_clear()
        .envs(kept(&game.start.environment))
        .envs(variables);
    command
}

/// The player's variables, without another run's of ROME VI.
fn kept(environment: &BTreeMap<String, String>) -> impl Iterator<Item = (&String, &String)> {
    environment.iter().filter(|(name, _)| {
        let name = name.to_ascii_uppercase();
        // Windows' own of the current folders (`=C:`) cannot be set.
        !name.is_empty()
            && !name.starts_with('=')
            && (!name.starts_with(OURS) || name == crate::online::mod_home::HOME_VARIABLE)
    })
}

/// What follows the program on a command line, as Windows splits it: a quoted program ends at the
/// next quote, another at the first space.
fn arguments(line: &str) -> &str {
    let rest = match line.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"').map_or("", |(_, rest)| rest),
        None => line.find([' ', '\t']).map_or("", |at| &line[at..]),
    };
    rest.trim_start_matches([' ', '\t'])
}

/// The saves' folder of `server` in ROME VI's `home`.
fn saves_of(home: &Path, server: &OnlineServer) -> PathBuf {
    let world = server.world.as_str();
    let plain = !world.is_empty() && world.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let folder = if plain { world } else { NO_WORLD };
    framework_home(home).join(SAVES).join(folder)
}

/// An empty saves' folder with a copy of the player's settings of the game: a server's run starts
/// without a story.
fn fresh(data: &Path, game: &Game) -> std::io::Result<()> {
    match std::fs::remove_dir_all(data) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
        _ => std::fs::create_dir_all(data)?,
    }
    for kept in &game.kept {
        let place = Path::new(&kept.place);
        let normal = |part| matches!(part, Component::Normal(_));
        if kept.place.is_empty() || !place.components().all(normal) {
            continue;
        }
        let mut files = Vec::new();
        // What the player does not have is left out: the game asks a new player itself.
        if list(&kept.file, &data.join(place), &mut files, KEPT_DEPTH).is_err() {
            continue;
        }
        let size: u64 = files.iter().map(|(_, _, size)| size).sum();
        if size > KEPT_MAX {
            eprintln!("{}: too large to be settings, left out", kept.place);
            continue;
        }
        if let Err(error) = copy(&files) {
            // Half of it would be read as damaged; without it the game asks the player again.
            eprintln!("{}: not taken along: {error}", kept.place);
            let copied = data.join(place);
            let _ = std::fs::remove_dir_all(&copied).or_else(|_| std::fs::remove_file(&copied));
        }
    }
    Ok(())
}

fn copy(files: &[(PathBuf, PathBuf, u64)]) -> std::io::Result<()> {
    for (from, to, _) in files {
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::copy(from, to)?;
    }
    Ok(())
}

/// The files of `from`, a file or a folder, with where each goes under `to` and its size. Links are not
/// followed, and a folder deeper than `depth` is an error.
fn list(
    from: &Path,
    to: &Path,
    files: &mut Vec<(PathBuf, PathBuf, u64)>,
    depth: usize,
) -> std::io::Result<()> {
    let known = std::fs::symlink_metadata(from)?;
    if known.is_file() {
        files.push((from.to_owned(), to.to_owned(), known.len()));
    } else if known.is_dir() {
        if depth == 0 {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            list(&entry.path(), &to.join(entry.file_name()), files, depth - 1)?;
        }
    }
    Ok(())
}

#[cfg(not(feature = "updater"))]
/// The packed version has a folder with `romevi.dll` and nothing else.
fn ours_alone(_: &Path, version: &Path, _: &[PathBuf]) -> std::io::Result<PathBuf> {
    let folder = crate::online::mod_packed::alone(version);
    folder.join(OWN_MOD).metadata().map(|_| folder)
}

/// A mods folder in ROME VI's `home` with `romevi.dll` and nothing else: the one of the version in
/// `version`, else a copy of the player's.
#[cfg(feature = "updater")]
fn ours_alone(home: &Path, version: &Path, mods_folders: &[PathBuf]) -> std::io::Result<PathBuf> {
    let theirs = crate::online::mod_home::first_dll(version)
        .into_iter()
        .chain(mods_folders.iter().map(|folder| folder.join(OWN_MOD)))
        .find(|file| file.is_file())
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, OWN_MOD))?;
    let folder = home.join(ONLY_OURS);
    std::fs::create_dir_all(&folder)?;
    for entry in std::fs::read_dir(&folder)?.flatten() {
        if !entry.file_name().eq_ignore_ascii_case(OWN_MOD) {
            std::fs::remove_file(entry.path())?;
        }
    }
    let ours = folder.join(OWN_MOD);
    let wanted = std::fs::read(theirs)?;
    if std::fs::read(&ours).ok().as_ref() != Some(&wanted) {
        std::fs::write(ours, wanted)?;
    }
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::attach::{Kept, Start, Switches, Variable};
    use std::ffi::OsStr;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("romevi-attached-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn game(root: &Path) -> Game {
        let mods = root.join("runtime").join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join(OWN_MOD), "ours").unwrap();
        std::fs::write(mods.join("theirs.dll"), "theirs").unwrap();
        let settings = root.join("player").join("title").join("settings.ini");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, "fps = 60").unwrap();
        let environment = [
            ("PATH", "C:\\"),
            ("X_SAVES", "theirs"),
            ("ROMEVI_SERVER", "another run's"),
            ("ROMEVI_MOD_HOME", "D:\\home"),
            ("=C:", "C:\\"),
        ];
        Game {
            program: root.join("runtime").join("runtime.exe"),
            version: root.into(),
            switches: Switches {
                mods_folder: Some("X_MODS".into()),
                only_folder: Some("X_ONLY".into()),
                data_folder: Some("X_SAVES".into()),
                presence_off: Some(Variable {
                    name: "X_PRESENCE".into(),
                    value: "0".into(),
                }),
            },
            mods_folders: vec![mods],
            kept: vec![Kept {
                file: settings,
                place: "title/settings.ini".into(),
            }],
            start: Start {
                command_line: r#""C:\a b\runtime.exe"  run "C:\the game\game.exe" -x"#.into(),
                folder: root.into(),
                environment: environment
                    .map(|(name, value)| (name.into(), value.into()))
                    .into(),
            },
        }
    }

    fn server(world: &str) -> OnlineServer {
        OnlineServer {
            address: "127.0.0.1:46060".into(),
            id: String::new(),
            world: world.into(),
            name: "A".into(),
            players: 0,
            max_players: 0,
            key: None,
            punch: None,
            listed: None,
        }
    }

    fn variable(command: &Command, name: &str) -> Option<String> {
        let named = |(key, value): (&OsStr, Option<&OsStr>)| {
            (key == name).then(|| value.map(|value| value.to_string_lossy().into_owned()))
        };
        command.get_envs().find_map(named).flatten()
    }

    #[cfg(feature = "updater")]
    #[test]
    fn a_start_into_a_server_loads_rome_vi_alone_and_keeps_every_file_as_it_is() {
        let root = folder("server");
        let home = root.join("home");
        let game = game(&root);
        let link = GameLink::idle().unwrap();
        let world = "ab".repeat(16);
        // What another server's run left is gone.
        let saves = home.join("data").join("saves").join(&world);
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::write(saves.join("old"), "").unwrap();
        let command = into_server(&game, &home, &server(&world), &link, true).unwrap();
        assert_eq!(command.get_program(), game.program);
        assert_eq!(command.get_current_dir(), Some(root.as_path()));
        let says = |name: &str| variable(&command, name);
        assert_eq!(says("PATH").as_deref(), Some("C:\\"));
        assert_eq!(says("ROMEVI_SERVER_WORLD"), Some(world));
        assert_eq!(says("ROMEVI_MOD_HOME").as_deref(), Some("D:\\home"));
        assert_eq!(says("X_ONLY").as_deref(), Some("1"));
        assert_eq!(says("X_PRESENCE").as_deref(), Some("0"));
        assert_eq!(says(VIPER_OFF).as_deref(), Some("1"));
        assert_eq!(says("X_SAVES"), Some(saves.display().to_string()));
        let files = |folder: &Path| {
            let names = std::fs::read_dir(folder).unwrap().flatten();
            let mut names: Vec<_> = names.map(|entry| entry.file_name()).collect();
            names.sort();
            names
        };
        let mods = PathBuf::from(says("X_MODS").unwrap());
        assert!(mods.starts_with(&home));
        assert_eq!(files(&mods), [OWN_MOD]);
        assert_eq!(files(&saves), ["title"]);
        assert_eq!(
            std::fs::read_to_string(saves.join("title/settings.ini")).unwrap(),
            "fps = 60"
        );
        // The player's own are all there still.
        assert_eq!(files(&game.mods_folders[0]), [OWN_MOD, "theirs.dll"]);
        assert!(game.kept[0].file.is_file());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_runtime_that_always_loads_its_mods_folder_is_told_nothing_of_mods() {
        let root = folder("always");
        let home = root.join("home");
        let mut game = game(&root);
        game.switches.only_folder = None;
        let link = GameLink::idle().unwrap();
        let command = into_server(&game, &home, &server("ab"), &link, true).unwrap();
        // ROME VI is in its own folder already: named again it would be loaded twice.
        assert_eq!(variable(&command, "X_MODS"), None);
        assert_eq!(variable(&command, VIPER_OFF).as_deref(), Some("1"));
        assert!(!home.join(ONLY_OURS).exists());
        assert!(variable(&command, "X_SAVES").is_some_and(|saves| saves != "theirs"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn back_to_single_player_it_starts_as_the_players_launcher_started_it() {
        let root = folder("home");
        let mut game = game(&root);
        let link = GameLink::idle().unwrap();
        let command = as_before(&game, &root.join("home"), &link).unwrap();
        assert_eq!(variable(&command, "X_SAVES").as_deref(), Some("theirs"));
        for ours in [
            "X_PRESENCE",
            "X_MODS",
            "X_ONLY",
            VIPER_OFF,
            "ROMEVI_SERVER",
            "ROMEVI_SERVER_WORLD",
        ] {
            assert_eq!(variable(&command, ours), None, "{ours}");
        }
        assert!(variable(&command, "ROMEVI_LAUNCHER_PIPE").is_some());
        // A player who starts without VIper goes on without it.
        let own = (VIPER_OFF.to_owned(), "yes".to_owned());
        game.start.environment.extend([own]);
        let command = as_before(&game, &root.join("home"), &link).unwrap();
        assert_eq!(variable(&command, VIPER_OFF).as_deref(), Some("yes"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_start_names_the_folder_of_a_rome_vi_that_another_loader_brought() {
        let root = folder("brought");
        let mut game = game(&root);
        std::fs::remove_file(game.mods_folders[0].join(OWN_MOD)).unwrap();
        let ours = root.join("mods");
        std::fs::create_dir_all(&ours).unwrap();
        std::fs::write(ours.join(OWN_MOD), "ours").unwrap();
        // The packed version's own; else the player's, wherever the runtime was told to look.
        #[cfg(feature = "updater")]
        game.mods_folders.push(ours);
        let link = GameLink::idle().unwrap();
        let home = root.join("home");
        let back = as_before(&game, &home, &link).unwrap();
        // In a folder of the runtime's nothing has to be named.
        assert_eq!(
            variable(&back, "X_MODS").is_some(),
            cfg!(not(feature = "updater"))
        );
        #[cfg(not(feature = "updater"))]
        {
            let named = variable(&back, "X_MODS").map(PathBuf::from);
            assert_eq!(named.as_deref(), Some(ours.as_path()));
            assert_eq!(variable(&back, "X_ONLY").as_deref(), Some("1"));
            game.switches.only_folder = None;
            let on = into_server(&game, &home, &server("ab"), &link, true).unwrap();
            assert_eq!(variable(&on, "X_MODS").map(PathBuf::from), Some(ours));
            assert_eq!(variable(&on, "X_ONLY"), None);
        }
        game.mods_folders.clear();
        game.switches.mods_folder = None;
        assert!(
            as_before(&game, &home, &link).is_err(),
            "nothing would load it"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_runtime_that_cannot_keep_saves_apart_does_not_go_online() {
        let root = folder("saves");
        let mut game = game(&root);
        game.switches.data_folder = None;
        let link = GameLink::idle().unwrap();
        assert!(into_server(&game, &root.join("home"), &server(""), &link, true).is_err());
        assert!(!root.join("home").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_players_own_answers_come_along_and_nothing_is_made_up_for_a_new_player() {
        let root = folder("answers");
        let mut game = game(&root);
        let container = root.join("player").join("container");
        std::fs::create_dir_all(container.join("inner")).unwrap();
        std::fs::write(container.join("inner").join("blob"), "answered").unwrap();
        let large = root.join("player").join("story");
        std::fs::write(&large, vec![0; KEPT_MAX as usize + 1]).unwrap();
        let kept = |file: &Path, place: &str| Kept {
            file: file.into(),
            place: place.into(),
        };
        game.kept = vec![
            kept(&container, "user/container"),
            kept(&root.join("player").join("never-made"), "user/never"),
            kept(&large, "user/story"),
        ];
        let data = root.join("data");
        fresh(&data, &game).unwrap();
        let blob = data.join("user/container/inner/blob");
        assert_eq!(std::fs::read_to_string(blob).unwrap(), "answered");
        assert_eq!(std::fs::read_dir(data.join("user")).unwrap().count(), 1);
        assert!(container.join("inner").join("blob").is_file() && large.is_file());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_settings_place_outside_the_saves_is_passed_over() {
        let root = folder("place");
        let mut game = game(&root);
        for place in ["../up.ini", "/up.ini", ""] {
            game.kept[0].place = place.into();
            let data = root.join("data");
            fresh(&data, &game).unwrap();
            assert_eq!(std::fs::read_dir(&data).unwrap().count(), 0, "{place}");
        }
        assert!(!root.join("up.ini").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_arguments_follow_the_program_as_windows_splits_it() {
        assert_eq!(arguments(r#""C:\a b\x.exe" run "g h" "#), r#"run "g h" "#);
        assert_eq!(arguments("x.exe run g"), "run g");
        assert_eq!(arguments("x.exe"), "");
        assert_eq!(arguments(r#""C:\a b\x.exe""#), "");
    }

    #[test]
    fn a_world_is_a_folders_name_or_not_used() {
        let name = |world: &str| {
            let saves = saves_of(Path::new("home"), &server(world));
            saves.file_name().unwrap().to_string_lossy().into_owned()
        };
        assert_eq!(name("ab12"), "ab12");
        for other in ["", "..", "a/b", "a\\b"] {
            assert_eq!(name(other), NO_WORLD);
        }
    }
}
